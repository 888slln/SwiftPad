//! Remembers open tabs, unsaved text and the window position in
//! %LOCALAPPDATA%\SwiftPad\tabs, so they are still there after closing SwiftPad,
//! restarting the PC or losing power.
//!
//! `tabs.txt` lists the tabs. Each tab with unsaved text also has a numbered
//! text file. Longer texts aren't written again and again: `3.edit` has what
//! changed since `3.txt` was stored. Everything is written to a temporary file
//! first and then renamed, texts before the list, so a power cut leaves the
//! previous version in place.
use super::*;
use changes::Changes;
use std::{
    fs,
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Storage::FileSystem::GetDriveTypeW, System::DataExchange::COPYDATASTRUCT,
};

const HEAD: &str = "SwiftPad tabs 1";
/// Marks messages that hand files to a window that is already open.
const FILES: usize = 0x5350_4144;
/// Holds the number of the folder with the tabs of a window that an update restarts.
/// The main window doesn't need this, because its tabs come back anyway.
#[cfg(not(feature = "offline"))]
const CARRY: &str = "restart.txt";
/// The timer that writes changes a moment after they happen.
pub const TIMER: usize = 2;
const DELAY: u32 = 2000;
/// Text above this size waits for a pause in typing.
const QUICK: usize = 8 << 20;
/// Text above this size is only written when SwiftPad closes.
const LIVE: usize = 64 << 20;
/// Text up to this size is always written whole.
const SHORT: usize = 32 << 10;
/// When there are more changes than this, write the whole text again, but on
/// average no more than this much of it each second.
const LARGE: usize = 64 << 10;
const RATE: usize = 512 << 10;
const ENCODINGS: [Encoding; 6] = [
    Encoding::Utf8,
    Encoding::Bom,
    Encoding::Le,
    Encoding::Be,
    Encoding::Ansi,
    Encoding::Raw,
];

struct Text {
    h: usize,
    number: u32,
    /// The files have the current text.
    fresh: bool,
    /// There is an `edit` file too.
    edits: bool,
    /// When all of it was last written.
    whole: Option<Instant>,
}
#[derive(Default)]
struct Store {
    dir: PathBuf,
    /// Held while this window owns the folder. Empty when nothing is remembered.
    lock: Option<fs::File>,
    /// Extra windows only keep copies in case of a crash.
    extra: bool,
    texts: Vec<Text>,
    next: u32,
    /// The list as last written, and the same without caret positions.
    written: String,
    key: String,
    at: Option<Instant>,
    /// Lines for files on drives that weren't available.
    away: Vec<String>,
    window: String,
    /// Folders and backups of crashed windows. Deleted once their text is stored here.
    adopted: Vec<(PathBuf, Option<fs::File>)>,
    job: Option<std::thread::JoinHandle<io::Result<()>>>,
}
thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
    /// Editors whose text changed, and when.
    static EDITED: RefCell<Vec<(usize, Instant)>> = const { RefCell::new(vec![]) };
    /// What changed in longer texts since they were stored.
    static CHANGES: RefCell<Vec<(usize, Changes)>> = const { RefCell::new(vec![]) };
    /// An editor may have changed without telling what.
    static UNSURE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ARMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// This window continues one that an update restarted.
    static RESUMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static APP: std::cell::Cell<*mut App> = const { std::cell::Cell::new(null_mut()) };
    /// Files handed over by another SwiftPad.exe.
    static QUEUE: RefCell<Vec<Vec<String>>> = const { RefCell::new(vec![]) };
}
/// `n` bytes were inserted or deleted in this editor.
pub fn edited(h: HWND, insert: bool, at: usize, n: usize) {
    CHANGES.with(|v| {
        if let Some((_, c)) = v.borrow_mut().iter_mut().find(|c| c.0 == h as usize) {
            if insert {
                c.insert(at, n)
            } else {
                c.delete(at, n)
            }
        }
    });
    EDITED.with(|v| {
        let mut v = v.borrow_mut();
        let now = Instant::now();
        match v.iter_mut().find(|e| e.0 == h as usize) {
            Some(e) => e.1 = now,
            None => v.push((h as usize, now)),
        }
    })
}
pub fn unsure() {
    UNSURE.set(true)
}
/// This editor has another text now, so there is nothing to compare it with.
pub fn replaced(h: HWND) {
    CHANGES.with(|v| v.borrow_mut().retain(|c| c.0 != h as usize))
}
fn follow(h: HWND, changes: Changes) {
    replaced(h);
    CHANGES.with(|v| v.borrow_mut().push((h as usize, changes)))
}
/// Something happened, so check soon whether there is anything to write.
pub unsafe fn arm(h: HWND) {
    if !ARMED.replace(true) {
        SetTimer(h, TIMER, DELAY, None);
    }
}
unsafe fn again(h: HWND, ms: u32) {
    ARMED.set(true);
    SetTimer(h, TIMER, ms, None);
}
/// The same, unless something else happens before that.
unsafe fn later(h: HWND, ms: u32) {
    ARMED.set(false);
    SetTimer(h, TIMER, ms, None);
}
pub fn attach(app: *mut App) {
    APP.set(app)
}
pub fn app() -> *mut App {
    APP.get()
}
/// The timer went off while a dialog was open.
pub unsafe fn soon() {
    meanwhile(|a| a.remember_soon());
}
/// Use the app while Windows or a plugin runs a message loop of its own.
unsafe fn meanwhile<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    if plugin::busy() {
        APP.get().as_mut().map(f)
    } else {
        plugin::with(f)
    }
}
/// The window got another size or scale while Windows runs its own message loop, as
/// it does while an edge is dragged or a popup is open. `dpi` is 0 for only a size.
pub unsafe fn resized(dpi: isize) {
    meanwhile(|a| match dpi {
        0 => a.layout(),
        _ => a.command(110, dpi),
    });
}
/// Windows is shutting down or signing out. This can arrive inside a dialog, so
/// it goes straight to the app instead of through the message loop. False means
/// unsaved text would be lost.
pub unsafe fn ending() -> bool {
    let safe =
        |a: &mut App| enabled() && a.remember(true).is_ok() || !a.docs.iter().any(|d| d.dirty());
    meanwhile(safe).unwrap_or(true)
}

