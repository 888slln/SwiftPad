use super::*;
use std::fs;

/// What an editor reports, as Scintilla lays it out.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Notice {
    pub h: HWND,
    pub id: usize,
    pub code: u32,
    pub position: isize,
    pub ch: i32,
    pub mods: i32,
    pub kind: i32,
    pub text: *const u8,
    pub length: isize,
    pub lines: isize,
    pub msg: u32,
    pub a: usize,
    pub b: isize,
    pub line: isize,
    pub levels: [i32; 2],
    pub margin: i32,
    pub list: i32,
    pub at: [i32; 2],
    pub token: i32,
    pub rows: isize,
    pub updated: i32,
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
pub unsafe fn focused(p: isize) -> bool {
    p != 0 && (*(p as *const Notice)).code == 2028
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
        2008 if n.kind & 3 != 0 => {
            outline::edited();
            prompt::edited();
            tidy::changed(n.h);
            compare::edited(n.h);
            session::edited(n.h, n.kind & 1 != 0, n.position as _, n.length as _)
        }
        2000 => markdown::style(n.h, n.position as _),
        2001 => edit::typed(n.h, n.ch as u32),
        // A click on a link, when the button goes down and when it is up again.
        2019 if n.mods & 2 == 0 => markdown::click(n.h, n.position as _, false),
        2027 if n.mods & 2 != 0 => markdown::click(n.h, n.position as _, true),
        2023 => links::press(n.h, n.position as _, n.mods & 2 != 0),
        2024 => links::release(n.h, n.position as _),
        2007 => {
            // Not when only the selection changed.
            if n.updated & !2 != 0 {
                table::update(n.h, n.updated & 1 != 0, false);
            }
            if n.updated & 3 != 0 {
                markdown::moved(n.h);
            }
            links::update(n.h);
            compare::scrolled(n.h, n.updated)
        }
        2018 => {
            table::update(n.h, false, true);
            compare::zoomed(n.h)
        }
        2010 if n.margin == 1 => {
            let line = send(n.h, 2166, n.position as _, 0) as usize;
            let set = send(n.h, 2046, line, 0) & edit::BOOKMARKS != 0;
            let m = if set { 2044 } else { 2043 };
            send(n.h, m, line, edit::BOOKMARK as _);
        }
        _ => {}
    }
    plugin::editor(n);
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
            2013 | 2177..=2180 | 2300..=2349 | 2390..=2404 | 2469 | 2519 | 2620 | 2621 | 2810 => {}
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
            let how = match keys::now(51, "Ctrl+Shift+R") {
                k if k.is_empty() => {
                    "Start recording in the Macro menu and make some edits.".into()
                }
                k => format!("Press {k}, make some edits, then press it again to stop."),
            };
            sheet::tell(self.h, Tone::Info, "There's no macro yet", &how);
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
        let compared = self.comparing();
        self.end_compare(None);
        if compared {
            return;
        }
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
    pub unsafe fn session(&mut self, restore: bool) {
        let file = prefs::folder().join("session.txt");
        if restore {
            let Ok(data) = fs::read_to_string(&file) else {
                prefs::note("No saved session yet");
                return;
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
            if let Some(p) = self.root.as_ref().filter(|_| chrome::panel_open()) {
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
            let _ = fs::create_dir_all(prefs::folder());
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
}
