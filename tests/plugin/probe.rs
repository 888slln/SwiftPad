//! A plugin for plugins.ps1. Its first command reads requests from `ask.txt` in the
//! plugins' settings folder and writes the answers to `answer.txt`, one per line.
//!
//! A request is a target, a message and two values: `main 77 0 "C:\a.txt"`. Targets
//! are the main window, both editors, and `direct` for the editor's function. Values
//! are numbers, "text", 'text in UTF-8', `*` for a buffer and `panel` for the panel.
#![crate_type = "cdylib"]
#![allow(non_snake_case, static_mut_refs, clippy::missing_safety_doc)]
use std::{ffi::c_void, fmt::Write, fs, ptr::null_mut};

type Window = *mut c_void;
#[link(name = "user32")]
extern "system" {
    fn SendMessageW(h: Window, m: u32, a: usize, b: isize) -> isize;
    fn SetWindowLongPtrW(h: Window, i: i32, v: isize) -> isize;
    fn LoadIconW(from: isize, name: usize) -> isize;
    fn GetMenu(h: Window) -> isize;
    fn CreatePopupMenu() -> isize;
    fn AppendMenuW(m: isize, flags: u32, id: usize, name: *const u16) -> i32;
    fn InsertMenuW(m: isize, at: u32, flags: u32, id: usize, name: *const u16) -> i32;
    fn GetSubMenu(m: isize, i: i32) -> isize;
    fn GetMenuItemID(m: isize, i: i32) -> u32;
    fn GetMenuItemCount(m: isize) -> i32;
    fn GetMenuState(m: isize, id: u32, by: u32) -> u32;
    fn GetMenuStringW(m: isize, i: u32, to: *mut u16, n: i32, by: u32) -> i32;
    fn CallWindowProcW(f: isize, h: Window, m: u32, a: usize, b: isize) -> isize;
    fn CreateWindowExW(
        extra: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Window,
        menu: isize,
        module: isize,
        data: isize,
    ) -> Window;
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(file: *const u16) -> isize;
    fn GetProcAddress(dll: isize, name: *const i8) -> isize;
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Handles {
    main: Window,
    left: Window,
    right: Window,
}
#[repr(C)]
pub struct Item {
    label: [u16; 64],
    action: Option<unsafe extern "C" fn()>,
    id: i32,
    checked: u8,
    keys: *const [u8; 4],
}
#[repr(C)]
pub struct Notice {
    from: Window,
    id: usize,
    code: u32,
    position: isize,
    ch: i32,
    mods: i32,
    kind: i32,
}
#[repr(C)]
struct Panel {
    h: Window,
    name: *const u16,
    id: i32,
    flags: u32,
    icon: isize,
    info: *const u16,
    float: [i32; 4],
    side: i32,
    file: *const u16,
}

static mut HANDLES: Handles = Handles {
    main: null_mut(),
    left: null_mut(),
    right: null_mut(),
};
static mut EVENTS: String = String::new();
static mut ITEMS: Vec<Item> = Vec::new();
static mut SHORTCUT: [u8; 4] = [1, 1, 0, b'Q'];
static mut BEFORE: isize = 0;
static mut KEYS: usize = 0;
static mut PANEL: Window = null_mut();
static mut SETUPS: usize = 0;
static mut FALL: bool = false;
static mut SETTINGS: String = String::new();

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn text(p: &[u16]) -> String {
    String::from_utf16_lossy(&p[..p.iter().position(|c| *c == 0).unwrap_or(p.len())])
}
unsafe fn settings() -> String {
    let mut b = vec![0u16; 1024];
    SendMessageW(HANDLES.main, 2024 + 46, b.len(), b.as_mut_ptr() as isize);
    text(&b)
}
unsafe extern "system" fn watch(h: Window, m: u32, a: usize, b: isize) -> isize {
    KEYS += (m == 0x102) as usize;
    CallWindowProcW(BEFORE, h, m, a, b)
}
unsafe extern "C" fn ask() {
    let folder = settings();
    let mut out = String::new();
    for line in fs::read_to_string(format!("{folder}\\ask.txt"))
        .unwrap_or_default()
        .lines()
    {
        let answer = request(line);
        let _ = writeln!(out, "{answer}");
    }
    fs::write(format!("{folder}\\answer.new"), out).unwrap();
    fs::rename(
        format!("{folder}\\answer.new"),
        format!("{folder}\\answer.txt"),
    )
    .unwrap();
}
unsafe fn request(line: &str) -> String {
    let words: Vec<&str> = split(line);
    match words[0] {
        "events" => return std::mem::take(&mut EVENTS),
        "setups" => return SETUPS.to_string(),
        "keys" => return KEYS.to_string(),
        // Watch the editor's messages, as many plugins do.
        "watch" => {
            BEFORE = SetWindowLongPtrW(HANDLES.left, -4, watch as *const () as isize);
            return "1".into();
        }
        // The rows of the menu with all plugins, and whether a command has a tick.
        "menu" => {
            let menu = SendMessageW(HANDLES.main, 2024 + 25, 0, 0);
            return rows(menu).join("|");
        }
        // The rows of one plugin.
        "rows" => {
            let menu = SendMessageW(HANDLES.main, 2024 + 25, 0, 0);
            let at = rows(menu)
                .iter()
                .position(|r| *r == words[1].trim_matches('"'));
            let Some(at) = at else { return String::new() };
            let menu = GetSubMenu(menu, at as i32);
            let ids = (0..).map(|i| GetMenuItemID(menu, i) as i32);
            let rows = rows(menu).into_iter().zip(ids);
            return rows
                .map(|(r, id)| format!("{id} {r}"))
                .collect::<Vec<_>>()
                .join("|");
        }
        "ticked" => {
            let menu = SendMessageW(HANDLES.main, 2024 + 25, 1, 0);
            return (GetMenuState(menu, words[1].parse().unwrap(), 0) >> 3 & 1).to_string();
        }
        // The names of all open files.
        "names" => {
            let mut names = vec![[0u16; 260]; 20];
            let to: Vec<_> = names.iter_mut().map(|n| n.as_mut_ptr()).collect();
            let m = 2024 + words[1].parse::<u32>().unwrap();
            let n = SendMessageW(HANDLES.main, m, to.as_ptr() as usize, 20) as usize;
            return names[..n]
                .iter()
                .map(|n| text(n))
                .collect::<Vec<_>>()
                .join("|");
        }
        // Read and find text in an editor: the left one, or one made for this.
        "ranges" => {
            let own = words[1] == "own";
            let h = if own {
                SendMessageW(HANDLES.main, 2024 + 20, 0, 0) as Window
            } else {
                HANDLES.left
            };
            if own {
                SendMessageW(h, 2181, 0, c"one two".as_ptr() as isize);
            }
            let direct = SendMessageW(h, 2184, 0, 0);
            let direct: Direct = std::mem::transmute(direct);
            let p = SendMessageW(h, 2185, 0, 0);
            return ranges(&|m, a, b| SendMessageW(h, m, a, b))
                + "|"
                + &ranges(&|m, a, b| direct(p, m, a, b));
        }
        "crash" => return (*(8 as *const i32)).to_string(),
        // Crash as soon as something happens.
        "fall" => {
            FALL = true;
            return "1".into();
        }
        // Add a menu to the bar in front of this one, and list what is in the bar.
        "bar" => {
            let (bar, own) = (GetMenu(HANDLES.main), CreatePopupMenu());
            AppendMenuW(own, 0, 22004, wide("Mark").as_ptr());
            InsertMenuW(bar, 9, 0x410, own as usize, wide("&Extra").as_ptr());
            return rows(bar).join("|");
        }
        "panel" => return panel(words[1].parse().unwrap()),
        _ => {}
    }
    let mut buffer = vec![0u16; 40000];
    let mut held: Vec<Vec<u8>> = vec![];
    let mut value = |s: &str| -> isize {
        if s == "*" {
            buffer.as_mut_ptr() as isize
        } else if s == "panel" {
            PANEL as isize
        } else if let Some(t) = s.strip_prefix('"') {
            let t = wide(t.trim_end_matches('"'));
            held.push(t.iter().flat_map(|c| c.to_le_bytes()).collect());
            held.last().unwrap().as_ptr() as isize
        } else if let Some(t) = s.strip_prefix('\'') {
            held.push(t.trim_end_matches('\'').bytes().chain([0]).collect());
            held.last().unwrap().as_ptr() as isize
        } else {
            s.parse().unwrap()
        }
    };
    let (m, a, b) = (
        words[1].parse::<u32>().unwrap(),
        value(words[2]),
        value(words[3]),
    );
    let r = match words[0] {
        "direct" => {
            let f = SendMessageW(HANDLES.left, 2184, 0, 0);
            let p = SendMessageW(HANDLES.left, 2185, 0, 0);
            let f: Direct = std::mem::transmute(f);
            f(p, m, a as usize, b)
        }
        // The same from another thread.
        "thread" => {
            let h = HANDLES.main as usize;
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let r = SendMessageW(h as Window, 2024 + m, a as usize, b);
                fs::write(format!("{}\\thread.txt", settings()), r.to_string()).unwrap();
                let _ = tx.send(());
            });
            drop(rx);
            0
        }
        "left" => SendMessageW(HANDLES.left, m, a as usize, b),
        "right" => SendMessageW(HANDLES.right, m, a as usize, b),
        "file" => SendMessageW(HANDLES.main, 4024 + m, a as usize, b),
        "command" => SendMessageW(HANDLES.main, 0x111, a as usize, 0),
        _ => SendMessageW(HANDLES.main, 2024 + m, a as usize, b),
    };
    if line.contains('*') {
        let bytes: &[u8] = std::slice::from_raw_parts(buffer.as_ptr().cast(), 80000);
        // Editors answer in UTF-8, the main window in UTF-16.
        let s = if bytes[0] != 0 && bytes[1] != 0 {
            String::from_utf8_lossy(bytes.split(|c| *c == 0).next().unwrap()).into_owned()
        } else {
            text(&buffer)
        };
        let n = i32::from_le_bytes(bytes[..4].try_into().unwrap());
        format!("{r}|{n}|{s}")
    } else {
        r.to_string()
    }
}
type Direct = unsafe extern "C" fn(isize, u32, usize, isize) -> isize;
/// Notepad++ has 64-bit positions in these.
unsafe fn ranges(ask: &dyn Fn(u32, usize, isize) -> isize) -> String {
    #[repr(C)]
    struct Range(isize, isize, *mut u8, isize, isize);
    let read = |m, from, to, step| {
        let mut b = [0u8; 100];
        let r = Range(from, to, b.as_mut_ptr(), 0, 0);
        ask(m, 0, &raw const r as isize);
        let b: Vec<_> = b.iter().step_by(step).map(|c| *c).collect();
        let n = b.iter().position(|c| *c == 0).unwrap();
        String::from_utf8_lossy(&b[..n]).into_owned()
    };
    let (text, styled) = (read(2162, 1, 5, 1), read(2015, 0, 3, 2));
    let r = Range(0, 100, c"t".as_ptr() as *mut u8, -1, -1);
    let at = ask(2150, 0, &raw const r as isize);
    format!("{text},{styled},{at},{},{}", r.3, r.4)
}
unsafe fn rows(menu: isize) -> Vec<String> {
    let row = |i| {
        let mut b = [0u16; 100];
        GetMenuStringW(menu, i, b.as_mut_ptr(), 100, 1024);
        text(&b)
    };
    (0..GetMenuItemCount(menu).max(0) as u32).map(row).collect()
}
/// Words, with quoted ones kept together.
fn split(line: &str) -> Vec<&str> {
    let mut v = vec![];
    let mut rest = line.trim();
    while !rest.is_empty() {
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
        let end = match quote {
            Some(q) => rest[1..].find(q).map_or(rest.len(), |i| i + 2),
            None => rest.find(' ').unwrap_or(rest.len()),
        };
        v.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    v
}
unsafe fn panel(side: u32) -> String {
    if PANEL.is_null() {
        let (class, title) = (wide("STATIC"), wide("Text in a panel"));
        PANEL = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0x80c0_0000,
            0,
            0,
            200,
            200,
            HANDLES.main,
            0,
            0,
            0,
        );
        let (name, info, file) = (wide("Probe panel"), wide("more"), wide("Probe.dll"));
        let d = Panel {
            h: PANEL,
            name: name.as_ptr(),
            id: 2,
            flags: side << 28 | 4,
            icon: 0,
            info: info.as_ptr(),
            float: [0; 4],
            side: 0,
            file: file.as_ptr(),
        };
        SendMessageW(HANDLES.main, 2024 + 33, 0, &raw const d as isize);
        // SwiftPad may read these again later.
        std::mem::forget((name, info, file));
    } else {
        SendMessageW(HANDLES.main, 2024 + 30, 0, PANEL as isize);
    }
    (PANEL as usize).to_string()
}
unsafe extern "C" fn show() {
    panel(1);
}
unsafe extern "C" fn crash() {
    request("crash");
}
unsafe extern "C" fn mark() {
    let id = ITEMS[4].id as usize;
    ITEMS[4].checked ^= 1;
    SendMessageW(HANDLES.main, 2024 + 40, id, ITEMS[4].checked as isize);
}
#[no_mangle]
pub unsafe extern "C" fn setInfo(h: Handles) {
    HANDLES = h;
    SETUPS += 1;
}
#[no_mangle]
pub extern "C" fn getName() -> *const u16 {
    Box::leak(wide("Probe").into_boxed_slice()).as_ptr()
}
#[no_mangle]
pub extern "C" fn isUnicode() -> i32 {
    1
}
#[no_mangle]
pub unsafe extern "C" fn getFuncsArray(count: *mut i32) -> *mut Item {
    if ITEMS.is_empty() {
        let actions: [(&str, Option<unsafe extern "C" fn()>); 5] = [
            ("Ask", Some(ask)),
            ("", None),
            ("Panel", Some(show)),
            ("Crash", Some(crash)),
            ("Mark", Some(mark)),
        ];
        for (name, action) in actions {
            let mut label = [0; 64];
            for (to, c) in label.iter_mut().zip(name.encode_utf16()) {
                *to = c
            }
            ITEMS.push(Item {
                label,
                action,
                id: 0,
                checked: 0,
                keys: if name == "Mark" {
                    &raw const SHORTCUT
                } else {
                    std::ptr::null()
                },
            });
        }
    }
    *count = ITEMS.len() as i32;
    ITEMS.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn beNotified(n: *const Notice) {
    let n = &*n;
    if FALL {
        request("crash");
    }
    // Painting and caret updates come all the time.
    if matches!(n.code, 2007 | 2013) {
        return;
    }
    // The time to add a button to the toolbar: a bitmap, and icons for both themes.
    if n.code == 1002 {
        let icon = LoadIconW(0, 32516);
        let icons = [0, icon, icon];
        SendMessageW(HANDLES.main, 2024 + 101, 22004, icons.as_ptr() as isize);
    }
    let from = if n.from == HANDLES.main {
        "main".into()
    } else if n.from == HANDLES.left {
        "left".into()
    } else if n.from == HANDLES.right {
        "right".into()
    } else {
        (n.from as usize).to_string()
    };
    let kind = if n.code == 2008 { n.kind & 3 } else { 0 };
    let _ = write!(EVENTS, "{}:{from}:{}:{kind} ", n.code, n.id);
    // Nobody can ask any more after the last one.
    if n.code == 1009 {
        SETTINGS = settings();
        let _ = fs::write(format!("{SETTINGS}\\last.txt"), &EVENTS);
    }
}
// A language: the one for settings files, under another name.
#[no_mangle]
pub extern "C" fn GetLexerCount() -> i32 {
    1
}
#[no_mangle]
pub unsafe extern "C" fn GetLexerName(_: u32, to: *mut u8, _: i32) {
    std::ptr::copy_nonoverlapping(c"Probe words".as_ptr().cast(), to, 12)
}
#[no_mangle]
pub unsafe extern "C" fn CreateLexer(_: *const i8) -> isize {
    let dll = LoadLibraryW(wide("Lexilla.dll").as_ptr());
    let f = GetProcAddress(dll, c"CreateLexer".as_ptr());
    let f: unsafe extern "system" fn(*const i8) -> isize = std::mem::transmute(f);
    f(c"props".as_ptr())
}
/// SwiftPad has to let go of a plugin before it ends. `ending` is only empty then.
#[no_mangle]
pub unsafe extern "system" fn DllMain(_: isize, what: u32, ending: *const c_void) -> i32 {
    if what == 0 && ending.is_null() && !SETTINGS.is_empty() {
        let _ = fs::write(format!("{SETTINGS}\\unloaded.txt"), "");
    }
    1
}
#[no_mangle]
pub extern "C" fn messageProc(_: u32, _: usize, _: isize) -> isize {
    1
}