fn lock(dir: &Path) -> Option<fs::File> {
    fs::create_dir_all(dir).ok()?;
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(1)
        .open(dir.join("open"))
        .ok()
}
fn slot(n: usize) -> PathBuf {
    prefs::folder().join(if n == 1 {
        "tabs".to_string()
    } else {
        format!("tabs-{n}")
    })
}
/// Take the first free folder. Number 1 belongs to the main window.
fn claim(mut slots: std::ops::Range<usize>) -> bool {
    // What a crashed window left stays there until the main window takes it over.
    let left = |n| {
        let files = fs::read_dir(slot(n)).into_iter().flatten().flatten();
        files.into_iter().any(|e| e.file_name() != "open")
    };
    slots.any(|n| (n == 1 || !left(n)) && take(n))
}
fn take(n: usize) -> bool {
    let dir = slot(n);
    let Some(lock) = lock(&dir) else {
        return false;
    };
    STORE.with(|s| {
        *s.borrow_mut() = Store {
            dir,
            lock: Some(lock),
            extra: n > 1,
            next: 1,
            ..Default::default()
        }
    });
    true
}
/// The window is gone, so the next one can have its folder.
#[cfg(not(feature = "offline"))]
pub fn release() {
    STORE.with(|s| s.borrow_mut().lock = None)
}
/// Ask Windows to open SwiftPad again after it restarts the PC for an update.
/// Only the main window needs to, once, and not after a crash.
pub fn come_back() {
    use windows_sys::Win32::System::Recovery::*;
    static ONCE: std::sync::Once = std::sync::Once::new();
    if keeps() {
        ONCE.call_once(|| unsafe {
            RegisterApplicationRestart(null(), RESTART_NO_CRASH | RESTART_NO_HANG);
        });
    }
}
/// Keep the tabs of this window for the restart after an update, even if it usually
/// doesn't. True once all of it is on the disk.
#[cfg(not(feature = "offline"))]
pub unsafe fn carry(app: &mut App) -> bool {
    let was = enabled();
    if !was && !claim(2..100) {
        return false;
    }
    let number = STORE.with(|s| {
        let s = s.borrow();
        let name = s.dir.file_name()?.to_str()?;
        name.strip_prefix("tabs-")?.parse::<usize>().ok()
    });
    let done = app.remember(true).is_ok()
        && number.is_some_and(|n| {
            fs::File::create(prefs::folder().join(CARRY))
                .and_then(|mut f| {
                    f.write_all(n.to_string().as_bytes())?;
                    f.sync_all()
                })
                .is_ok()
        });
    if !done && !was {
        STORE.with(|s| s.borrow_mut().wipe())
    }
    done
}
/// Continue a window that an update restarted.
#[cfg(not(feature = "offline"))]
pub fn resume() -> bool {
    let at = prefs::folder().join(CARRY);
    let Ok(number) = fs::read_to_string(&at) else {
        return false;
    };
    let begun = Instant::now();
    let mut found = false;
    if let Some(n) = number.trim().parse().ok().filter(|&n: &usize| n > 1) {
        // The old window may still be closing.
        while slot(n).join("tabs.txt").is_file() && begun.elapsed() < Duration::from_secs(3) {
            if take(n) {
                found = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = fs::remove_file(at);
    RESUMED.set(found);
    found
}
/// Start remembering, or hand these files to the window that is already open.
/// True means another window took them.
pub unsafe fn start(files: &[String], separate: bool) -> bool {
    if separate {
        claim(2..100);
        return false;
    }
    // The other window may still be starting or closing, so keep trying a little.
    let begun = Instant::now();
    loop {
        // Without the folder, nothing can be written there.
        if claim(1..2) || !slot(1).is_dir() {
            return false;
        }
        let other = read_shared(&slot(1).join("open"))
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(0) as HWND;
        if !other.is_null() && hand_over(other, files) {
            return true;
        }
        if begun.elapsed() > Duration::from_secs(3) {
            claim(2..100);
            return false;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}
fn read_shared(p: &Path) -> Option<String> {
    use std::io::Read;
    let mut s = String::new();
    fs::OpenOptions::new()
        .read(true)
        .share_mode(7)
        .open(p)
        .ok()?
        .read_to_string(&mut s)
        .ok()?;
    Some(s)
}
unsafe fn hand_over(other: HWND, files: &[String]) -> bool {
    let mut id = 0;
    if GetWindowThreadProcessId(other, &mut id) == 0 {
        return false;
    }
    let mut name = [0u16; 32];
    let n = GetClassNameW(other, name.as_mut_ptr(), 32).max(0) as usize;
    if String::from_utf16_lossy(&name[..n]) != "SwiftPadWindow" {
        return false;
    }
    AllowSetForegroundWindow(id);
    let text: Vec<u16> = files.join("\n").encode_utf16().collect();
    let data = COPYDATASTRUCT {
        dwData: FILES,
        cbData: (text.len() * 2) as u32,
        lpData: text.as_ptr() as _,
    };
    let mut taken = 0;
    SendMessageTimeoutW(
        other,
        WM_COPYDATA,
        0,
        &data as *const _ as _,
        SMTO_ABORTIFHUNG,
        10000,
        &mut taken,
    ) != 0
        && taken == 1
}
/// Files from another SwiftPad.exe. They are opened from the message loop.
pub unsafe fn receive(h: HWND, p: isize) -> isize {
    if p == 0 || STORE.with(|s| s.try_borrow().map_or(true, |s| s.lock.is_none())) {
        return 0;
    }
    let data = &*(p as *const COPYDATASTRUCT);
    if data.dwData != FILES || data.cbData > 1 << 22 || data.cbData % 2 != 0 {
        return 0;
    }
    let mut text = vec![0u16; data.cbData as usize / 2];
    if !text.is_empty() {
        std::ptr::copy_nonoverlapping(
            data.lpData as *const u8,
            text.as_mut_ptr() as *mut u8,
            data.cbData as usize,
        );
    }
    let files = String::from_utf16_lossy(&text)
        .lines()
        .map(str::to_owned)
        .collect();
    QUEUE.with(|q| q.borrow_mut().push(files));
    PostMessageW(h, WM_APP + 2, 0, 0);
    1
}
/// Tell later copies of SwiftPad.exe which window to use.
pub unsafe fn announce(h: HWND) {
    STORE.with(|s| {
        if let Some(f) = &mut s.borrow_mut().lock {
            let _ = f.write_all(format!("{}", h as usize).as_bytes());
        }
    })
}
pub fn enabled() -> bool {
    STORE.with(|s| s.borrow().lock.is_some())
}
/// Whether closing keeps unsaved text, so there is nothing to ask about.
pub fn keeps() -> bool {
    STORE.with(|s| {
        let s = s.borrow();
        s.lock.is_some() && !s.extra
    })
}
/// Turn remembering on or off in this window. Off also deletes the copies.
pub fn toggle(on: bool) {
    if on {
        claim(1..100);
    } else {
        prompt::forget();
        STORE.with(|s| s.borrow_mut().wipe())
    }
}
/// The tab was closed, so its text is no longer needed.
pub fn forget(h: HWND) {
    STORE.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            for t in s.texts.iter_mut().filter(|t| t.h == h as usize) {
                t.h = 0
            }
        }
    });
    EDITED.with(|v| v.borrow_mut().retain(|e| e.0 != h as usize));
    replaced(h);
}
/// Put the window back where it was. True means it was maximised.
pub unsafe fn place(h: HWND) -> bool {
    let line = STORE.with(|s| {
        let mut s = s.borrow_mut();
        if s.lock.is_none() {
            return String::new();
        }
        let list = fs::read_to_string(s.dir.join("tabs.txt")).unwrap_or_default();
        if list.lines().next() != Some(HEAD) {
            return String::new();
        }
        s.window = list
            .lines()
            .find(|l| l.starts_with("window\t"))
            .unwrap_or("")
            .into();
        s.window.clone()
    });
    let v: Vec<i32> = line
        .split('\t')
        .skip(1)
        .filter_map(|n| n.parse().ok())
        .collect();
    let [left, top, right, bottom, max] = v[..] else {
        return false;
    };
    let mut p: WINDOWPLACEMENT = zeroed();
    p.length = size_of::<WINDOWPLACEMENT>() as u32;
    p.showCmd = SW_HIDE as u32;
    p.rcNormalPosition = RECT {
        left,
        top,
        right,
        bottom,
    };
    // A monitor may have been unplugged since then.
    if right - left >= 100
        && bottom - top >= 100
        && !MonitorFromRect(&p.rcNormalPosition, MONITOR_DEFAULTTONULL).is_null()
    {
        let dpi = GetDpiForWindow(h);
        SetWindowPlacement(h, &p);
        if GetDpiForWindow(h) != dpi {
            // On a monitor with another scale, Windows adjusts the size, but this one
            // is already right for it.
            SetWindowPlacement(h, &p);
        }
    }
    max == 1
}

/// A file being written: finished by the background thread.
struct Draft {
    file: fs::File,
    from: PathBuf,
    to: PathBuf,
}
impl Draft {
    fn new(to: PathBuf, parts: &[&[u8]]) -> io::Result<Self> {
        let from = to.with_extension("new");
        let mut file = fs::File::create(&from)?;
        for p in parts {
            file.write_all(p)?;
        }
        Ok(Self { file, from, to })
    }
    fn finish(self) -> io::Result<()> {
        self.file.sync_all()?;
        drop(self.file);
        replace_file(&self.from, &self.to)
    }
}
fn finish(drafts: Vec<Draft>, stale: Vec<PathBuf>) -> io::Result<()> {
    for d in drafts {
        d.finish()?;
    }
    // The list no longer mentions these.
    for p in stale {
        if p.is_dir() {
            let _ = fs::remove_dir_all(p);
        } else {
            let _ = fs::remove_file(p);
        }
    }
    Ok(())
}
fn named(number: u32) -> String {
    format!("{number}.txt")
}
fn extra(number: u32) -> String {
    format!("{number}.edit")
}
fn nanos(t: SystemTime) -> u128 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}
fn moment(n: u128) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::new((n / 1_000_000_000) as u64, (n % 1_000_000_000) as u32)
}

