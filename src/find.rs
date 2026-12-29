use super::*;
use std::{
    fs::{self, File},
    io::{self, Read},
    os::windows::fs::FileTypeExt,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
pub type Stop = Arc<AtomicBool>;

// Search exact UTF-8 bytes with overlap for matches spanning read buffers.
fn first(
    f: &mut impl Read,
    needle: &[u8],
    stop: &AtomicBool,
    buf: &mut [u8],
) -> io::Result<Option<u64>> {
    let mut base = 0;
    let mut keep = 0;
    while !stop.load(Ordering::Relaxed) {
        let n = f.read(&mut buf[keep..])?;
        if n == 0 {
            break;
        }
        let data = &buf[..keep + n];
        let found = match std::str::from_utf8(data) {
            Ok(s) => s.find(std::str::from_utf8(needle).unwrap()),
            Err(_) => data.windows(needle.len()).position(|w| w == needle),
        };
        if let Some(pos) = found {
            return Ok(Some(base + pos as u64));
        }
        let total = data.len();
        keep = (needle.len() - 1).min(total);
        base += (total - keep) as u64;
        buf.copy_within(total - keep..total, 0);
    }
    Ok(None)
}
fn run(root: &Path, q: &str, stop: &AtomicBool) -> io::Result<Vec<Entry>> {
    let mut dirs = vec![root.to_owned()];
    let mut result = vec![];
    let mut buf = vec![0u8; 256 * 1024 + q.len()];
    while let Some(dir) = dirs.pop() {
        let children = match fs::read_dir(&dir) {
            Ok(items) => items,
            Err(e) if dir == root => return Err(e),
            Err(_) => continue,
        };
        for e in children.flatten() {
            if stop.load(Ordering::Relaxed) {
                return Ok(vec![]);
            }
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_symlink() || kind.is_symlink_dir() {
                continue;
            }
            if kind.is_dir() {
                dirs.push(e.path());
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let Ok(mut f) = File::open(e.path()) else {
                continue;
            };
            if let Ok(Some(offset)) = first(&mut f, q.as_bytes(), stop, &mut buf) {
                let path = e.path();
                let name = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                result.push(Entry {
                    name,
                    path,
                    dir: false,
                    hit: Some((offset, q.len())),
                    count: 0,
                });
            }
        }
    }
    result.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}
impl App {
    pub unsafe fn cancel_scan(&mut self) {
        if let Some(stop) = self.scanning.take() {
            stop.store(true, Ordering::Relaxed)
        }
        self.plan = None;
    }
    pub unsafe fn scan(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let q = value(self.bar[0]);
        if q.is_empty() {
            return;
        }
        self.cancel_scan();
        let stop = Stop::default();
        self.scanning = Some(stop.clone());
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let hwnd = self.h as usize;
        std::thread::spawn(move || {
            if tx.send(run(&root, &q, &stop)).is_ok() {
                PostMessageW(hwnd as HWND, WM_APP + 2, 0, 0);
            }
        });
        self.searching();
    }
    pub unsafe fn searching(&mut self) {
        send(self.file_list(), LB_SETCOUNT, 0, 0);
        UI.with(|u| {
            let mut u = u.borrow_mut();
            u.folder = "Searching…   F5 cancels".into();
            u.rows.clear();
            u.entries.clear()
        });
        self.layout()
    }
    pub unsafe fn reveal(&mut self, p: &Path, pos: u64, n: usize) {
        if self.d().path.as_deref() != Some(p) || self.d().dirty() {
            return;
        }
        if self.d().page.is_some() {
            self.command(47, (pos / PAGE + 1) as isize);
            if self.d().range.start > pos && pos >= PAGE {
                self.command(47, (pos / PAGE) as isize)
            }
        }
        let d = self.d();
        // Offsets count bytes on disk. ANSI text grows when shown as UTF-8.
        let pos = if d.enc == Encoding::Ansi {
            fs::read(p)
                .ok()
                .and_then(|b| from_ansi(b.get(..pos as usize)?))
                .map_or(pos, |s| s.len() as u64)
        } else {
            pos
        };
        let start =
            pos.saturating_sub(if d.page.is_some() { d.range.start } else { 0 })
                .saturating_sub(if d.enc == Encoding::Bom { 3 } else { 0 }) as usize;
        d.s(2160, start, (start + n).min(d.get(2006)) as _);
        d.get(2169);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn across_blocks() {
        let mut b = [0; 12];
        let mut f = &b"0000000000hello world"[..];
        assert_eq!(
            first(&mut f, b"hello", &AtomicBool::new(false), &mut b).unwrap(),
            Some(10)
        );
    }
}
