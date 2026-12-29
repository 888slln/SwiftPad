use super::*;
use scan::Needle;
use std::{
    ffi::OsStr,
    fs::{self, File},
    io::{self, Read},
    os::windows::fs::FileTypeExt,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};
pub type Stop = Arc<AtomicBool>;

// Search exact UTF-8 bytes with overlap for matches spanning read buffers.
fn first(
    f: &mut impl Read,
    needle: &Needle,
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
        let total = keep + n;
        if let Some(pos) = needle.find(&buf[..total], 0) {
            return Ok(Some(base + pos as u64));
        }
        keep = (needle.len() - 1).min(total);
        base += (total - keep) as u64;
        buf.copy_within(total - keep..total, 0);
    }
    Ok(None)
}
/// Look at every file below `root`, several at a time, and collect what `look`
/// returns in order of name. `skip` leaves out folders. `missed` counts what
/// couldn't be read. Each thread has its own buffer.
pub fn sweep(
    root: &Path,
    stop: &AtomicBool,
    missed: &AtomicUsize,
    skip: impl Fn(&OsStr) -> bool,
    look: impl Fn(&Path, &mut Vec<u8>) -> Option<Entry> + Sync,
) -> io::Result<Vec<Entry>> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    // The files are handed out in small groups, so that a huge folder never has to be
    // listed in memory.
    let (tx, rx) = mpsc::sync_channel::<Vec<PathBuf>>(threads * 2);
    let rx = Mutex::new(rx);
    let work = || {
        let mut found = vec![];
        let mut buf = vec![];
        loop {
            let next = rx.lock().unwrap().recv();
            let Ok(files) = next else { return found };
            for path in files {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                if let Some(mut e) = look(&path, &mut buf) {
                    let name = path.strip_prefix(root).unwrap_or(&path);
                    e.name = name.display().to_string();
                    e.path = path;
                    found.push(e);
                }
            }
        }
    };
    let mut result = std::thread::scope(|s| {
        let team: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        let listed = (|| {
            let mut dirs = vec![root.to_owned()];
            let mut group = vec![];
            while let Some(dir) = dirs.pop() {
                let items = match fs::read_dir(&dir) {
                    Ok(items) => items,
                    Err(e) if dir == root => return Err(e),
                    Err(_) => {
                        missed.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                };
                for e in items.flatten() {
                    if stop.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    let Ok(kind) = e.file_type() else { continue };
                    if kind.is_symlink() || kind.is_symlink_dir() {
                        continue;
                    }
                    if kind.is_dir() {
                        if !skip(&e.file_name()) {
                            dirs.push(e.path())
                        }
                    } else if kind.is_file() {
                        group.push(e.path());
                        if group.len() == 32 {
                            let _ = tx.send(std::mem::take(&mut group));
                        }
                    }
                }
            }
            let _ = tx.send(group);
            Ok(())
        })();
        drop(tx);
        let mut all = vec![];
        for t in team {
            all.append(&mut t.join().unwrap())
        }
        listed.map(|_| all)
    })?;
    if stop.load(Ordering::Relaxed) {
        return Ok(vec![]);
    }
    result.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}
fn run(root: &Path, q: &str, stop: &AtomicBool) -> io::Result<Vec<Entry>> {
    let Some(needle) = Needle::new(q.as_bytes(), true, false) else {
        return Ok(vec![]);
    };
    sweep(
        root,
        stop,
        &AtomicUsize::new(0),
        |_| false,
        |path, buf| {
            buf.resize(256 * 1024 + q.len(), 0);
            let offset = first(&mut File::open(path).ok()?, &needle, stop, buf).ok()??;
            Some(Entry {
                name: String::new(),
                path: PathBuf::new(),
                dir: false,
                hit: Some((offset, q.len())),
                count: 0,
            })
        },
    )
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
            first(
                &mut f,
                &Needle::new(b"hello", true, false).unwrap(),
                &AtomicBool::new(false),
                &mut b
            )
            .unwrap(),
            Some(10)
        );
    }
}