/// A stored text, and how it differs from the copy it is based on.
fn stored(dir: &Path, number: u32) -> Option<(Vec<u8>, Changes)> {
    let whole = fs::read(dir.join(named(number))).ok()?;
    if let Ok(file) = fs::read(dir.join(extra(number))) {
        if let Some(v) = Changes::apply(&whole, &file) {
            return Some(v);
        }
    }
    let changes = Changes::since(whole.len());
    Some((whole, changes))
}

/// One line of the list.
#[derive(Clone, Debug, Default, PartialEq)]
struct Tab {
    active: bool,
    caret: usize,
    anchor: usize,
    top: usize,
    page: Option<u64>,
    enc: usize,
    lang: Option<String>,
    stamp: Option<u128>,
    /// A newer version on disk that the user already declined to load.
    seen: Option<u128>,
    text: Option<u32>,
    marks: Vec<usize>,
    path: Option<String>,
    /// What a tab without a file is called. It has a line of its own.
    title: Option<String>,
}
impl Tab {
    /// The line with the name, which belongs to the number of the text.
    fn called(&self) -> String {
        match (&self.path, self.text, &self.title) {
            (None, Some(n), Some(t)) if !t.contains(char::is_control) => {
                format!("name\t{n}\t{t}\n")
            }
            _ => String::new(),
        }
    }
    fn write(&self, spot: bool) -> String {
        fn or<T: ToString>(v: &Option<T>) -> String {
            v.as_ref().map_or("-".into(), T::to_string)
        }
        let (caret, anchor, top) = if spot {
            (self.caret, self.anchor, self.top)
        } else {
            (0, 0, 0)
        };
        let marks: Vec<_> = self.marks.iter().map(usize::to_string).collect();
        [
            "tab".into(),
            (self.active as u8).to_string(),
            caret.to_string(),
            anchor.to_string(),
            top.to_string(),
            or(&self.page),
            self.enc.to_string(),
            or(&self.lang),
            or(&self.stamp),
            or(&self.seen),
            or(&self.text),
            marks.join(","),
            self.path.clone().unwrap_or_default(),
        ]
        .join("\t")
    }
    fn read(line: &str) -> Option<Self> {
        let v: Vec<&str> = line.splitn(13, '\t').collect();
        if v.len() != 13 || v[0] != "tab" {
            return None;
        }
        Some(Self {
            active: v[1] == "1",
            caret: v[2].parse().ok()?,
            anchor: v[3].parse().ok()?,
            top: v[4].parse().ok()?,
            page: v[5].parse().ok(),
            enc: v[6].parse().ok().filter(|&n| n < ENCODINGS.len())?,
            lang: (v[7] != "-").then(|| v[7].into()),
            stamp: v[8].parse().ok(),
            seen: v[9].parse().ok(),
            text: v[10].parse().ok(),
            marks: v[11].split(',').filter_map(|n| n.parse().ok()).collect(),
            path: (!v[12].is_empty()).then(|| v[12].into()),
            title: None,
        })
    }
}

