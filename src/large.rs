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
        let mut wide = match sig {
            [255, 254, _] => Some(Utf16::new(false)),
            [254, 255, _] => Some(Utf16::new(true)),
            _ => None,
        };
        // Below this, the text is small enough to need highlighting.
        if wide.is_some() && len < 16 * PAGE {
            return Ok(false);
        }
        let bom = sig == [239, 187, 191];
        let head = if wide.is_some() {
            2
        } else if bom {
            3
        } else {
            0
        };
        f.seek(io::SeekFrom::Start(head))?;
        let total = (len - head) as usize;
        let stamp = meta.modified()?;
        // The document grows in place if UTF-16 text needs more than this.
        let room = if wide.is_some() { total / 2 } else { total };
        let doc = self.s(2375, room + 1, 1);
        if doc == 0 {
            return Err(io::Error::other(
                "There isn't enough memory to load the whole file.",
            ));
        }
        // Build a separate document. Restore the original view if reading fails.
        let old = self.get(2357) as isize;
        self.s(2376, 0, old);
        self.s(2358, 0, doc);
        session::replaced(self.h);
        self.s(2377, 0, doc);
        let result = (|| -> io::Result<()> {
            self.s(2037, 65001, 0);
            self.s(2036, 4, 0);
            self.s(2012, 0, 0);
            let mut buf = vec![0u8; 2 * 1024 * 1024 + 4];
            let mut left = total;
            let mut carry = 0;
            let mut raw = false;
            let mut text = String::new();
            let mut sent = 0;
            while left != 0 {
                let n = left.min(buf.len() - carry);
                f.read_exact(&mut buf[carry..carry + n])?;
                let mut bytes = &buf[..carry + n];
                if let Some(w) = &mut wide {
                    text.clear();
                    w.decode(bytes, left == n, &mut text)?;
                    bytes = text.as_bytes();
                }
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
                if !raw && !bom && wide.is_none() {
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
                sent += count;
                if self.get(2006) != sent {
                    return Err(io::Error::other("Only part of the file could be read."));
                }
            }
            self.s(2025, 0, 0);
            self.s(2012, 1, 0);
            self.get(2175);
            self.get(2014);
            self.stamp = Some(stamp);
            self.len = len;
            self.page = None;
            self.enc = if let Some(w) = &wide {
                w.encoding()
            } else if bom {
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
            session::replaced(self.h);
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
    /// The text without copying it. No editor calls or message pumping while
    /// this is in use.
    pub unsafe fn text(&self) -> io::Result<&[u8]> {
        let size = self.get(2006);
        let ptr = self.get(2520) as *const u8;
        if ptr.is_null() {
            return Err(io::Error::other(
                "SwiftPad couldn't read the text in this tab.",
            ));
        }
        Ok(std::slice::from_raw_parts(ptr, size))
    }
    pub unsafe fn write_file(&self, path: &Path) -> io::Result<()> {
        let b = self.text()?;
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
