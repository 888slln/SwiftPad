use super::*;
use std::{
    fs::OpenOptions,
    io::{self, Read, Seek},
    os::windows::fs::OpenOptionsExt,
};

impl Doc {
    // Keep the in-flight copy bounded even when opening multi-hundred-MiB files.
    pub unsafe fn stream(&mut self, path: &Path, full: bool) -> io::Result<bool> {
        let mut f = OpenOptions::new().read(true).share_mode(1 | 4).open(path)?;
        let meta = f.metadata()?;
        let len = meta.len();
        if len < 8 * PAGE || (!full && len > LIMIT) || len > 2_000_000_000 {
            return Ok(false);
        }
        let mut sig = [0u8; 3];
        f.read_exact(&mut sig)?;
        if matches!(sig, [255, 254, _] | [254, 255, _]) {
            return Ok(false);
        }
        let bom = sig == [239, 187, 191];
        if !bom {
            f.rewind()?
        }
        let total = len as usize - if bom { 3 } else { 0 };
        let stamp = meta.modified()?;
        let doc = self.s(2375, total + 1, 1);
        if doc == 0 {
            return Err(io::Error::other("Not enough memory for a full load"));
        }
        // Build a separate document. Restore the original view if reading fails.
        let old = self.get(2357) as isize;
        self.s(2376, 0, old);
        self.s(2358, 0, doc);
        self.s(2377, 0, doc);
        let result = (|| -> io::Result<()> {
            self.s(2037, 65001, 0);
            self.s(2036, 4, 0);
            self.s(2012, 0, 0);
            let mut buf = vec![0u8; 2 * 1024 * 1024 + 4];
            let mut left = total;
            let mut carry = 0;
            let mut raw = false;
            while left != 0 {
                let n = left.min(buf.len() - carry);
                f.read_exact(&mut buf[carry..carry + n])?;
                let bytes = &buf[..carry + n];
                if left == total {
                    let eol = match bytes.iter().position(|&c| c == 10 || c == 13) {
                        Some(i) if bytes[i] == 10 => 2,
                        Some(i) if bytes.get(i + 1) != Some(&10) => 1,
                        _ => 0,
                    };
                    self.s(2031, eol, 0);
                }
                left -= n;
                carry = 0;
                if !raw && !bom {
                    if let Err(e) = std::str::from_utf8(bytes) {
                        if e.error_len().is_none() && left > 0 {
                            carry = bytes.len() - e.valid_up_to()
                        } else {
                            raw = true
                        }
                    }
                }
                let count = bytes.len() - carry;
                self.s(2001, count, bytes.as_ptr() as _);
                if carry > 0 {
                    buf.copy_within(count..count + carry, 0)
                }
                if self.get(2006) != total - left - carry {
                    return Err(io::Error::other("Incomplete load"));
                }
            }
            self.s(2025, 0, 0);
            self.s(2012, 1, 0);
            self.get(2175);
            self.get(2014);
            self.stamp = Some(stamp);
            self.len = len;
            self.page = None;
            self.enc = if bom {
                Encoding::Bom
            } else if raw {
                Encoding::Raw
            } else {
                Encoding::Utf8
            };
            self.history(true);
            self.spaced = edit::indent_style(&self.slice(0, 65536));
            self.theme();
            Ok(())
        })();
        if result.is_err() {
            self.s(2358, 0, old);
        }
        self.s(2377, 0, old);
        result.map(|_| true)
    }
    pub unsafe fn read(&mut self, path: &Path, offset: u64, full: bool) -> io::Result<()> {
        if offset == 0 && self.stream(path, full)? {
            return Ok(());
        }
        self.set_data(load(path, offset, full)?);
        Ok(())
    }
    // No editor calls or message pumping while this borrowed buffer is in use.
    pub unsafe fn write_file(&self, path: &Path) -> io::Result<()> {
        let size = self.get(2006);
        let ptr = self.get(2520) as *const u8;
        if ptr.is_null() {
            return Err(io::Error::other("Cannot access the editor buffer"));
        }
        let b = std::slice::from_raw_parts(ptr, size);
        if self.page.is_some() {
            replace_page(
                path,
                self.range.clone(),
                self.stamp.unwrap(),
                self.len,
                b,
                self.enc,
            )
        } else {
            save(path, b, self.enc)
        }
    }
}