impl Store {
    fn wipe(&mut self) {
        if let Some(job) = self.job.take() {
            let _ = job.join();
        }
        self.lock = None;
        if !self.dir.as_os_str().is_empty() {
            let _ = fs::remove_dir_all(&self.dir);
        }
        *self = Store::default();
        CHANGES.with(|v| v.borrow_mut().clear());
    }
    /// Write whatever changed. The last time, wait until it's safely on disk.
    unsafe fn write(&mut self, app: &App, last: bool) -> io::Result<()> {
        if self.lock.is_none() {
            return Ok(());
        }
        if let Some(job) = self.job.take() {
            if !last && !job.is_finished() {
                self.job = Some(job);
                again(app.h, 500);
                return Ok(());
            }
            let done = job
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("The backup stopped unexpectedly.")));
            if let Err(e) = done {
                self.redo();
                if !last {
                    return Err(e);
                }
            }
        }
        let edits = EDITED.take();
        let unsure = UNSURE.replace(false);
        for t in &mut self.texts {
            t.fresh &= !edits.iter().any(|e| e.0 == t.h);
        }
        let mut drafts = vec![];
        let mut stale = vec![];
        let mut wait = None;
        let mut pending = false;
        let mut list = format!("{HEAD}\n");
        if app.full.is_none() {
            let mut p: WINDOWPLACEMENT = zeroed();
            p.length = size_of::<WINDOWPLACEMENT>() as u32;
            if GetWindowPlacement(app.h, &mut p) != 0 {
                let r = p.rcNormalPosition;
                let max = IsZoomed(app.h) != 0
                    || IsIconic(app.h) != 0 && p.flags & WPF_RESTORETOMAXIMIZED != 0;
                self.window = format!(
                    "window\t{}\t{}\t{}\t{}\t{}",
                    r.left, r.top, r.right, r.bottom, max as u8
                );
            }
        }
        if !self.window.is_empty() {
            list += &self.window;
            list.push('\n');
        }
        let root = app.root.as_ref().filter(|_| chrome::panel_open());
        if let Some(p) = root.and_then(|p| p.to_str()) {
            list += &format!("folder\t{p}\n");
        }
        let mut key = list.clone();
        let mut used = vec![];
        // A tab that is only there to compare with doesn't come back.
        let active = app.partner(app.d().h).unwrap_or(app.d().h);
        for d in &app.docs {
            let mut tab = d.tab();
            tab.active = d.h == active;
            if d.dirty() {
                let at = self.texts.iter().position(|t| t.h == d.h as usize);
                let mut fresh = at.is_some_and(|i| self.texts[i].fresh);
                let size = d.get(2006);
                let typed = edits.iter().find(|e| e.0 == d.h as usize).map(|e| e.1);
                // Two parts, so the editor doesn't have to move any text.
                let gap = d.get(2644).min(size);
                let part = |from: usize, to: usize| {
                    let p = if to > from {
                        d.s(2643, from, (to - from) as _) as *const u8
                    } else {
                        std::ptr::NonNull::dangling().as_ptr() as *const u8
                    };
                    std::slice::from_raw_parts(p, to - from)
                };
                let mut changes = CHANGES.with(|v| {
                    let v = v.borrow();
                    let c = &v.iter().find(|c| c.0 == d.h as usize)?.1;
                    let few = c.size()? <= LARGE.max(size / 64);
                    (!fresh && at.is_some() && few && size > SHORT).then(|| {
                        c.write(|r, out| {
                            let middle = gap.clamp(r.start, r.end);
                            out.extend(part(r.start, middle));
                            out.extend(part(middle, r.end));
                        })
                    })
                });
                if let (true, Some(i)) = (unsure, at) {
                    // See if the files really lead to the text that is there.
                    let number = self.texts[i].number;
                    let same = if let Some(c) = &changes {
                        fs::read(self.dir.join(named(number)))
                            .ok()
                            .and_then(|b| Changes::apply(&b, c))
                    } else if fresh {
                        stored(&self.dir, number)
                    } else {
                        None
                    }
                    .is_some_and(|(t, _)| {
                        t.len() == size && t[..gap] == *part(0, gap) && t[gap..] == *part(gap, size)
                    });
                    if !same {
                        fresh = false;
                        changes = None;
                    }
                }
                let rest = Duration::from_secs(3);
                let busy = size > QUICK && typed.is_some_and(|t| t.elapsed() < rest);
                let pace = Duration::from_millis((size * 1000 / RATE) as u64);
                let soon = at
                    .and_then(|i| self.texts[i].whole)
                    .is_some_and(|t| t.elapsed() < pace);
                if !fresh && !last && changes.is_none() && (busy || soon || size > LIVE) {
                    if size <= LIVE {
                        wait = Some(1000);
                    }
                    pending = true;
                    // Ask again next time.
                    let when = typed.unwrap_or_else(Instant::now);
                    EDITED.with(|v| v.borrow_mut().push((d.h as usize, when)));
                    tab.text = at.map(|i| self.texts[i].number);
                } else {
                    let at = at.unwrap_or_else(|| {
                        self.texts.push(Text {
                            h: d.h as usize,
                            number: self.next,
                            fresh: false,
                            edits: false,
                            whole: None,
                        });
                        self.next += 1;
                        self.texts.len() - 1
                    });
                    let t = &mut self.texts[at];
                    if fresh {
                        // Nothing to do.
                    } else if let Some(bytes) = changes {
                        let to = self.dir.join(extra(t.number));
                        drafts.push(Draft::new(to, &[&bytes])?);
                        t.edits = true;
                    } else {
                        if t.edits {
                            // Those belong to the old copy, so the new one gets another
                            // number.
                            stale.push(self.dir.join(named(t.number)));
                            stale.push(self.dir.join(extra(t.number)));
                            t.number = self.next;
                            t.edits = false;
                            self.next += 1;
                        }
                        let to = self.dir.join(named(t.number));
                        drafts.push(Draft::new(to, &[part(0, gap), part(gap, size)])?);
                        t.whole = Some(Instant::now());
                        if size > SHORT {
                            follow(d.h, Changes::since(size))
                        } else {
                            replaced(d.h)
                        }
                    }
                    t.fresh = true;
                    tab.text = Some(t.number);
                }
            }
            if tab.path.is_none() && tab.text.is_none() {
                continue;
            }
            used.extend(tab.text);
            list += &tab.write(true);
            list.push('\n');
            key += &tab.write(false);
            key.push('\n');
            list += &tab.called();
            key += &tab.called();
        }
        for l in &self.away {
            list += l;
            list.push('\n');
            key += l;
        }
        self.texts.retain(|t| {
            let keep = used.contains(&t.number);
            if !keep {
                stale.push(self.dir.join(named(t.number)));
                if t.edits {
                    stale.push(self.dir.join(extra(t.number)))
                }
                replaced(t.h as HWND)
            }
            keep
        });
        if let Some(ms) = wait {
            again(app.h, ms)
        }
        // Rescued text stays where it was until all of it is stored here.
        let adopted = if pending {
            vec![]
        } else {
            std::mem::take(&mut self.adopted)
        };
        if list == self.written && drafts.is_empty() && adopted.is_empty() {
            return Ok(());
        }
        // Moving the caret isn't worth writing the list every two seconds.
        let calm = Duration::from_secs(30);
        let recent = self.at.map(|t| t.elapsed()).filter(|&t| t < calm);
        let same = key == self.key && adopted.is_empty() && !last;
        if let (Some(t), true) = (recent, same) {
            if wait.is_none() {
                later(app.h, (calm - t).as_millis() as u32 + 100)
            }
            if drafts.is_empty() {
                return Ok(());
            }
        } else {
            drafts.push(Draft::new(self.dir.join("tabs.txt"), &[list.as_bytes()])?);
            for (path, lock) in adopted {
                drop(lock);
                stale.push(path)
            }
            self.written = list;
            self.key = key;
            self.at = Some(Instant::now());
        }
        if last {
            let done = finish(drafts, stale);
            if done.is_err() {
                self.redo()
            }
            return done;
        }
        self.job = Some(
            std::thread::Builder::new()
                .stack_size(64 << 10)
                .spawn(move || finish(drafts, stale))?,
        );
        Ok(())
    }
    /// Something went wrong, so write everything the next time.
    fn redo(&mut self) {
        self.written.clear();
        self.key.clear();
        self.at = None;
        for t in &mut self.texts {
            t.fresh = false
        }
        CHANGES.with(|v| v.borrow_mut().clear());
    }
}

