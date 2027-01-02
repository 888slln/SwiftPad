use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::SystemTime,
};
pub const PAGE: u64 = 1024 * 1024;
pub const LIMIT: u64 = 128 * PAGE;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Encoding {
    Utf8,
    Bom,
    Le,
    Be,
    /// The Windows code page of this PC.
    Ansi,
    Raw,
}
impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Bom => "UTF-8 BOM",
            Self::Le => "UTF-16 LE",
            Self::Be => "UTF-16 BE",
            Self::Ansi => "ANSI",
            Self::Raw => "8-bit / binary",
        }
    }
}
pub struct Data {
    pub range: std::ops::Range<u64>,
    pub bytes: Vec<u8>,
    pub enc: Encoding,
    pub page: Option<u64>,
    pub len: u64,
    pub stamp: SystemTime,
}
pub fn load(path: &Path, offset: u64, full: bool) -> io::Result<Data> {
    let mut f = File::open(path)?;
    let meta = f.metadata()?;
    let len = meta.len();
    let stamp = meta.modified()?;
    let page = (len > LIMIT && !full).then_some(offset.min(len.saturating_sub(1) / PAGE * PAGE));
    // Shift a shared page boundary past the character it intersects.
    let mut header = [0u8; 2];
    if page.is_some() {
        f.read_exact(&mut header)?;
    }
    let wide = header == [255, 254] || header == [254, 255];
    let mut boundary = |pos: u64| -> io::Result<u64> {
        if pos == 0 || pos >= len {
            return Ok(pos.min(len));
        }
        f.seek(SeekFrom::Start(pos))?;
        let mut a = [0u8; 3];
        let n = f.read(&mut a)?;
        if wide {
            let unit = if header[0] == 254 {
                u16::from_be_bytes([a[0], a[1]])
            } else {
                u16::from_le_bytes([a[0], a[1]])
            };
            return Ok(if (0xdc00..=0xdfff).contains(&unit) {
                pos + 2
            } else {
                pos
            });
        }
        Ok(pos + a[..n].iter().take_while(|&&b| b & 0xc0 == 0x80).count() as u64)
    };
    let start = boundary(page.unwrap_or(0))?;
    let n = if let Some(p) = page {
        boundary(p + PAGE)? - start
    } else {
        len
    };
    if n > 2_000_000_000 {
        return Err(io::Error::other(
            "Files over 2 GB can only be opened one page at a time.",
        ));
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(n as usize)
        .map_err(io::Error::other)?;
    f.seek(SeekFrom::Start(start))?;
    f.take(n).read_to_end(&mut bytes)?;
    if bytes.len() != n as usize {
        return Err(io::Error::other(
            "The file changed while it was being read. Try again.",
        ));
    }
    if start > 0 && wide {
        bytes.splice(..0, header);
    }
    let enc = if start == 0 && bytes.starts_with(b"\xef\xbb\xbf") {
        bytes.drain(..3);
        Encoding::Bom
    } else if (start == 0 || wide)
        && (bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff"))
    {
        let be = bytes[0] == 254;
        if bytes.len() % 2 != 0 {
            return Err(io::Error::other(
                "The file ends in the middle of a UTF-16 character.",
            ));
        }
        let units = bytes[2..]
            .chunks_exact(2)
            .map(|v| {
                if be {
                    u16::from_be_bytes([v[0], v[1]])
                } else {
                    u16::from_le_bytes([v[0], v[1]])
                }
            })
            .collect::<Vec<_>>();
        bytes = String::from_utf16(&units)
            .map_err(io::Error::other)?
            .into_bytes();
        if be {
            Encoding::Be
        } else {
            Encoding::Le
        }
    } else if std::str::from_utf8(&bytes).is_err() {
        match from_ansi(&bytes).filter(|_| page.is_none()) {
            Some(text) => {
                bytes = text.into_bytes();
                Encoding::Ansi
            }
            None => Encoding::Raw,
        }
    } else {
        Encoding::Utf8
    };
    Ok(Data {
        range: start..start + n,
        bytes,
        enc,
        page,
        len,
        stamp,
    })
}
/// Decodes UTF-16 a piece at a time, so a big file never needs a second copy.
pub struct Utf16 {
    be: bool,
    odd: Option<u8>,
    high: Option<u16>,
}
impl Utf16 {
    pub fn new(be: bool) -> Self {
        Self {
            be,
            odd: None,
            high: None,
        }
    }
    pub fn encoding(&self) -> Encoding {
        if self.be {
            Encoding::Be
        } else {
            Encoding::Le
        }
    }
    pub fn decode(&mut self, mut b: &[u8], last: bool, out: &mut String) -> io::Result<()> {
        let be = self.be;
        let unit = |a: u8, b: u8| {
            if be {
                u16::from_be_bytes([a, b])
            } else {
                u16::from_le_bytes([a, b])
            }
        };
        let mut first = [self.high.take(), None];
        if let (Some(a), Some((&c, rest))) = (self.odd, b.split_first()) {
            first[1] = Some(unit(a, c));
            self.odd = None;
            b = rest;
        }
        let pairs = b.chunks_exact(2);
        if let [a] = pairs.remainder() {
            self.odd = Some(*a);
        }
        let units = first
            .into_iter()
            .flatten()
            .chain(pairs.map(|v| unit(v[0], v[1])));
        let mut chars = char::decode_utf16(units).peekable();
        while let Some(c) = chars.next() {
            match c {
                Ok(c) => out.push(c),
                // The other half of this character is in the next piece.
                Err(e) if !last && e.unpaired_surrogate() < 0xdc00 && chars.peek().is_none() => {
                    self.high = Some(e.unpaired_surrogate())
                }
                Err(_) => return Err(io::Error::other("This isn't valid UTF-16 text.")),
            }
        }
        if last && self.odd.is_some() {
            return Err(io::Error::other(
                "The file ends in the middle of a UTF-16 character.",
            ));
        }
        Ok(())
    }
}
fn code_page() -> u32 {
    // Windows can be set to use UTF-8 here, which would not be a legacy page.
    match unsafe { windows_sys::Win32::Globalization::GetACP() } {
        65001 => 1252,
        v => v,
    }
}
/// Decode legacy text, but only when saving it again gives identical bytes.
pub fn from_ansi(b: &[u8]) -> Option<String> {
    use windows_sys::Win32::Globalization::*;
    if b.is_empty() || b.contains(&0) {
        return None;
    }
    let n = i32::try_from(b.len()).ok()?;
    let mut out = vec![0u16; b.len()];
    let n = unsafe { MultiByteToWideChar(code_page(), 0, b.as_ptr(), n, out.as_mut_ptr(), n) };
    let s = String::from_utf16(&out[..n.max(0) as usize]).ok()?;
    (to_ansi(&s).as_deref() == Some(b)).then_some(s)
}
pub fn to_ansi(s: &str) -> Option<Vec<u8>> {
    use windows_sys::Win32::Globalization::*;
    if s.is_empty() {
        return Some(vec![]);
    }
    let text: Vec<u16> = s.encode_utf16().collect();
    let n = i32::try_from(text.len()).ok()?;
    let mut out = vec![0u8; text.len().checked_mul(2)?];
    let room = i32::try_from(out.len()).ok()?;
    let mut lost = 0;
    let n = unsafe {
        WideCharToMultiByte(
            code_page(),
            WC_NO_BEST_FIT_CHARS,
            text.as_ptr(),
            n,
            out.as_mut_ptr(),
            room,
            std::ptr::null(),
            &mut lost,
        )
    };
    out.truncate(n.max(0) as usize);
    (n > 0 && lost == 0).then_some(out)
}
pub fn save(path: &Path, b: &[u8], enc: Encoding) -> io::Result<()> {
    atomic_write(path, |f| encode(f, b, enc))
}
/// Put a finished file in place of the old one. Virus scanners and sync programs
/// hold files open for a moment, so this keeps trying for about half a second.
pub fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    for wait in [10, 20, 40, 80, 160, 250] {
        match fs::rename(from, to) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) && !read_only(to) => {
                std::thread::sleep(std::time::Duration::from_millis(wait))
            }
            done => return done,
        }
    }
    fs::rename(from, to)
}
/// Put a finished file in place of one that someone made. The old one's creation date,
/// permissions, attributes and alternate streams stay.
fn swap(from: &Path, to: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::*;
    const FLAGS: u32 = REPLACEFILE_IGNORE_MERGE_ERRORS | REPLACEFILE_IGNORE_ACL_ERRORS;
    let (a, b) = (super::wide(to), super::wide(from));
    let none = std::ptr::null();
    for wait in [10, 20, 40, 80, 160, 250] {
        if unsafe {
            ReplaceFileW(
                a.as_ptr(),
                b.as_ptr(),
                none,
                FLAGS,
                none.cast(),
                none.cast(),
            )
        } != 0
        {
            return Ok(());
        }
        // Someone may have the file open for a moment.
        match io::Error::last_os_error().raw_os_error() {
            Some(5 | 32 | 1175) if !read_only(to) => {
                std::thread::sleep(std::time::Duration::from_millis(wait))
            }
            _ => break,
        }
    }
    // A new file, or a drive that can't do this.
    replace_file(from, to)
}
fn read_only(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.permissions().readonly())
}
fn atomic_write(path: &Path, writer: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    if path.is_symlink() {
        return Err(io::Error::other(
            "This is a symbolic link. Open the original file, or use Save as.",
        ));
    }
    let tmp = path.with_file_name(format!(
        ".swiftpad-{}-{}.tmp",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(0)
        .open(&tmp)?;
    let res = (|| {
        writer(&mut f)?;
        f.sync_all()?;
        drop(f);
        swap(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}
fn encode(f: &mut File, b: &[u8], enc: Encoding) -> io::Result<()> {
    if matches!(enc, Encoding::Le | Encoding::Be) {
        let s = std::str::from_utf8(b).map_err(io::Error::other)?;
        let mut buf = Vec::with_capacity(65536);
        for u in std::iter::once(0xfeff).chain(s.encode_utf16()) {
            buf.extend_from_slice(&if enc == Encoding::Le {
                u.to_le_bytes()
            } else {
                u.to_be_bytes()
            });
            if buf.len() == 65536 {
                f.write_all(&buf)?;
                buf.clear()
            }
        }
        f.write_all(&buf)
    } else if enc == Encoding::Ansi {
        let text = std::str::from_utf8(b).map_err(io::Error::other)?;
        let out = to_ansi(text).ok_or_else(|| {
            io::Error::other(
                "ANSI can't store some of the characters in this file. Choose Encoding > UTF-8, then save again.",
            )
        })?;
        f.write_all(&out)
    } else {
        if enc == Encoding::Bom {
            f.write_all(b"\xef\xbb\xbf")?
        }
        f.write_all(b)
    }
}
pub fn replace_page(
    path: &Path,
    range: std::ops::Range<u64>,
    stamp: SystemTime,
    len: u64,
    bytes: &[u8],
    enc: Encoding,
) -> io::Result<()> {
    // Deny concurrent writes while copying. Only publish the completed temporary file.
    let mut src = OpenOptions::new().read(true).share_mode(1 | 4).open(path)?;
    let verify = || -> io::Result<()> {
        let m = std::fs::metadata(path)?;
        if m.len() != len || m.modified()? != stamp || range.end > len || range.start > range.end {
            return Err(io::Error::other(
                "Another program changed this file, so SwiftPad didn't save over it.",
            ));
        }
        Ok(())
    };
    verify()?;
    atomic_write(path, |out| {
        let mut buf = vec![0u8; 1024 * 1024];
        fn copy(src: &mut File, out: &mut File, mut n: u64, b: &mut [u8]) -> io::Result<()> {
            while n > 0 {
                let chunk = n.min(b.len() as u64) as usize;
                src.read_exact(&mut b[..chunk])?;
                out.write_all(&b[..chunk])?;
                n -= chunk as u64
            }
            Ok(())
        }
        copy(&mut src, out, range.start, &mut buf)?;
        encode(out, bytes, enc)?;
        src.seek(SeekFrom::Start(range.end))?;
        copy(&mut src, out, len - range.end, &mut buf)?;
        verify()
    })
}
/// The name of the row for the folder above.
pub const PARENT: &str = "..   Parent folder";
/// A row of the folder panel.
#[derive(Default)]
pub struct Entry {
    /// The first match, and which part of `name` to highlight. Few rows have one, and
    /// a folder can have very many rows.
    pub found: Option<Box<(super::find::Hit, (usize, usize))>>,
    /// A line with a match. It belongs to the last file above it, and `name` is its text.
    pub line: bool,
    pub path: PathBuf,
    pub dir: bool,
    /// Whether what is in this folder shows below it, and how many folders this is in.
    pub open: bool,
    pub level: u16,
    pub name: String,
    /// Matches found, when the search counted them.
    pub count: usize,
}
impl Entry {
    pub fn hit(&self) -> Option<super::find::Hit> {
        self.found.as_ref().map(|f| f.0)
    }
}
pub fn folder(path: &Path) -> io::Result<Vec<Entry>> {
    let mut v = vec![];
    // Large fetch removes most per-entry filesystem calls. Defer absolute path
    // construction until activation and retain the original for non-Unicode names.
    use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};
    unsafe {
        let mut item: WIN32_FIND_DATAW = std::mem::zeroed();
        let pattern = super::wide(&path.join("*"));
        let handle = FindFirstFileExW(
            pattern.as_ptr(),
            FindExInfoBasic,
            (&mut item as *mut WIN32_FIND_DATAW).cast(),
            FindExSearchNameMatch,
            std::ptr::null(),
            FIND_FIRST_EX_LARGE_FETCH,
        );
        if handle == INVALID_HANDLE_VALUE {
            let err = io::Error::last_os_error();
            if err.raw_os_error() != Some(2) {
                return Err(err);
            }
        } else {
            loop {
                let name = &item.cFileName[..item
                    .cFileName
                    .iter()
                    .position(|&u| u == 0)
                    .unwrap_or(item.cFileName.len())];
                if name != [46] && name != [46, 46] {
                    let (text, full) = match String::from_utf16(name) {
                        Ok(s) => (s, PathBuf::new()),
                        Err(_) => (
                            String::from_utf16_lossy(name),
                            path.join(super::frombuf(name)),
                        ),
                    };
                    v.push(Entry {
                        path: full,
                        dir: item.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0,
                        name: text,
                        ..Default::default()
                    });
                }
                if FindNextFileW(handle, &mut item) == 0 {
                    let error = GetLastError();
                    FindClose(handle);
                    if error != ERROR_NO_MORE_FILES {
                        return Err(io::Error::from_raw_os_error(error as i32));
                    }
                    break;
                }
            }
        }
    }
    v.sort_unstable_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.cmp(&b.name)));
    if let Some(p) = path.parent() {
        v.insert(
            0,
            Entry {
                path: p.into(),
                dir: true,
                name: PARENT.into(),
                ..Default::default()
            },
        );
    }
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patch_preserves_surroundings_and_rejects_stale_input() {
        let p = std::env::temp_dir().join(format!("patch-{}.txt", std::process::id()));
        fs::write(&p, b"before---after").unwrap();
        let t = fs::metadata(&p).unwrap().modified().unwrap();
        replace_page(&p, 6..9, t, 14, b"NEW!", Encoding::Utf8).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"beforeNEW!after");
        assert!(replace_page(&p, 6..9, t, 14, b"oops", Encoding::Utf8).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"beforeNEW!after");
        fs::remove_file(p).unwrap();
    }
    #[test]
    fn saving_waits_for_other_programs() {
        let p = std::env::temp_dir().join(format!("held-{}.txt", std::process::id()));
        fs::write(&p, b"before").unwrap();
        // Others may read the file but not replace it.
        let held = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&p)
            .unwrap();
        assert!(fs::rename(&p, p.with_extension("moved")).is_err());
        let free = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(held)
        });
        save(&p, b"after", Encoding::Utf8).unwrap();
        free.join().unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"after");
        // Waiting wouldn't help with a read-only file, so those are told apart.
        assert!(!read_only(&p));
        let before = fs::metadata(&p).unwrap().permissions();
        let mut rights = before.clone();
        rights.set_readonly(true);
        fs::set_permissions(&p, rights).unwrap();
        assert!(read_only(&p));
        fs::set_permissions(&p, before).unwrap();
        fs::remove_file(p).unwrap();
    }
    #[test]
    fn utf16_in_pieces() {
        let text = "a😀b\r\né漢🚀".repeat(3);
        for be in [false, true] {
            let raw: Vec<u8> = text
                .encode_utf16()
                .flat_map(|u| if be { u.to_be_bytes() } else { u.to_le_bytes() })
                .collect();
            for size in 1..9 {
                let (mut w, mut out) = (Utf16::new(be), String::new());
                let n = raw.chunks(size).count();
                for (i, b) in raw.chunks(size).enumerate() {
                    w.decode(b, i + 1 == n, &mut out).unwrap();
                }
                assert_eq!(out, text);
            }
        }
        let bad = |b: &[u8]| {
            Utf16::new(false)
                .decode(b, true, &mut String::new())
                .is_err()
        };
        assert!(bad(&[0x3d, 0xd8]) && bad(&[0x3d, 0xd8, 65, 0]) && bad(&[0, 0xde]) && bad(&[65]));
    }
    #[test]
    fn page_unicode() {
        let p = std::env::temp_dir().join(format!("unicode-{}.txt", std::process::id()));
        let mut file = File::create(&p).unwrap();
        file.set_len(LIMIT + 10).unwrap();
        file.seek(SeekFrom::Start(PAGE - 1)).unwrap();
        file.write_all("😀A".as_bytes()).unwrap();
        assert!(load(&p, 0, false).unwrap().bytes.ends_with("😀".as_bytes()));
        assert!(load(&p, PAGE, false).unwrap().bytes.starts_with(b"A"));
        file.seek(SeekFrom::Start(0)).unwrap();
        file.write_all(&[255, 254]).unwrap();
        file.seek(SeekFrom::Start(PAGE - 2)).unwrap();
        file.write_all(&[0x3d, 0xd8, 0, 0xde, 65, 0]).unwrap();
        assert!(load(&p, 0, false).unwrap().bytes.ends_with("😀".as_bytes()));
        assert!(load(&p, PAGE, false).unwrap().bytes.starts_with(b"A"));
        drop(file);
        fs::remove_file(p).unwrap()
    }
    #[test]
    fn roundtrip() {
        let p = std::env::temp_dir().join(format!("swift-{}.txt", std::process::id()));
        for enc in [
            Encoding::Utf8,
            Encoding::Bom,
            Encoding::Le,
            Encoding::Be,
            Encoding::Raw,
        ] {
            let b = if enc == Encoding::Raw {
                &b"\xff\0xyz"[..]
            } else {
                "a\0字😀\r\n".as_bytes()
            };
            save(&p, b, enc).unwrap();
            let d = load(&p, 0, false).unwrap();
            assert_eq!(d.bytes, b);
            assert!(d.enc == enc);
        }
        fs::remove_file(p).unwrap()
    }
    #[test]
    fn ansi_text_survives_and_never_loses_characters() {
        let p = std::env::temp_dir().join(format!("ansi-{}.txt", std::process::id()));
        fs::write(&p, b"caf\xe9\r\n").unwrap();
        let d = load(&p, 0, false).unwrap();
        assert_eq!(d.enc, Encoding::Ansi);
        assert!(std::str::from_utf8(&d.bytes).unwrap().starts_with("caf"));
        save(&p, &d.bytes, d.enc).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"caf\xe9\r\n");
        assert!(save(&p, "\u{1f600}".as_bytes(), Encoding::Ansi).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"caf\xe9\r\n");
        fs::remove_file(p).unwrap()
    }
    #[test]
    fn pages() {
        let p = std::env::temp_dir().join(format!("page-{}.txt", std::process::id()));
        let mut f = File::create(&p).unwrap();
        f.seek(SeekFrom::Start(LIMIT + 4)).unwrap();
        f.write_all(b"end").unwrap();
        drop(f);
        assert_eq!(load(&p, 0, false).unwrap().bytes.len(), PAGE as usize);
        assert_eq!(&load(&p, LIMIT, false).unwrap().bytes[4..], b"end");
        fs::remove_file(p).unwrap()
    }
}
