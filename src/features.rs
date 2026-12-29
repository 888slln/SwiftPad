use super::*;
use std::{fs, io as stdio, os::windows::fs::OpenOptionsExt, time::Instant};

#[repr(C)]
struct Notice {
    h: HWND,
    id: usize,
    code: u32,
    position: isize,
    ch: i32,
    mods: i32,
    kind: i32,
    text: *const u8,
    length: isize,
    lines: isize,
    msg: u32,
    a: usize,
    b: isize,
    line: isize,
    levels: [i32; 2],
    margin: i32,
}
#[derive(Default)]
struct Tape {
    owner: usize,
    steps: Vec<(u32, usize, Vec<u8>)>,
}
thread_local! {static TAPE:RefCell<Tape>=RefCell::new(Tape::default());}
pub fn recording() -> bool {
    TAPE.with(|v| v.borrow().owner != 0)
}
pub fn recorded() -> bool {
    TAPE.with(|v| !v.borrow().steps.is_empty())
}
/// Whether this only says that an editor has drawn itself.
pub unsafe fn painted(p: isize) -> bool {
    p != 0 && (*(p as *const Notice)).code == 2013
}
pub unsafe fn notify(h: HWND, p: isize) {
    if p == 0 {
        return;
    }
    let n = &*(p as *const Notice);
    if n.code == 2028 {
        PostMessageW(h, CMD, 103, n.h as isize);
    }
    match n.code {
        // Text was inserted or deleted.
        2008 if n.kind & 3 != 0 => outline::edited(),
        2001 => edit::typed(n.h, n.ch as u32),
        2010 if n.margin == 1 => {
            let line = send(n.h, 2166, n.position as _, 0) as usize;
            let set = send(n.h, 2046, line, 0) & 1 != 0;
            send(n.h, if set { 2044 } else { 2043 }, line, 0);
        }
        _ => {}
    }
    if n.code != 2009 {
        return;
    }
    TAPE.with(|v| {
        let mut t = v.borrow_mut();
        if t.owner != n.h as usize || t.steps.len() >= 50000 {
            return;
        }
        let mut bytes = vec![];
        match n.msg {
            2170 | 2001 | 2003 if n.b != 0 => {
                if n.msg == 2001 {
                    bytes.extend_from_slice(std::slice::from_raw_parts(n.b as *const u8, n.a))
                } else {
                    bytes.extend_from_slice(std::ffi::CStr::from_ptr(n.b as _).to_bytes())
                }
                bytes.push(0);
            }
            2013 | 2177..=2180 | 2300..=2349 | 2390..=2404 | 2469 | 2620 | 2621 => {}
            _ => return,
        }
        t.steps.push((n.msg, n.a, bytes));
    });
}
impl App {
    pub unsafe fn stop_recording(&self) {
        let owner = TAPE.with(|v| std::mem::take(&mut v.borrow_mut().owner));
        if owner != 0 {
            send(owner as HWND, 3002, 0, 0);
        }
    }
    pub unsafe fn macro_action(&self, id: usize) {
        let d = self.d();
        if recording() {
            self.stop_recording();
            return;
        }
        if id == 51 {
            TAPE.with(|v| {
                *v.borrow_mut() = Tape {
                    owner: d.h as usize,
                    steps: vec![],
                }
            });
            d.get(3001);
            return;
        }
        let steps = TAPE.with(|v| v.borrow().steps.clone());
        if steps.is_empty() {
            sheet::tell(
                self.h,
                Tone::Info,
                "There's no macro yet",
                "Press Ctrl+Shift+R, make some edits, then press it again to stop.",
            );
            return;
        }
        d.get(2078);
        for _ in 0..if id == 53 { 10 } else { 1 } {
            for (m, a, b) in &steps {
                d.s(*m, *a, if b.is_empty() { 0 } else { b.as_ptr() as _ });
            }
        }
        d.get(2079);
    }
    pub unsafe fn split(&mut self) {
        if self.panes.is_some() {
            self.panes = None;
            self.select(self.i);
            return;
        }
        let left = self.d().h;
        if self.docs.len() == 1 {
            self.open(None, false);
        }
        let right = self.docs.iter().rev().find(|d| d.h != left).unwrap().h;
        self.panes = Some((left, right));
        self.layout();
    }
    pub unsafe fn session(&mut self, restore: bool, quiet: bool) {
        let file = prefs::folder().join("session.txt");
        if restore {
            let data = match fs::read_to_string(&file) {
                Ok(s) => s,
                Err(_) => {
                    if !quiet {
                        prefs::note("No saved session yet");
                    }
                    return;
                }
            };
            let mut active = None;
            for line in data.lines() {
                let mut fields = line.splitn(3, '\t');
                let kind = fields.next().unwrap_or("");
                let pos = fields
                    .next()
                    .and_then(|p| p.parse::<usize>().ok())
                    .unwrap_or(0);
                let Some(path) = fields.next().map(PathBuf::from) else {
                    continue;
                };
                if !path.exists() {
                    continue;
                }
                if kind == "D" {
                    self.folder(path);
                    continue;
                }
                self.open(Some(path.clone()), false);
                if self.d().path.as_ref() != Some(&path) {
                    continue;
                }
                if self.d().page.is_some() {
                    self.command(47, (pos + 1) as _)
                } else {
                    self.d().s(2025, pos, 0);
                }
                if kind == "A" {
                    active = Some(self.i)
                }
            }
            if let Some(i) = active {
                self.select(i)
            }
        } else {
            let mut data = String::new();
            if let Some(p) = &self.root {
                data.push_str(&format!("D\t0\t{}\n", p.display()))
            }
            for (i, d) in self.docs.iter().enumerate() {
                if let Some(p) = &d.path {
                    data.push_str(&format!(
                        "{}\t{}\t{}\n",
                        if i == self.i { "A" } else { "F" },
                        d.page
                            .map(|v| (v / PAGE) as usize)
                            .unwrap_or_else(|| d.get(2008)),
                        p.display()
                    ))
                }
            }
            match save(&file, data.as_bytes(), Encoding::Utf8) {
                Ok(()) => prefs::note("Session saved. Unsaved text is not included"),
                Err(e) => {
                    sheet::tell(
                        self.h,
                        Tone::Fail,
                        "Couldn't save the session",
                        &e.to_string(),
                    );
                }
            }
        }
    }
    pub unsafe fn recover(&mut self) {
        let Ok(entries) = fs::read_dir(prefs::folder()) else {
            return;
        };
        let mut found = 0;
        for item in entries.flatten() {
            let path = item.path();
            if path.extension().is_none_or(|v| v != "recovery") {
                continue;
            }
            let lock = path.with_extension("lock");
            if lock.exists()
                && fs::OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(&lock)
                    .is_err()
            {
                continue;
            }
            if let Ok(data) = fs::read(&path) {
                self.open(None, false);
                let d = self.d();
                d.s(2001, data.len(), data.as_ptr() as _);
                self.docs[self.i].changed = true;
                found += 1
            }
        }
        if found == 0 {
            sheet::tell(
                self.h,
                Tone::Info,
                "Nothing to recover",
                "There are no backups left from an interrupted session.",
            );
        }
    }
}
#[derive(Default)]
pub struct Backup {
    last: Option<Instant>,
    files: Vec<(usize, PathBuf, fs::File, u64)>,
}
impl Backup {
    pub fn enabled() -> bool {
        prefs::folder().join("recovery.enabled").exists()
    }
    pub fn toggle() -> stdio::Result<()> {
        let p = prefs::folder().join("recovery.enabled");
        if p.exists() {
            fs::remove_file(p)
        } else {
            fs::write(p, [])
        }
    }
    pub fn forget(&mut self, h: HWND) {
        if let Some(i) = self.files.iter().position(|v| v.0 == h as usize) {
            let (_, path, lock, _) = self.files.swap_remove(i);
            drop(lock);
            let _ = fs::remove_file(&path);
            let _ = fs::remove_file(path.with_extension("lock"));
        }
    }
    pub unsafe fn update(&mut self, docs: &[Doc]) -> stdio::Result<()> {
        if self.last.is_some_and(|t| t.elapsed().as_secs() < 10) {
            return Ok(());
        }
        self.last = Some(Instant::now());
        for d in docs {
            if !d.dirty() || d.page.is_some() || d.get(2006) > 8 * 1024 * 1024 {
                self.forget(d.h);
                continue;
            }
            let idx = if let Some(i) = self.files.iter().position(|v| v.0 == d.h as usize) {
                i
            } else {
                let path = prefs::folder().join(format!(
                    "{}-{}-{}.recovery",
                    std::process::id(),
                    d.h as usize,
                    SystemTime::now()
                        .duration_since(SystemTime::UNIX_EPOCH)
                        .unwrap()
                        .as_nanos()
                ));
                let lock = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .share_mode(0)
                    .open(path.with_extension("lock"))?;
                self.files.push((d.h as usize, path, lock, 0));
                self.files.len() - 1
            };
            let data = d.text()?;
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hash = DefaultHasher::new();
            data.hash(&mut hash);
            let digest = hash.finish();
            if self.files[idx].3 != digest {
                save(&self.files[idx].1, data, Encoding::Utf8)?;
                self.files[idx].3 = digest;
            }
        }
        Ok(())
    }
}
impl Drop for Backup {
    fn drop(&mut self) {
        while let Some(e) = self.files.last() {
            self.forget(e.0 as HWND)
        }
    }
}