impl Doc {
    unsafe fn tab(&self) -> Tab {
        let mut marks = self.bookmarks();
        marks.truncate(1000);
        Tab {
            active: false,
            caret: self.get(2008),
            anchor: self.get(2009),
            top: self.get(2152),
            page: self.page.map(|p| p / PAGE),
            enc: ENCODINGS.iter().position(|e| *e == self.enc).unwrap_or(0),
            lang: self.picked.then(|| self.lang.name.into()),
            stamp: self.stamp.map(nanos),
            seen: self.seen.map(nanos),
            text: None,
            marks,
            path: self
                .path
                .as_ref()
                .and_then(|p| p.to_str())
                .map(str::to_owned),
            title: self.title.clone(),
        }
    }
}

/// Whether SwiftPad never ran here before. Closing it always leaves a list of
/// tabs, and turning that off leaves settings.
fn first() -> bool {
    let all = ["settings.txt", "recent.txt", "tabs/tabs.txt"];
    !all.iter().any(|f| prefs::folder().join(f).exists())
}
/// Write the tabs of Notepad++ as if they were open here last time. False if
/// there are none.
fn import(dir: &Path) -> bool {
    let Some((files, root)) = npp::read() else {
        return false;
    };
    let mut list = format!("{HEAD}\n");
    if let Some(p) = root.as_ref().and_then(|p| p.to_str()) {
        list += &format!("folder\t{p}\n");
    }
    let mut drives = Drives::default();
    let mut number = 0;
    for f in files {
        let saved = Path::new(&f.path).is_absolute();
        let mut tab = Tab {
            active: f.active,
            caret: f.caret,
            anchor: f.anchor,
            top: f.top,
            // Other tabs get theirs from the name of the file.
            lang: (!saved).then_some(f.lang),
            marks: f.marks,
            title: (!saved).then(|| f.path.clone()),
            path: saved.then_some(f.path),
            ..Default::default()
        };
        // Its copy of unsaved text has the encoding of the file.
        let unsaved = f.backup.filter(|p| drives.ready(p));
        if let Some(d) = unsaved.and_then(|p| crate::io::load(&p, 0, true).ok()) {
            if fs::write(dir.join(named(number + 1)), &d.bytes).is_ok() {
                number += 1;
                tab.text = Some(number);
                tab.enc = ENCODINGS.iter().position(|e| *e == d.enc).unwrap_or(0);
                // Windows counts from 1601.
                let since = (f.date as u128 * 100).checked_sub(11_644_473_600_000_000_000);
                tab.stamp = since.filter(|_| saved);
            }
        }
        if tab.path.is_some() || tab.text.is_some() {
            list += &tab.write(true);
            list.push('\n');
            list += &tab.called();
        }
    }
    fs::write(dir.join("tabs.txt"), list).is_ok()
}

/// Which drives and servers can be reached, without waiting long for any.
#[derive(Default)]
struct Drives(Vec<(PathBuf, bool)>);
impl Drives {
    fn ready(&mut self, path: &Path) -> bool {
        let Some(root) = path.ancestors().last().map(Path::to_path_buf) else {
            return false;
        };
        if let Some(known) = self.0.iter().find(|r| r.0 == root) {
            return known.1;
        }
        let name = root.to_string_lossy().into_owned();
        let far = name.starts_with("\\\\") || unsafe { GetDriveTypeW(w(&name).as_ptr()) } == 4;
        let ready = if far {
            let (tx, rx) = mpsc::channel();
            let root = root.clone();
            std::thread::spawn(move || tx.send(root.exists()));
            rx.recv_timeout(Duration::from_millis(1500))
                .unwrap_or(false)
        } else {
            root.exists()
        };
        self.0.push((root, ready));
        ready
    }
}
impl App {
    /// Store tabs and unsaved text.
    pub unsafe fn remember(&mut self, last: bool) -> io::Result<()> {
        KillTimer(self.h, TIMER);
        ARMED.set(false);
        STORE.with(|s| match s.try_borrow_mut() {
            Ok(mut s) => {
                let done = s.write(self, last);
                if done.is_err() {
                    s.redo()
                }
                done
            }
            Err(_) => Ok(()),
        })
    }
    /// Called by the timer. Problems show in the status bar, and closing
    /// SwiftPad asks about unsaved text if it still can't be stored.
    pub unsafe fn remember_soon(&mut self) {
        if let Err(e) = self.remember(false) {
            prefs::note(format!("Couldn't store unsaved text: {e}"));
        }
    }
    /// Close a window that asked about its unsaved text.
    pub fn discard(&self) {
        STORE.with(|s| {
            let mut s = s.borrow_mut();
            if s.extra {
                s.wipe()
            }
        })
    }
    /// Open files that another SwiftPad.exe was started with.
    pub unsafe fn arrivals(&mut self) {
        for files in QUEUE.take() {
            if IsIconic(self.h) != 0 {
                ShowWindow(self.h, SW_RESTORE);
            }
            SetForegroundWindow(self.h);
            self.launch(files);
        }
    }
    /// Open the files from a command line.
    pub unsafe fn launch(&mut self, files: Vec<String>) {
        let mut full = false;
        for f in files {
            if f == "--full" {
                full = true;
                continue;
            }
            let path = PathBuf::from(f);
            if path.is_dir() && self.docs.is_empty() {
                self.open(None, false)
            }
            self.open(Some(path), full);
        }
    }
    /// Bring back the tabs from last time, and unsaved text from windows that
    /// didn't close normally.
    pub unsafe fn reopen(&mut self) {
        let resumed = RESUMED.replace(false);
        if !keeps() && !resumed {
            return;
        }
        let dir = STORE.with(|s| s.borrow().dir.clone());
        let mut away = vec![];
        let mut whole = true;
        let mut drives = Drives::default();
        let mut gone = 0;
        let mut active = None;
        let (mut tabs, mut root) = Self::list(&dir);
        let first = !resumed && tabs.is_empty() && first();
        if first && import(&dir) {
            (tabs, root) = Self::list(&dir);
        }
        let top = tabs.iter().filter_map(|t| t.text).max().unwrap_or(0);
        STORE.with(|s| s.borrow_mut().next = top + 1);
        for t in tabs {
            let number = t.text;
            if let (Some(p), None) = (&t.path, number) {
                let ready = drives.ready(Path::new(p));
                if ready && !Path::new(p).is_file() {
                    gone += 1;
                    continue;
                }
                if !ready || !self.bring(&dir, &t) {
                    // Try again next time.
                    away.push(t.write(true));
                    continue;
                }
            } else if !self.bring(&dir, &t) {
                whole = false;
                continue;
            }
            let h = self.docs.last().unwrap().h as usize;
            if t.active {
                active = Some(self.docs.len() - 1)
            }
            if let Some(number) = number {
                let text = Text {
                    h,
                    number,
                    fresh: true,
                    edits: dir.join(extra(number)).exists(),
                    whole: None,
                };
                STORE.with(|s| s.borrow_mut().texts.push(text));
            }
        }
        let moved = if first { self.docs.len() } else { 0 };
        // Loading isn't editing.
        EDITED.with(|v| v.borrow_mut().clear());
        if !resumed {
            self.adopt()
        }
        let whole = whole && away.is_empty();
        STORE.with(|s| s.borrow_mut().away = away);
        if resumed && whole && !prefs::get().remember {
            // The copies were only for the restart.
            STORE.with(|s| s.borrow_mut().wipe())
        }
        if let Some(p) = root.filter(|p| drives.ready(p) && p.is_dir()) {
            if self.docs.is_empty() {
                self.open(None, false)
            }
            self.folder(p)
        }
        if self.docs.is_empty() {
            return;
        }
        self.i = 0;
        self.select(active.unwrap_or(0));
        let mut news = vec![];
        if moved > 0 {
            let text = format!("Opened {} from Notepad++", plural(moved, "tab"));
            news.push(locale::text(&text))
        }
        if gone > 0 {
            let verb = if gone == 1 { "is" } else { "are" };
            let text = format!("{} {verb} no longer there", plural(gone, "file"));
            news.push(locale::text(&text))
        }
        if !news.is_empty() {
            prefs::note(news.join(locale::word(". ")))
        }
    }
    /// Add the tabs of Notepad++ to the ones that are open.
    pub unsafe fn join_npp(&mut self) {
        // Their unsaved text only stops here on its way into the tabs.
        let dir = prefs::folder().join(format!("npp-{}", std::process::id()));
        let found = fs::create_dir_all(&dir).is_ok() && import(&dir);
        let (tabs, root) = if found {
            Self::list(&dir)
        } else {
            Default::default()
        };
        let empty = self.docs.len() == 1 && self.d().spare();
        let old = empty.then(|| self.d().h);
        // It makes room for theirs, which can have the same name.
        let name = old.and_then(|_| self.docs[0].title.take());
        let mut drives = Drives::default();
        let (mut moved, mut failed, mut front) = (0, 0, None);
        for t in &tabs {
            let same = match t.text {
                Some(n) => fs::read(dir.join(named(n)))
                    .ok()
                    .and_then(|b| self.docs.iter().find(|d| d.holds(&b))),
                None => {
                    let path = t.path.as_ref().map(PathBuf::from);
                    self.docs.iter().find(|d| d.path == path)
                }
            };
            let h = if let Some(d) = same {
                d.h
            } else if t.path.as_ref().is_none_or(|p| drives.ready(Path::new(p)))
                && self.bring(&dir, t)
            {
                moved += 1;
                let d = self.docs.last().unwrap();
                if d.path.is_some() {
                    plugin::note(plugin::OPENING, d.h as usize);
                    plugin::note(plugin::OPENED, d.h as usize);
                }
                d.h
            } else {
                failed += 1;
                continue;
            };
            if t.active {
                front = Some(h)
            }
        }
        let _ = fs::remove_dir_all(&dir);
        if moved > 0 {
            if let Some(old) = old {
                self.docs.remove(0);
                self.i = 0;
                plugin::forget(old);
                forget(old);
                DestroyWindow(old);
                plugin::note(plugin::CLOSED, old as usize);
            }
            let i = self.docs.iter().position(|d| Some(d.h) == front);
            self.select(i.unwrap_or(self.docs.len() - 1));
            arm(self.h);
        }
        if moved == 0 && old.is_some() {
            self.docs[0].title = name
        }
        // A folder that is open here stays.
        let root = root.filter(|p| self.root.is_none() && drives.ready(p) && p.is_dir());
        if let Some(p) = root {
            self.folder(p)
        }
        let mut news: String = match moved {
            0 if tabs.is_empty() => "Notepad++ has no tabs to open".into(),
            0 if failed == 0 => "The tabs of Notepad++ are already open".into(),
            0 => "No new tabs from Notepad++".into(),
            n => format!("Opened {} from Notepad++", plural(n, "tab")),
        };
        if failed > 0 {
            let more = format!("{} couldn't be opened", plural(failed, "file"));
            news = locale::text(&news) + locale::word(". ") + &locale::text(&more)
        }
        prefs::note(news)
    }
    /// Read a list of tabs. If it's damaged, every stored text becomes a tab.
    fn list(dir: &Path) -> (Vec<Tab>, Option<PathBuf>) {
        let list = fs::read_to_string(dir.join("tabs.txt")).unwrap_or_default();
        if list.lines().next() == Some(HEAD) {
            let root = list.lines().find_map(|l| l.strip_prefix("folder\t"));
            let mut tabs: Vec<_> = list.lines().filter_map(Tab::read).collect();
            for l in list.lines().filter_map(|l| l.strip_prefix("name\t")) {
                let Some((n, name)) = l.split_once('\t') else {
                    continue;
                };
                let n = n.parse().ok();
                if let Some(t) = tabs.iter_mut().find(|t| n.is_some() && t.text == n) {
                    t.title = Some(name.into())
                }
            }
            return (tabs, root.map(PathBuf::from));
        }
        let mut numbers: Vec<u32> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".txt")?.parse().ok())
            .collect();
        numbers.sort();
        let tab = |n| Tab {
            text: Some(n),
            ..Default::default()
        };
        (numbers.into_iter().map(tab).collect(), None)
    }
    /// Add one tab without showing it.
    unsafe fn bring(&mut self, dir: &Path, t: &Tab) -> bool {
        let mut path = t.path.as_ref().map(PathBuf::from);
        if path.is_some() && self.docs.iter().any(|d| d.path == path) {
            if t.text.is_none() {
                return false;
            }
            // Two windows had different unsaved versions, so keep both.
            path = None
        }
        let Some(mut d) = self.blank() else {
            return false;
        };
        d.path = path;
        let loaded = match t.text {
            None => {
                let at = t.page.unwrap_or(0) * PAGE;
                d.path
                    .clone()
                    .is_some_and(|p| d.read(&p, at, false).is_ok())
            }
            Some(n) => stored(dir, n).is_some_and(|(text, changes)| {
                let done = d.unsaved(t, text);
                follow(d.h, changes);
                done
            }),
        };
        if !loaded {
            DestroyWindow(d.h);
            return false;
        }
        if let Some(l) = t.lang.as_ref().and_then(|n| lang::named(n)) {
            d.set_lang(l);
            d.picked = true;
            d.theme();
        }
        for &line in &t.marks {
            d.s(2043, line, edit::BOOKMARK as _);
        }
        let end = d.get(2006);
        d.s(2160, t.anchor.min(end), t.caret.min(end) as _);
        d.s(2613, t.top, 0);
        self.call(&mut d, t.title.clone());
        self.docs.push(d);
        true
    }
    /// Take over text from windows that crashed or were cut off by a restart,
    /// and from the backups that SwiftPad 0.6 made.
    unsafe fn adopt(&mut self) {
        let mut found: Vec<_> = fs::read_dir(prefs::folder())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        found.sort();
        for p in found {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            if name.starts_with("tabs-") && p.is_dir() {
                let Some(lock) = lock(&p) else { continue };
                for t in Self::list(&p).0 {
                    if t.text.is_some() || t.path.as_ref().is_some_and(|p| Path::new(p).is_file()) {
                        self.bring(&p, &t);
                    }
                }
                STORE.with(|s| s.borrow_mut().adopted.push((p, Some(lock))));
            } else if name.ends_with(".recovery") {
                let lock = p.with_extension("lock");
                if fs::remove_file(&lock).is_err() && lock.exists() {
                    continue;
                }
                if let (Ok(b), Some(mut d)) = (fs::read(&p), self.blank()) {
                    d.unsaved(&Tab::default(), b);
                    self.call(&mut d, None);
                    self.docs.push(d);
                    STORE.with(|s| s.borrow_mut().adopted.push((p, None)));
                }
            }
        }
    }
}
impl Doc {
    /// Whether the tab has exactly this text, and it isn't saved.
    unsafe fn holds(&self, text: &[u8]) -> bool {
        let n = self.get(2006);
        self.dirty()
            && n == text.len()
            && (n == 0 || std::slice::from_raw_parts(self.get(2520) as *const u8, n) == text)
    }
    /// Fill the tab with text that was never saved.
    unsafe fn unsaved(&mut self, t: &Tab, bytes: Vec<u8>) -> bool {
        let stamp = t.stamp.map(moment);
        if let (Some(page), Some(p)) = (t.page, self.path.clone()) {
            // Part of a huge file. It only fits if the file is still the same.
            let same = self.read(&p, page * PAGE, false).is_ok()
                && self.stamp == stamp
                && self.page == Some(page * PAGE);
            if same {
                self.s(2171, 0, 0);
                self.get(2004);
                self.s(2001, bytes.len(), bytes.as_ptr() as _);
                self.changed = true;
                return true;
            }
            self.path = None;
        }
        let len = bytes.len();
        self.set_data(Data {
            range: 0..len as u64,
            bytes,
            enc: ENCODINGS[t.enc],
            page: None,
            len: len as u64,
            stamp: stamp.unwrap_or(SystemTime::UNIX_EPOCH),
        });
        // Without a date, saving won't mistake a missing file for a newer one.
        let there = self.path.as_ref().is_some_and(|p| p.exists());
        self.stamp = stamp.filter(|_| there);
        self.seen = t.seen.map(moment);
        self.changed = true;
        self.get(2006) == len
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tab_survives_the_list() {
        let t = Tab {
            active: true,
            caret: 12,
            anchor: 4,
            top: 3,
            page: Some(7),
            enc: 2,
            lang: Some("Rust".into()),
            stamp: Some(1_700_000_000_123_456_700),
            seen: Some(1_700_000_000_123_456_800),
            text: Some(9),
            marks: vec![1, 5],
            path: Some("C:\\a b\\ünï 文.txt".into()),
            title: None,
        };
        assert_eq!(Tab::read(&t.write(true)), Some(t.clone()));
        let still = Tab::read(&t.write(false)).unwrap();
        assert_eq!((still.caret, still.anchor, still.top), (0, 0, 0));
        assert_eq!(nanos(moment(t.stamp.unwrap())), t.stamp.unwrap());
        let plain = Tab::default();
        assert_eq!(Tab::read(&plain.write(true)), Some(plain));
        for bad in [
            "",
            "tab",
            "tab\t1\tx\t0\t0\t-\t0\t-\t-\t-\t-\t\t",
            "folder\tC:\\",
        ] {
            assert_eq!(Tab::read(bad), None);
        }
        assert_eq!(Tab::read("tab\t1\t0\t0\t0\t-\t9\t-\t-\t-\t-\t\t"), None);
    }
}
