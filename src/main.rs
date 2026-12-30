#![windows_subsystem = "windows"]
// The setup program only uses the pop-ups and the installer.
#![cfg_attr(feature = "setup", allow(dead_code, unused_imports))]
mod changes;
mod chrome;
mod column;
mod compare;
mod diff;
mod edit;
mod features;
mod find;
mod hook;
mod install;
mod io;
mod lang;
mod large;
mod late;
mod menus;
mod outline;
mod pattern;
mod plugin;
mod prefs;
mod replace;
mod scan;
mod session;
mod sheet;
mod shell;
mod tidy;
mod view;
use io::*;
use sheet::Tone;
use std::{
    cell::RefCell,
    ffi::{CString, OsString},
    mem::*,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr::*,
    sync::mpsc,
    time::SystemTime,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        Com::*,
        LibraryLoader::*,
        Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy},
        SystemInformation::{GetLocalTime, GetTickCount},
        Threading::{GetCurrentProcess, GetCurrentThreadId, SetProcessWorkingSetSize},
    },
    UI::{
        Controls::{Dialogs::*, DRAWITEMSTRUCT, MEASUREITEMSTRUCT},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
fn frombuf(b: &[u16]) -> PathBuf {
    OsString::from_wide(&b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())]).into()
}
unsafe fn send(h: HWND, m: u32, a: usize, b: isize) -> isize {
    SendMessageW(h, m, a, b)
}
fn replaced(n: usize) {
    prefs::note(format!("{n} replacement{}", if n == 1 { "" } else { "s" }));
}
unsafe fn title(h: HWND, s: &str) {
    SetWindowTextW(h, w(s).as_ptr());
}
unsafe fn value(h: HWND) -> String {
    let mut b = vec![0; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32);
    String::from_utf16_lossy(&b[..n as usize])
}
unsafe fn child(h: HWND, class: &str, label: &str, style: u32, id: usize) -> HWND {
    let a = CreateWindowExW(
        0,
        w(class).as_ptr(),
        w(label).as_ptr(),
        WS_CHILD | style,
        0,
        0,
        1,
        1,
        h,
        id as _,
        GetModuleHandleW(null()),
        null(),
    );
    send(a, WM_SETFONT, UI.with(|u| u.borrow().font as usize), 0);
    a
}
/// A list along the side of the window. Its rows are drawn from `UI`.
unsafe fn side_list(h: HWND, id: usize, row: i32, count: usize) -> HWND {
    let style = WS_VSCROLL
        | LBS_NODATA as u32
        | LBS_NOTIFY as u32
        | LBS_OWNERDRAWFIXED as u32
        | LBS_NOINTEGRALHEIGHT as u32;
    let list = child(h, "LISTBOX", "", style, id);
    send(list, LB_SETITEMHEIGHT, 0, px(row) as _);
    send(list, LB_SETCOUNT, count, 0);
    chrome::see_through(list, h);
    chrome::theme(list, UI.with(|u| u.borrow().dark));
    list
}
/// Height of a row in the folder panel.
const FILE_ROW: i32 = 22;
unsafe fn field_margins(h: HWND) {
    send(h, 0xd3, 3, (px(2) | (px(2) << 16)) as _);
}
/// Paint a control again. Without a control, Windows would repaint everything.
unsafe fn redraw(h: HWND) {
    if !h.is_null() {
        InvalidateRect(h, null(), 1);
    }
}
unsafe fn dialog(h: HWND, save: bool, name: &str) -> Vec<PathBuf> {
    let mut b = vec![0u16; 32768];
    for (i, c) in name.encode_utf16().take(260).enumerate() {
        b[i] = c
    }
    let mut d: OPENFILENAMEW = zeroed();
    d.lStructSize = size_of_val(&d) as _;
    d.hwndOwner = h;
    d.lpstrFile = b.as_mut_ptr();
    d.nMaxFile = b.len() as _;
    let filter = w("All files\0*.*\0Text files\0*.txt\0");
    d.lpstrFilter = filter.as_ptr();
    d.Flags = OFN_EXPLORER
        | OFN_NOCHANGEDIR
        | OFN_PATHMUSTEXIST
        | if save {
            OFN_OVERWRITEPROMPT
        } else {
            OFN_FILEMUSTEXIST | OFN_ALLOWMULTISELECT
        };
    let ok = if save {
        late::GetSaveFileNameW(&mut d)
    } else {
        late::GetOpenFileNameW(&mut d)
    };
    if ok == 0 {
        return vec![];
    }
    let mut parts = b
        .split(|&v| v == 0)
        .take_while(|s| !s.is_empty())
        .map(frombuf);
    let Some(base) = parts.next() else {
        return vec![];
    };
    let files: Vec<_> = parts.map(|s| base.join(s)).collect();
    if files.is_empty() {
        vec![base]
    } else {
        files
    }
}
const CMD: u32 = WM_APP + 1;
// Entries with id 0 are separators. Ids from SUB insert a prepared submenu.
const SUB: usize = 1_000_000;
unsafe fn build(items: &[(usize, &str)], subs: &[HMENU]) -> HMENU {
    let m = CreatePopupMenu();
    for &(id, label) in items {
        if id == 0 {
            AppendMenuW(m, MF_SEPARATOR, 0, null());
        } else if id >= SUB {
            AppendMenuW(m, MF_POPUP, subs[id - SUB] as usize, w(label).as_ptr());
        } else {
            AppendMenuW(m, MF_STRING, id, w(label).as_ptr());
        }
    }
    m
}
unsafe fn menu() {
    let sep = (0, "");
    let recent = CreatePopupMenu();
    let large = build(
        &[
            (45, "Edit this page"),
            (18, "Load whole file"),
            sep,
            (46, "Jump to page…\tCtrl+J"),
            (16, "Previous page\tAlt+Left"),
            (17, "Next page\tAlt+Right"),
            (39, "First page"),
            (40, "Last page"),
        ],
        &[],
    );
    let eol = build(
        &[
            (31, "Windows (CR LF)"),
            (32, "Unix (LF)"),
            (33, "Old Mac (CR)"),
        ],
        &[],
    );
    let case = build(
        &[
            (2341, "UPPERCASE\tCtrl+Shift+U"),
            (2340, "lowercase\tCtrl+U"),
            (319, "Title Case"),
            (320, "Invert case"),
        ],
        &[],
    );
    let lines = build(
        &[
            (2469, "Duplicate line or selection\tCtrl+D"),
            (2338, "Delete line\tCtrl+Shift+L"),
            (2620, "Move up\tCtrl+Shift+Up"),
            (2621, "Move down\tCtrl+Shift+Down"),
            (318, "Join lines\tCtrl+J"),
            sep,
            (26, "Sort ascending"),
            (310, "Sort descending"),
            (311, "Sort by number"),
            (312, "Reverse order"),
            sep,
            (27, "Remove duplicate lines"),
            (315, "Remove blank lines"),
        ],
        &[],
    );
    let blanks = build(
        &[
            (313, "Trim trailing space"),
            (314, "Trim leading space"),
            sep,
            (316, "Tabs to spaces"),
            (317, "Leading spaces to tabs"),
        ],
        &[],
    );
    let comment = build(
        &[
            (325, "Toggle line comment\tCtrl+Q"),
            (326, "Toggle block comment\tCtrl+Shift+Q"),
        ],
        &[],
    );
    let clip = build(
        &[(328, "Full path"), (329, "File name"), (330, "Folder path")],
        &[],
    );
    let marks = build(
        &[
            (22, "Toggle bookmark\tCtrl+F2"),
            (23, "Next bookmark\tF2"),
            (324, "Previous bookmark\tShift+F2"),
            (323, "Clear all bookmarks"),
            sep,
            (321, "Copy bookmarked lines"),
            (322, "Remove bookmarked lines"),
        ],
        &[],
    );
    let zoom = build(
        &[
            (2333, "Zoom in\tCtrl+Plus"),
            (2334, "Zoom out\tCtrl+Minus"),
            (28, "Reset zoom\tCtrl+0"),
        ],
        &[],
    );
    let tab = build(&[(381, "2"), (382, "4"), (383, "8")], &[]);
    let subs = [
        recent, large, eol, case, lines, blanks, comment, clip, marks, zoom, tab,
    ];
    let languages: Vec<_> = lang::LANGS
        .iter()
        .enumerate()
        .map(|(i, l)| (400 + i, l.name))
        .collect();
    let menus: [&[(usize, &str)]; 11] = [
        &[
            (1, "New\tCtrl+N"),
            (510, "Open new window\tCtrl+Shift+N"),
            (2, "Open…\tCtrl+O"),
            (3, "Open folder…\tCtrl+Shift+O"),
            (SUB, "Recent files"),
            (307, "Reopen closed tab\tCtrl+Shift+T"),
            sep,
            (4, "Save\tCtrl+S"),
            (5, "Save as…\tCtrl+Shift+S"),
            (302, "Save a copy as…"),
            (6, "Save all"),
            (301, "Reload from disk"),
            sep,
            (308, "Show in File Explorer"),
            (349, "Open in default app"),
            (348, "Open PowerShell here"),
            (SUB + 1, "Large file"),
            sep,
            (54, "Save session"),
            (55, "Restore session"),
            sep,
            (346, "Print…"),
            sep,
            (7, "Close\tCtrl+W"),
            (303, "Close all\tCtrl+Shift+W"),
            (304, "Close all but this"),
            (8, "Exit\tAlt+F4"),
        ],
        &[
            (2176, "Undo\tCtrl+Z"),
            (2011, "Redo\tCtrl+Y"),
            sep,
            (2177, "Cut\tCtrl+X"),
            (2178, "Copy\tCtrl+C"),
            (2179, "Paste\tCtrl+V"),
            (2013, "Select all\tCtrl+A"),
            (338, "Select next occurrence\tCtrl+Shift+D"),
            (502, "Column editor…\tAlt+C"),
            sep,
            (SUB + 4, "Lines"),
            (SUB + 3, "Convert case"),
            (SUB + 6, "Comment"),
            (SUB + 5, "Blank space"),
            (SUB + 2, "Line endings"),
            sep,
            (347, "Complete word\tCtrl+Space"),
            (327, "Insert date and time"),
            (SUB + 7, "Copy to clipboard"),
            sep,
            (344, "Read-only"),
        ],
        &[
            (10, "Find…\tCtrl+F"),
            (11, "Replace…\tCtrl+H"),
            (48, "Find in files…\tCtrl+Shift+F"),
            (505, "Replace in files…\tCtrl+Shift+H"),
            (508, "Undo replace in files…"),
            (20, "Find next\tF3"),
            (21, "Find previous\tShift+F3"),
            sep,
            (336, "Find selected word\tCtrl+F3"),
            (337, "Find selected word backwards\tCtrl+Shift+F3"),
            (333, "Count matches"),
            (331, "Mark all matches"),
            (332, "Clear marks"),
            sep,
            (12, "Go to line…\tCtrl+G"),
            (334, "Go to matching bracket\tCtrl+B"),
            (335, "Select to matching bracket"),
            (SUB + 8, "Bookmarks"),
            sep,
            (42, "Filter files by name…\tCtrl+P"),
            (43, "Refresh folder\tF5"),
        ],
        &[
            (14, "Folder panel"),
            (374, "Document map"),
            (500, "Function list"),
            (49, "Split view\tF6"),
            sep,
            (13, "Word wrap"),
            (24, "Show whitespace"),
            (25, "Show line endings"),
            (372, "Show indent guides"),
            (373, "Show line numbers"),
            sep,
            (58, "Fold all"),
            (59, "Unfold all"),
            (SUB + 9, "Zoom"),
            sep,
            (9, "Next tab\tCtrl+Tab"),
            (377, "Previous tab\tCtrl+Shift+Tab"),
            sep,
            (375, "Follow file changes"),
            (370, "Always on top"),
            (371, "Full screen\tF11"),
            (15, "Switch between light and dark"),
        ],
        &[
            (394, "ANSI"),
            (34, "UTF-8"),
            (35, "UTF-8 with BOM"),
            (37, "UTF-16 BE with BOM"),
            (36, "UTF-16 LE with BOM"),
        ],
        &languages,
        &[
            (380, "Editor font…"),
            (390, "Larger text"),
            (391, "Smaller text"),
            sep,
            (SUB + 10, "Tab width"),
            (384, "Insert spaces for tabs"),
            (385, "Auto-indent"),
            (386, "Suggest words while typing"),
            (387, "Close brackets and quotes"),
            sep,
            (388, "Remember tabs and unsaved text"),
            sep,
            (509, "Text files in Windows…"),
        ],
        &[
            (514, "Compare two files…\tF8"),
            (515, "Compare with the saved version"),
            (516, "Next difference\tF7"),
            (517, "Previous difference\tShift+F7"),
            (518, "Ignore spaces when comparing"),
            sep,
            (511, "Tidy JSON or XML\tCtrl+Shift+J"),
            (512, "Minify JSON or XML"),
            (513, "Check JSON or XML"),
            sep,
            (339, "Document summary"),
            sep,
            (340, "Copy MD5"),
            (341, "Copy SHA-1"),
            (342, "Copy SHA-256"),
            (343, "Copy SHA-512"),
        ],
        &[
            (51, "Start or stop recording\tCtrl+Shift+R"),
            (52, "Play once\tCtrl+Shift+P"),
            (53, "Play ten times"),
        ],
        &[(64, "Load plugin…")],
        &[(41, "About SwiftPad")],
    ];
    let bar = CreatePopupMenu();
    for (name, items) in chrome::MENUS.iter().zip(menus) {
        AppendMenuW(
            bar,
            MF_POPUP,
            build(items, &subs) as usize,
            w(name).as_ptr(),
        );
    }
    UI.with(|u| {
        let s = &mut u.borrow_mut().skin;
        s.menu = bar;
        s.recent = recent;
        s.large = large;
        s.eol = eol;
    });
}
#[derive(Default)]
struct Ui {
    skin: chrome::Skin,
    font: HFONT,
    dark: bool,
    tabs: Vec<String>,
    active: usize,
    first: usize,
    status: String,
    entries: Vec<Entry>,
    rows: Vec<usize>,
    side: i32,
    folder: String,
    paged: bool,
    prefs: prefs::Prefs,
    lang: &'static lang::Lang,
    noted: Option<std::time::Instant>,
}
thread_local! {static UI:RefCell<Ui>=RefCell::new(Ui::default());}
thread_local! {static PACE:std::cell::Cell<u8>=const{std::cell::Cell::new(8)};}
fn px(i: i32) -> i32 {
    i * chrome::DPI.get() / 96
}
/// 1234567 as 1,234,567.
fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',')
        }
        out.push(c)
    }
    out
}
fn rgb(v: u32) -> u32 {
    v.swap_bytes() >> 8
}
unsafe fn rect(dc: HDC, x: i32, y: i32, r: i32, b: i32, color: u32) {
    let brush = CreateSolidBrush(rgb(color));
    FillRect(
        dc,
        &RECT {
            left: x,
            top: y,
            right: r,
            bottom: b,
        },
        brush,
    );
    DeleteObject(brush);
}
unsafe fn size(h: HWND) -> (i32, i32) {
    let mut a = zeroed();
    GetClientRect(h, &mut a);
    (a.right, a.bottom)
}
/// The find bar: id and label. The first two and "1" are text fields.
const BAR: [(usize, &str); 15] = [
    (70, ""),
    (71, ""),
    (61, "Next"),
    (62, "Replace"),
    (63, "Replace all"),
    (65, "Aa"),
    (66, ".*"),
    (67, "×"),
    (68, "W"),
    (21, ""),
    (333, "Count"),
    (331, "Mark all"),
    (72, "1"),
    (74, "1"),
    (69, "Zeros"),
];
/// WM_SYSTIMER, which Windows uses to blink the caret.
const BLINK: u32 = 0x118;
/// The timer that stops the caret from blinking.
const REST: usize = 3;
/// The timer that gives memory back when nothing happens.
const LEND: usize = 4;
thread_local! {
    /// The editor whose caret has stopped blinking, and its usual speed.
    static STILL: std::cell::Cell<(HWND, isize)> = const { std::cell::Cell::new((null_mut(), 0)) };
}
/// The window updates every 65 ms while something is happening and for half a
/// second afterwards. Then it does nothing until something happens again.
unsafe fn stir(h: HWND) {
    if PACE.replace(8) == 0 {
        SetTimer(h, 1, 65, None);
    }
    session::arm(h);
}
/// `watch` keeps a slow update going, for example to follow a log.
unsafe fn settle(h: HWND, watch: bool) {
    let pace = PACE.get();
    PACE.set(pace.saturating_sub(1));
    if pace > 1 {
        return;
    }
    if pace == 1 {
        tidy();
        session::come_back();
    }
    if !watch {
        KillTimer(h, 1);
        lend_soon(h);
    } else if pace == 1 {
        SetTimer(h, 1, 500, None);
    }
}
/// Give memory that was freed back to Windows. Loading a file, for example, needs
/// some that is of no use afterwards.
unsafe fn tidy() {
    use windows_sys::Win32::System::Memory::HeapSetInformation;
    // HeapOptimizeResources for every pool, version 1, no flags.
    let what = [1u32, 0];
    HeapSetInformation(null_mut(), 3, what.as_ptr().cast(), size_of_val(&what));
}
fn small() -> bool {
    use windows_sys::Win32::System::ProcessStatus::*;
    unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS = zeroed();
        let n = size_of_val(&m) as u32;
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, n) != 0
            && m.PagefileUsage < 32 * 1024 * 1024
    }
}
unsafe fn lend_soon(h: HWND) {
    SetTimer(h, LEND, if small() { 5000 } else { 60_000 }, None);
}
/// Nothing has happened for a while, so let Windows have the memory. The next key
/// or click brings back the little it needs within a few milliseconds. With a very
/// large file that takes longer, so then only while another window is in use.
unsafe fn lend(h: HWND) {
    KillTimer(h, LEND);
    if PACE.get() == 0 && (small() || GetForegroundWindow() != h) {
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
/// The caret blinks for a while after a key, a click or a change of focus, and
/// then stays still, like in other Windows text boxes.
unsafe fn blink(h: HWND) {
    let (editor, speed) = STILL.replace((null_mut(), 0));
    if !editor.is_null() && IsWindow(editor) != 0 {
        send(editor, 2076, speed as usize, 0);
        ShowCaret(editor);
    }
    let mut time = 5000u32;
    SystemParametersInfoW(SPI_GETCARETTIMEOUT, 0, &mut time as *mut _ as _, 0);
    if time != u32::MAX {
        SetTimer(h, REST, time.max(1000), None);
    }
}
unsafe fn rest(h: HWND) {
    KillTimer(h, REST);
    let editor = GetFocus();
    if GetDlgCtrlID(editor) == 99 {
        STILL.set((editor, send(editor, 2075, 0, 0)));
        send(editor, 2076, 0, 0);
        // The editor also has an invisible caret, which tells screen readers and
        // the magnifier where the text cursor is. It blinks as well.
        HideCaret(editor);
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, a: usize, b: isize) -> isize {
    // A blinking caret only causes timers and painting.
    let quiet = m == WM_NOTIFY && InSendMessageEx(null()) == ISMEX_NOSEND && features::painted(b);
    if !quiet && !matches!(m, WM_TIMER | WM_PAINT | WM_ERASEBKGND) {
        stir(h)
    }
    match m {
        WM_NCCALCSIZE if a != 0 => {
            if IsZoomed(h) != 0 {
                let r = &mut *(b as *mut RECT);
                let edge = |i| GetSystemMetricsForDpi(i, GetDpiForWindow(h));
                let pad = edge(SM_CXSIZEFRAME) + edge(SM_CXPADDEDBORDER);
                InflateRect(r, -pad, -pad);
            }
            return 0;
        }
        WM_NCHITTEST => return chrome::test(h, b),
        WM_GETMINMAXINFO => {
            let mm = &mut *(b as *mut MINMAXINFO);
            mm.ptMinTrackSize = POINT {
                x: px(515),
                y: px(368),
            };
            return 0;
        }
        WM_PAINT => chrome::paint(h),
        WM_TIMER if a == 6 => chrome::tip(h),
        // Only a dialog's own message loop brings this one here.
        WM_TIMER if a == 1 => {
            KillTimer(h, 1);
            PACE.set(0);
        }
        WM_TIMER if a == session::TIMER => session::soon(),
        WM_MENUSELECT => chrome::menu_select(a, b),
        WM_ACTIVATEAPP if a != 0 => {
            PostMessageW(h, CMD, 107, 0);
        }
        WM_CONTEXTMENU => {
            if GetDlgCtrlID(a as HWND) == 99 {
                PostMessageW(h, CMD, 106, b);
            }
        }
        WM_ERASEBKGND => return 1,
        WM_CTLCOLORLISTBOX | WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let c = UI.with(|u| chrome::colors(u.borrow().dark));
            let bg = if m == WM_CTLCOLORLISTBOX {
                c.pane
            } else {
                c.rail
            };
            SetTextColor(a as _, rgb(c.ink));
            SetBkColor(a as _, rgb(bg));
            SetDCBrushColor(a as _, rgb(bg));
            return GetStockObject(DC_BRUSH) as _;
        }
        WM_DRAWITEM => {
            let item = &*(b as *const DRAWITEMSTRUCT);
            if item.CtlType == 1 {
                menus::draw(item)
            } else if item.CtlID == 50 {
                chrome::row(item)
            } else if item.CtlID == 73 {
                chrome::symbol(item)
            } else {
                chrome::button(item)
            }
            return 1;
        }
        WM_MEASUREITEM => {
            let item = &mut *(b as *mut MEASUREITEMSTRUCT);
            if item.CtlType != 1 {
                return DefWindowProcW(h, m, a, b);
            }
            menus::measure(item);
            return 1;
        }
        WM_MENUCHAR => return menus::letter((a & 65535) as _, b as _),
        WM_NCRBUTTONUP if a == HTCAPTION as usize => {
            menus::window(h, Some((b as i16 as i32, (b >> 16) as i16 as i32)))
        }
        WM_SYSCOMMAND if a & 0xfff0 == SC_KEYMENU as usize && b == 32 => menus::window(h, None),
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP
        | WM_LBUTTONDBLCLK => chrome::pointer(h, m, b),
        0x02a3 => chrome::move_to(h, 0),
        WM_CAPTURECHANGED => chrome::cancel_press(),
        WM_NOTIFY => {
            if a == 99 && InSendMessageEx(null()) == ISMEX_NOSEND {
                if features::focused(b) {
                    blink(h)
                }
                features::notify(h, b);
            } else if a == 99 {
                // Another program is talking to the editor. What `b` points to can't
                // be trusted then.
                session::unsure();
            }
        }
        2028 if b != 0 && InSendMessageEx(null()) == ISMEX_NOSEND => {
            *(b as *mut i32) = 0;
            return 1;
        }
        WM_COMMAND => {
            let id = a & 65535;
            if matches!(id, 65 | 66 | 68 | 69) && a >> 16 == 0 {
                let check = b as HWND;
                SetWindowLongPtrW(check, GWLP_USERDATA, (!chrome::checked(check)) as _);
                InvalidateRect(check, null(), 0);
                return 0;
            }
            if matches!(id, 70..=72 | 74) && matches!(a >> 16, 0x100 | 0x200) {
                InvalidateRect(h, null(), 0);
            }
            if id == 70 && a >> 16 == 0x300 {
                PostMessageW(h, CMD, 44, 0);
            }
            if id == 73 && a >> 16 == 1 {
                PostMessageW(h, CMD, 501, 0);
            }
            if id == 50 && a >> 16 == 2 || id != 50 && id != 73 && a >> 16 == 0 {
                PostMessageW(h, CMD, id, 0);
            }
        }
        WM_CLOSE => {
            PostMessageW(h, CMD, 8, 0);
        }
        WM_COPYDATA => return session::receive(h, b),
        WM_QUERYENDSESSION => {
            let safe = session::ending();
            if !safe {
                ShutdownBlockReasonCreate(h, w("You have unsaved text.").as_ptr());
            }
            return safe as isize;
        }
        WM_ENDSESSION => {
            if a != 0 {
                session::ending();
            } else {
                ShutdownBlockReasonDestroy(h);
            }
        }
        WM_SIZE => {
            PostMessageW(h, CMD, 101, 0);
        }
        // The window is on a monitor with another scale now.
        WM_DPICHANGED => {
            let dpi = a & 0xffff;
            chrome::rescale(dpi as i32);
            if let Some(r) = (b as *const RECT).as_ref() {
                let (width, height) = (r.right - r.left, r.bottom - r.top);
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                SetWindowPos(h, null_mut(), r.left, r.top, width, height, flags);
            }
            PostMessageW(h, CMD, 110, dpi as _);
        }
        // The main loop handles commands itself, so this is another one.
        CMD if matches!(a, 101 | 110) => session::resized(if a == 110 { b } else { 0 }),
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, a, b),
    }
    0
}

struct Doc {
    h: HWND,
    path: Option<PathBuf>,
    stamp: Option<SystemTime>,
    /// Newest disk version that the user already declined to load.
    seen: Option<SystemTime>,
    enc: Encoding,
    changed: bool,
    page: Option<u64>,
    range: std::ops::Range<u64>,
    len: u64,
    lang: &'static lang::Lang,
    /// The language was picked from the menu, so keep it.
    picked: bool,
    tail: bool,
    /// Whether the loaded text is indented with spaces, when that is clear.
    spaced: Option<bool>,
    /// What to call a tab without a file.
    title: Option<String>,
}
impl Doc {
    fn view(h: HWND, lang: &'static lang::Lang) -> Self {
        Self {
            h,
            path: None,
            stamp: None,
            seen: None,
            enc: Encoding::Utf8,
            changed: false,
            page: None,
            range: 0..0,
            len: 0,
            lang,
            picked: false,
            tail: false,
            spaced: None,
            title: None,
        }
    }
    unsafe fn s(&self, m: u32, a: usize, b: isize) -> isize {
        send(self.h, m, a, b)
    }
    unsafe fn get(&self, m: u32) -> usize {
        self.s(m, 0, 0) as usize
    }
    unsafe fn dirty(&self) -> bool {
        self.changed || self.get(2159) != 0
    }
    unsafe fn name(&self) -> String {
        format!(
            "{}{}",
            if self.dirty() { "● " } else { "" },
            self.path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy())
                .or(self.title.as_deref().map(Into::into))
                .unwrap_or("Untitled".into())
        )
    }
    /// Apply display and typing preferences.
    unsafe fn setup(&self) {
        let p = prefs::get();
        for (m, a) in [
            (2268, p.wrap as usize),
            (2021, p.blanks as _),
            (2356, p.ends as _),
            (2132, if p.guides { 3 } else { 0 }),
            (2036, p.tab as _),
            (2124, !self.spaced.unwrap_or(p.spaces) as _),
        ] {
            self.s(m, a, 0);
        }
        self.margin(&p);
        compare::dress(self);
    }
    /// Fit the margins to the scale of the display.
    unsafe fn rescaled(&self) {
        let dpi = chrome::DPI.get() as usize;
        send(self.h, WM_DPICHANGED, dpi | dpi << 16, 0);
        for (i, n) in [(1, 14), (2, 13), (3, 3)] {
            if self.s(2243, i, 0) > 0 {
                self.s(2242, i, px(n) as _);
            }
        }
        self.theme();
    }
    unsafe fn margin(&self, p: &prefs::Prefs) {
        let n = if p.numbers {
            let digits = (self.get(2154).max(1).ilog10() as usize + 1).max(3);
            let label = CString::new("9".repeat(digits)).unwrap();
            self.s(2276, 33, label.as_ptr() as _) + px(16) as isize
        } else {
            0
        };
        if self.s(2243, 0, 0) != n {
            self.s(2242, 0, n);
        }
    }
    unsafe fn theme(&self) {
        let (dark, p) = UI.with(|u| {
            let u = u.borrow();
            (u.dark, u.prefs.clone())
        });
        let color = |light, d| rgb(if dark { d } else { light }) as isize;
        chrome::theme(self.h, dark);
        let c = chrome::colors(dark);
        let font = CString::new(p.font.as_str()).unwrap_or_default();
        self.s(2056, 32, font.as_ptr() as _);
        self.s(2055, 32, p.size as _);
        self.s(2051, 32, color(0x2b3147, 0xd6daea));
        self.s(2052, 32, rgb(c.sheet) as _);
        self.get(2050);
        self.s(2055, 33, (p.size - 1) as _);
        self.s(2051, 33, color(0x9aa1b3, 0x5f6780));
        self.s(2052, 33, rgb(c.sheet) as _);
        self.s(2051, 34, rgb(c.accent) as _);
        self.s(2052, 34, rgb(c.active) as _);
        self.s(2051, 35, color(0xc02a45, 0xff7d8f));
        self.s(2051, 37, rgb(c.line) as _);
        self.s(2051, tidy::WARN, color(0xc02a45, 0xff7d8f));
        self.s(2052, tidy::WARN, color(0xfdeef0, 0x33232c));
        self.s(2290, 1, rgb(c.sheet) as _);
        self.s(2291, 1, rgb(c.sheet) as _);
        self.s(2069, rgb(c.accent) as _, 0);
        self.s(2188, px(1).max(1) as _, 0);
        self.s(2068, 1, color(0xd9d3ff, 0x443f68));
        self.s(2096, 1, 0);
        self.s(2098, color(0xf5f6fb, 0x242733) as _, 0);
        self.s(2525, px(1) as _, 0);
        self.s(2527, px(1) as _, 0);
        self.s(2611, 3, 0);
        self.s(2155, 0, px(6) as _);
        self.s(2084, 1, color(0xb4bacb, 0x4a5068));
        // Suggestion list: text, background, selected text, selected background.
        for (i, v) in [(0, c.ink), (1, c.rail), (2, c.ink), (3, c.active)] {
            self.s(2753, i, (rgb(v) | 0xff000000) as _);
        }
        // Boxes joined by lines, as in Notepad++.
        for (i, symbol) in [
            (25, 13),
            (26, 15),
            (27, 11),
            (28, 10),
            (29, 9),
            (30, 12),
            (31, 14),
        ] {
            self.s(2040, i, symbol);
            self.s(2041, i, rgb(c.sheet) as _);
            self.s(2042, i, color(0xa3aabc, 0x5c647c));
        }
        self.s(2040, 0, 31);
        self.s(2041, 0, rgb(c.accent) as _);
        self.s(2042, 0, rgb(c.accent) as _);
        // Change history: restored, saved, edited, and restored to an edit.
        for (i, v) in [
            (21, 0x4a90c2),
            (22, 0x4fa56b),
            (23, 0xdc9a3c),
            (24, 0x8fa84a),
        ] {
            self.s(2040, i, 26);
            self.s(2041, i, rgb(v) as _);
            self.s(2042, i, rgb(v) as _);
        }
        for &(role, ids) in self.lang.styles {
            for &i in ids {
                self.s(2051, i, rgb(role.color(dark)) as _);
            }
        }
        if self.lang.lexer == "markdown" {
            for i in [2, 3, 6, 7, 8, 9, 10, 11] {
                self.s(2053, i, 1);
            }
        }
        edit::indicators(self, dark);
        self.setup();
    }
    unsafe fn syntax(&mut self) {
        let plain = self.page.is_some() || self.get(2006) > 8 * 1024 * 1024;
        let want = if plain {
            lang::plain()
        } else if self.picked {
            self.lang
        } else {
            lang::detect(self.path.as_deref())
        };
        if !eq(self.lang, want) {
            self.set_lang(want)
        }
    }
    unsafe fn set_lang(&mut self, lang: &'static lang::Lang) {
        self.lang = lang;
        let mut ptr = 0;
        if !lang.lexer.is_empty() {
            let dll = LoadLibraryW(
                wide(
                    &std::env::current_exe()
                        .unwrap()
                        .with_file_name("Lexilla.dll"),
                )
                .as_ptr(),
            );
            if let Some(f) = GetProcAddress(dll, c"CreateLexer".as_ptr().cast()) {
                let create: unsafe extern "system" fn(*const i8) -> isize = transmute(f);
                ptr = create(CString::new(lang.lexer).unwrap().as_ptr());
            }
        }
        self.s(4033, 0, ptr);
        self.get(2005);
        self.s(2242, 2, if ptr != 0 { px(13) as _ } else { 0 });
        if ptr == 0 {
            return;
        }
        for (k, v) in [
            (c"fold", c"1"),
            (c"fold.compact", c"0"),
            (c"fold.html", c"1"),
            (c"lexer.cpp.track.preprocessor", c"0"),
        ] {
            self.s(4004, k.as_ptr() as _, v.as_ptr() as _);
        }
        self.s(2240, 2, 0);
        self.s(2244, 2, 0xfe000000u32 as _);
        self.s(2246, 2, 1);
        self.s(2663, 7, 0);
        for &(set, words) in lang.words {
            let words = CString::new(words).unwrap();
            self.s(4005, set, words.as_ptr() as _);
        }
    }
    /// Mark edited lines beside the text, from the version on disk onwards.
    unsafe fn history(&self, on: bool) {
        let on = on && self.page.is_none() && self.get(2006) < 8 * 1024 * 1024;
        self.s(2780, if on { 3 } else { 0 }, 0);
        self.s(2242, 3, if on { px(3) as _ } else { 0 });
    }
    unsafe fn set_data(&mut self, d: Data) {
        session::replaced(self.h);
        self.page = d.page;
        self.range = d.range;
        self.enc = d.enc;
        self.len = d.len;
        self.stamp = Some(d.stamp);

        self.history(false);
        // Plain large documents need no per-byte syntax styling buffer.
        if d.bytes.len() > 8 * 1024 * 1024 && self.get(2379) & 1 == 0 {
            let doc = self.s(2375, d.bytes.len() + 1, 1);
            if doc != 0 {
                self.s(2358, 0, doc);
                self.s(2377, 0, doc);
                self.s(2037, 65001, 0);
                self.s(2036, 4, 0);
            }
        }
        self.s(2171, 0, 0);
        self.s(2012, 0, 0);
        self.get(2004);
        let b = d.bytes;
        let eol = match b.iter().position(|&x| x == 10 || x == 13) {
            Some(i) if b[i] == 10 => 2,
            Some(i) if b.get(i + 1) != Some(&10) => 1,
            _ => 0,
        };
        self.s(2031, eol, 0);
        self.s(2446, b.len() + 1, 0);
        self.s(2001, b.len(), b.as_ptr() as _);
        if self.get(2006) != b.len() {
            self.s(2171, 1, 0);
            self.page = Some(0);
            sheet::tell(
                self.h,
                Tone::Fail,
                "Part of the file didn't load",
                "Saving is turned off so the original stays intact.",
            );
            return;
        }
        self.s(2025, 0, 0);
        self.s(2012, 1, 0);
        self.get(2175);
        self.get(2014);
        self.history(true);
        self.spaced = edit::indent_style(&self.slice(0, self.get(2006).min(65536)));
        self.s(2171, self.page.is_some() as _, 0);
        self.syntax();
        self.theme();
    }
}
struct App {
    h: HWND,
    docs: Vec<Doc>,
    i: usize,
    // Controls that not every window needs are made when they first show up.
    list: std::cell::OnceCell<HWND>,
    landing: std::cell::OnceCell<HWND>,
    bar: Vec<HWND>,
    mode: usize,
    root: Option<PathBuf>,
    rx: Option<mpsc::Receiver<std::io::Result<Vec<Entry>>>>,
    panes: Option<(HWND, HWND)>,
    scanning: Option<find::Stop>,
    /// What the latest search in files couldn't read.
    missed: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    plugins: plugin::Plugins,
    closed: Vec<(PathBuf, usize)>,
    map: HWND,
    map_look: (isize, &'static str, bool, i32),
    full: Option<(isize, RECT, bool)>,
    /// Two files being compared, and the overview beside them.
    compare: Option<compare::Pair>,
    strip: std::cell::OnceCell<HWND>,
    top: bool,
    looked: std::time::Instant,
    outline: outline::Outline,
    plan: Option<replace::Plan>,
    work: Option<mpsc::Receiver<replace::Report>>,
    /// Files that the last replace in files can put back.
    undo: Vec<replace::Change>,
}
impl App {
    fn d(&self) -> &Doc {
        &self.docs[self.i]
    }
    unsafe fn layout(&self) {
        let (w, h) = size(self.h);
        let map = self.map_shown();
        let wanted = prefs::get().outline;
        let (side, map, right) = UI.with(|u| {
            let mut u = u.borrow_mut();
            let side = chrome::visible_side(&u, w);
            // The function list only takes space that the editor can spare.
            let room = wanted && w - side > px(chrome::OUTLINE + 380);
            u.skin.outline = if room { px(chrome::OUTLINE) } else { 0 };
            let w = w - u.skin.outline;
            u.skin.mode = self.mode;
            u.skin.inputs = Default::default();
            u.skin.split = self.panes.is_some();
            u.skin.map = if map && w - side > px(420) {
                px(104)
            } else {
                0
            };
            (side, u.skin.map, w)
        });
        let pair = self.comparing();
        let strip = if pair { px(compare::STRIP) } else { 0 };
        UI.with(|u| u.borrow_mut().skin.strip = strip);
        let top = px(chrome::TOP);
        let bottom = h - px(chrome::FOOT);
        if side > 0 {
            self.make_file_list();
        }
        let list = self.file_list();
        MoveWindow(
            list,
            px(6),
            top + px(2),
            (side - px(12)).max(1),
            (bottom - top - px(4)).max(1),
            1,
        );
        ShowWindow(list, if side > 0 { SW_SHOW } else { SW_HIDE });
        if right < w {
            self.make_symbol_list();
        }
        let list = self.symbol_list();
        MoveWindow(
            list,
            right + px(5),
            top + px(28),
            (w - right - px(9)).max(1),
            (bottom - top - px(32)).max(1),
            1,
        );
        let listed = right < w && UI.with(|u| u.borrow().skin.about.is_empty());
        ShowWindow(list, if listed { SW_SHOWNA } else { SW_HIDE });
        let w = right;
        self.layout_bar(side, w, top);
        let y = top + px(chrome::bar_height(self.mode) + if pair { compare::HEAD } else { 4 });
        let high = (bottom - y).max(1);
        let half = ((w - strip - side) / 2).max(1);
        let rest = (w - strip - side - half - 1).max(1);
        let places = [(side, y, half - 1, high), (side + half + 1, y, rest, high)];
        self.place_pair(pair.then_some(places), (w - strip, y, strip, high));
        if let Some((l, r)) = self.panes {
            if !pair {
                for (h, (x, y, n, high)) in [l, r].into_iter().zip(places) {
                    MoveWindow(h, x, y, n, high, 1);
                }
            }
            for h in [l, r] {
                ShowWindow(h, SW_SHOW);
                compare::shown(h);
            }
        } else {
            let gap = if map > 0 { map + px(1) } else { 0 };
            MoveWindow(self.d().h, side, y, (w - side - gap).max(1), high, 1);
            ShowWindow(self.d().h, SW_SHOW);
            compare::shown(self.d().h);
        }
        if !self.map.is_null() {
            MoveWindow(self.map, w - map, y, map.max(1), high, 1);
            ShowWindow(self.map, if map > 0 { SW_SHOW } else { SW_HIDE });
        }
        self.landing(true);
        InvalidateRect(self.h, null(), 0);
    }
    /// The display scale changed, so make everything the right size again.
    unsafe fn rescaled(&mut self, dpi: i32) {
        chrome::rescale(dpi);
        let font = UI.with(|u| u.borrow().font) as usize;
        for (list, row) in [(self.file_list(), FILE_ROW), (self.symbol_list(), 20)] {
            if !list.is_null() {
                send(list, WM_SETFONT, font, 0);
                send(list, LB_SETITEMHEIGHT, 0, px(row) as _);
            }
        }
        for (i, &c) in self.bar.iter().enumerate().filter(|c| !c.1.is_null()) {
            send(c, WM_SETFONT, font, 0);
            if matches!(i, 0 | 1 | 12 | 13) {
                field_margins(c);
            }
        }
        for d in &self.docs {
            d.rescaled()
        }
        if !self.map.is_null() {
            Doc::view(self.map, self.d().lang).rescaled();
            self.map_look = (0, "", false, 0);
        }
        self.layout();
        self.refresh();
    }
    /// Place the find bar: a search row, and a second row when replacing.
    unsafe fn layout_bar(&self, side: i32, w: i32, top: i32) {
        const WIDTHS: [i32; 15] = [0, 0, 54, 64, 82, 26, 26, 24, 26, 26, 50, 66, 70, 70, 48];
        let start = side + px(82);
        let room = w - start - px(8);
        let row: &[usize] = match self.mode {
            10 | 11 if room > px(480) => &[0, 5, 8, 6, 9, 2, 10, 11, 7],
            10 | 11 if room > px(300) => &[0, 5, 8, 6, 9, 2, 7],
            10 | 11 => &[0, 5, 8, 6, 2, 7],
            48 => &[0, 5, 8, 6, 2, 7],
            12 | 42 | 46 | 502 => &[0, 2, 7],
            505 => &[0, 5, 8, 2, 7],
            _ => &[],
        };
        let second: &[usize] = match self.mode {
            11 => &[1, 3, 4],
            505 => &[1, 4],
            502 => &[12, 13, 14, 4],
            _ => &[],
        };
        let fixed: i32 = row.iter().map(|&i| px(WIDTHS[i] + 4)).sum();
        let field = (room - fixed).clamp(px(70), px(340));
        for (y, row) in [(top + px(5), row), (top + px(33), second)] {
            let mut x = start;
            for &i in row {
                let n = match i {
                    0 | 1 => field,
                    // This button only says "Insert" in the column editor.
                    4 if self.mode == 502 => px(WIDTHS[2]),
                    _ => px(WIDTHS[i]),
                };
                let input = match i {
                    0 | 1 => Some(i),
                    12 | 13 => Some(i - 10),
                    _ => None,
                };
                if i == 13 {
                    // Room for the "step" label.
                    x += px(32);
                }
                if let Some(slot) = input {
                    UI.with(|v| v.borrow_mut().skin.inputs[slot] = (x, y, n, self.bar[i]));
                    MoveWindow(
                        self.bar[i],
                        x + px(6),
                        y + px(4),
                        (n - px(12)).max(1),
                        px(17),
                        1,
                    );
                } else {
                    let x = if i == 7 { w - n - px(8) } else { x };
                    MoveWindow(self.bar[i], x, y, n, px(24), 1);
                }
                x += n + px(4);
            }
        }
        for (i, &h) in self.bar.iter().enumerate() {
            let show = row.contains(&i) || second.contains(&i);
            ShowWindow(h, if show { SW_SHOW } else { SW_HIDE });
        }
    }
    unsafe fn landing(&self, resize: bool) {
        let (width, height) = size(self.h);
        let side = UI.with(|v| chrome::visible_side(&v.borrow(), width));
        let (n, high) = chrome::intro_size();
        let room = height - px(chrome::TOP + chrome::FOOT);
        let map = UI.with(|u| u.borrow().skin.map);
        let visible = self.docs.len() == 1
            && self.d().path.is_none()
            && self.d().get(2006) == 0
            && self.mode == 0
            && room > high + px(40)
            && width - side - map > n + px(120);
        if visible {
            let landing = *self.landing.get_or_init(|| chrome::intro(self.h));
            if resize || IsWindowVisible(landing) == 0 {
                self.d().s(2130, 0, 0);
                self.d().s(2280, 0, 0);
                SetWindowPos(
                    landing,
                    HWND_TOP,
                    side + (width - side - map - n) / 2,
                    px(chrome::TOP) + (room - high) * 2 / 5,
                    n,
                    high,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                InvalidateRect(landing, null(), 0);
            }
        } else if let Some(&landing) = self.landing.get() {
            if IsWindowVisible(landing) != 0 {
                ShowWindow(landing, SW_HIDE);
                self.d().s(2130, 1, 0);
                self.d().s(2280, 1, 0);
            }
        }
    }
    /// The list of files in the folder, or null when no folder was open yet.
    fn file_list(&self) -> HWND {
        self.list.get().copied().unwrap_or(null_mut())
    }
    fn symbol_list(&self) -> HWND {
        self.outline.list.get().copied().unwrap_or(null_mut())
    }
    unsafe fn make_file_list(&self) {
        self.list.get_or_init(|| {
            let count = UI.with(|u| u.borrow().rows.len());
            side_list(self.h, 50, FILE_ROW, count)
        });
    }
    unsafe fn make_symbol_list(&self) {
        self.outline.list.get_or_init(|| {
            let count = UI.with(|u| u.borrow().skin.symbols.len());
            side_list(self.h, 73, 20, count)
        });
    }
    /// The fields and buttons of the find bar.
    unsafe fn make_bar(&mut self) {
        if !self.bar[0].is_null() {
            return;
        }
        for (i, (id, label)) in BAR.iter().enumerate() {
            self.bar[i] = if matches!(i, 0 | 1 | 12 | 13) {
                let c = child(self.h, "EDIT", label, ES_AUTOHSCROLL as u32, *id);
                field_margins(c);
                menus::field(c);
                c
            } else {
                child(self.h, "BUTTON", label, BS_OWNERDRAW as u32, *id)
            };
        }
    }
    /// Commands shown as switched on, and commands that cannot run right now.
    unsafe fn states(&self) -> (Vec<usize>, Vec<usize>) {
        let d = self.d();
        let p = prefs::get();
        let side = UI.with(|u| u.borrow().side);
        let index = lang::LANGS.iter().position(|l| eq(l, d.lang)).unwrap_or(0);
        let on = [
            (13, p.wrap),
            (14, side > 0),
            (24, p.blanks),
            (25, p.ends),
            (49, self.panes.is_some()),
            (51, features::recording()),
            (344, d.page.is_none() && d.get(2140) != 0),
            (370, self.top),
            (371, self.full.is_some()),
            (372, p.guides),
            (373, p.numbers),
            (374, p.map),
            (500, p.outline),
            (514, self.comparing()),
            (518, compare::spaces()),
            (375, d.tail),
            (381, p.tab == 2),
            (382, p.tab == 4),
            (383, p.tab == 8),
            (384, d.get(2125) == 0),
            (385, p.indent),
            (386, p.complete),
            (387, p.close),
            (388, session::enabled()),
            ([31, 33, 32][d.get(2030).min(2)], true),
            (
                match d.enc {
                    Encoding::Utf8 => 34,
                    Encoding::Bom => 35,
                    Encoding::Le => 36,
                    Encoding::Be => 37,
                    Encoding::Ansi | Encoding::Raw => 394,
                },
                d.enc != Encoding::Raw,
            ),
            (400 + index, true),
        ];
        let mut off = vec![];
        let mut unless = |ok: bool, ids: &[usize]| {
            if !ok {
                off.extend_from_slice(ids)
            }
        };
        unless(d.dirty(), &[4]);
        unless(self.docs.iter().any(|d| d.dirty()), &[6]);
        unless(d.get(2174) != 0, &[2176]);
        unless(d.get(2016) != 0, &[2011]);
        unless(d.get(2143) != d.get(2145), &[2177, 2178]);
        unless(d.path.is_some(), &[301, 308, 328, 329, 330, 349, 375]);
        unless(d.path.is_some() || self.root.is_some(), &[348]);
        unless(!self.closed.is_empty(), &[307]);
        unless(self.docs.len() > 1, &[304]);
        unless(!self.undo.is_empty(), &[508]);
        unless(d.page.is_some(), &[16, 17, 18, 39, 40, 45, 46]);
        unless(d.page.is_none(), &[344]);
        unless(features::recorded(), &[52, 53]);
        unless(self.comparing(), &[516, 517]);
        unless(d.path.is_some() && d.page.is_none() && d.dirty(), &[515]);
        let on = on.into_iter().filter(|v| v.1).map(|v| v.0).collect();
        (on, off)
    }
    unsafe fn refresh(&mut self) {
        let d = self.d();
        let pos = d.get(2008);
        let line = d.s(2166, pos, 0) + 1;
        let col = d.s(2129, pos, 0) + 1;
        self.landing(false);
        let bytes = d.get(2006);
        let lines = d.get(2154);
        let selected = d.get(2145).abs_diff(d.get(2143));
        let (on, off) = self.states();
        let status = format!(
            "{pos} {col} {bytes} {lines} {selected} {:?} {} {:?} {:?} {} {} {} {} {} {}",
            d.page,
            d.get(2140),
            on,
            off,
            d.enc.label(),
            d.get(2374),
            d.get(2187),
            self.i,
            d.len,
            d.get(2152),
        );
        let tabs: Vec<_> = self.docs.iter().map(|d| d.name()).collect();
        let (width, height) = size(self.h);
        let mut fresh = false;
        let changed = UI.with(|u| {
            let mut u = u.borrow_mut();
            if u.noted.is_some_and(|t| t.elapsed().as_secs() >= 6) {
                u.noted = None;
                u.skin.note.clear();
                u.status.clear();
            }
            let resized = u.tabs != tabs || u.skin.widths.len() != tabs.len();
            if resized {
                u.skin.widths = chrome::tab_widths(u.font, &tabs);
            }
            let first = chrome::first_tab(&u, &u.skin.widths, self.i, width);
            let changed = resized || u.active != self.i || first != u.first;
            if changed || u.status != status {
                fresh = true;
                let zoom = d.get(2374) as i32;
                let base = u.prefs.size;
                let page = d
                    .page
                    .map(|n| {
                        format!(
                            "{} {} / {}",
                            if d.get(2140) == 0 { "Editing" } else { "Page" },
                            1 + n / PAGE,
                            d.len.div_ceil(PAGE)
                        )
                    })
                    .unwrap_or_default();
                let mut caret = format!("Ln {}   Col {}", group(line as _), group(col as _));
                if selected > 0 {
                    let rows = d.s(2166, d.get(2145), 0) - d.s(2166, d.get(2143), 0) + 1;
                    caret += &format!("   Sel {} | {}", group(selected), group(rows as _));
                }
                u.skin.stats = vec![
                    d.lang.name.into(),
                    d.enc.label().into(),
                    ["CRLF", "CR", "LF"][d.get(2030).min(2)].into(),
                    format!(
                        "{} bytes   {} line{}",
                        group(bytes),
                        group(lines),
                        if lines == 1 { "" } else { "s" }
                    ),
                    caret,
                    format!("{}%", ((base + zoom).max(2) * 100 + base / 2) / base),
                    page,
                    if d.get(2187) != 0 { "OVR" } else { "INS" }.into(),
                ];
                u.skin.current = tabs[self.i].trim_start_matches("● ").to_owned();
                u.skin.paths = self
                    .docs
                    .iter()
                    .map(|d| {
                        d.path
                            .as_ref()
                            .map_or("Not saved yet".into(), |p| p.display().to_string())
                    })
                    .collect();
                let dir = self
                    .root
                    .as_deref()
                    .or_else(|| d.path.as_ref().and_then(|p| p.parent()));
                u.skin.path = dir
                    .map(|p| {
                        let mut v: Vec<_> = p
                            .components()
                            .rev()
                            .filter(|c| !matches!(c, std::path::Component::RootDir))
                            .take(3)
                            .map(|p| p.as_os_str().to_string_lossy().into_owned())
                            .collect();
                        v.reverse();
                        v.join("\n")
                    })
                    .unwrap_or_default();
                u.active = self.i;
                u.tabs = tabs;
                u.first = first;
                u.lang = d.lang;
                let tools = u.skin.on != on || u.skin.off != off;
                u.skin.on = on;
                u.skin.off = off;
                u.status = status;
                let all = changed || u.paged || d.page.is_some() || u.skin.redraw;
                u.skin.redraw = false;
                u.paged = d.page.is_some();
                for (top, bottom, needed) in [
                    (0, height, all),
                    (0, px(chrome::STRIP), tools && !all),
                    (height - px(chrome::FOOT), height, !all),
                ] {
                    if needed {
                        let r = RECT {
                            left: 0,
                            top,
                            right: width,
                            bottom,
                        };
                        InvalidateRect(self.h, &r, 0);
                    }
                }
            }
            changed
        });
        if fresh {
            d.margin(&prefs::get());
            d.highlight();
            self.sync_map();
        }
        self.sync_outline();
        self.sync_compare();
        let d = self.d();
        if changed {
            redraw(self.file_list());
            title(
                self.h,
                &format!(
                    "{}{} — SwiftPad",
                    if d.dirty() { "*" } else { "" },
                    d.path
                        .as_ref()
                        .map(|p| p.to_string_lossy())
                        .or(d.title.as_deref().map(Into::into))
                        .unwrap_or("Untitled".into())
                ),
            );
        }
    }
    /// Close one tab, asking about unsaved text. False means cancelled.
    unsafe fn close(&mut self, i: usize) -> bool {
        self.select(i);
        self.refresh();
        if !self.confirm() {
            return false;
        }
        self.stop_recording();
        let h = self.d().h;
        let mut next = None;
        if let Some((l, r)) = self.compares(h) {
            // The other file of a comparison stays.
            next = Some(if l == h { r } else { l });
            if self.partner(next.unwrap()).is_some() {
                next = None;
            }
            self.end_compare(Some(h));
        }
        let i = self.docs.iter().position(|d| d.h == h).unwrap_or(i);
        session::forget(h);
        self.panes = None;
        let d = self.docs.remove(i);
        if let Some(p) = &d.path {
            self.closed.push((p.clone(), d.get(2008)));
        }
        DestroyWindow(d.h);
        if self.docs.is_empty() {
            self.i = 0;
            self.open(None, false)
        } else {
            let next = self.docs.iter().position(|d| Some(d.h) == next);
            self.i = next.unwrap_or(i.min(self.docs.len() - 1));
            self.select(self.i)
        }
        true
    }
    unsafe fn close_many(&mut self, keep: Option<HWND>) {
        for h in self.docs.iter().map(|d| d.h).collect::<Vec<_>>() {
            if Some(h) == keep {
                continue;
            }
            let Some(i) = self.docs.iter().position(|d| d.h == h) else {
                continue;
            };
            if !self.close(i) {
                return;
            }
        }
        if let Some(i) = self.docs.iter().position(|d| Some(d.h) == keep) {
            self.select(i)
        }
    }
    /// Reload a tab in place, keeping the caret and scroll position.
    unsafe fn reload(&mut self, i: usize) {
        let d = &mut self.docs[i];
        let Some(path) = d.path.clone() else { return };
        let (caret, top) = (d.get(2008), d.get(2152));
        let end = d.tail;
        match d.read(&path, d.page.unwrap_or(0), d.page.is_none()) {
            Ok(()) => {
                d.changed = false;
                d.seen = None;
                if end {
                    d.s(2025, d.get(2006), 0);
                } else {
                    d.s(2025, caret.min(d.get(2006)), 0);
                    d.s(2613, top, 0);
                }
            }
            Err(e) => prefs::note(e.to_string()),
        }
    }
    /// Look for files changed by other programs.
    unsafe fn check_disk(&mut self, tails: bool) {
        for i in 0..self.docs.len() {
            let d = &self.docs[i];
            if tails && !d.tail {
                continue;
            }
            let (Some(path), Some(stamp)) = (d.path.clone(), d.stamp) else {
                continue;
            };
            let Ok(now) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
                continue;
            };
            if now == stamp || d.seen == Some(now) {
                continue;
            }
            if d.tail && !d.dirty() {
                self.reload(i);
                continue;
            }
            self.docs[i].seen = Some(now);
            self.select(i);
            self.refresh();
            let dirty = self.docs[i].dirty();
            let mut body = format!("{}\n\nReload it to see the new version.", path.display());
            if dirty {
                body += " You'll lose your unsaved changes."
            }
            if sheet::confirm(
                self.h,
                if dirty { Tone::Warn } else { Tone::Ask },
                "Another program changed this file",
                &body,
                "Reload",
                "Keep mine",
            ) {
                self.reload(i)
            }
        }
    }
    unsafe fn save_copy(&self) {
        let d = self.d();
        if d.page.is_some() {
            return prefs::note("Load the whole file first");
        }
        let name = d.name().trim_start_matches("● ").to_owned();
        let Some(p) = dialog(self.h, true, &name).into_iter().next() else {
            return;
        };
        if self.docs.iter().any(|d| d.path.as_ref() == Some(&p)) {
            self.taken(&p);
            return;
        }
        match d.text().and_then(|b| save(&p, b, d.enc)) {
            Ok(()) => prefs::note(format!("Saved a copy to {}", p.display())),
            Err(e) => sheet::tell(
                self.h,
                Tone::Fail,
                "Couldn't save the copy",
                &format!("{}\n\n{e}", p.display()),
            ),
        }
    }
    unsafe fn taken(&self, p: &Path) {
        sheet::tell(
            self.h,
            Tone::Warn,
            "That file is open in another tab",
            &format!(
                "{}\n\nClose its tab first, or pick another name.",
                p.display()
            ),
        );
    }
    /// Commands added around the original editor core.
    unsafe fn extra(&mut self, id: usize, arg: isize) {
        let flip = |f: fn(&mut prefs::Prefs) -> &mut bool| {
            prefs::change(|p| {
                let v = f(p);
                *v = !*v
            })
        };
        match id {
            301 => {
                if self.d().path.is_some()
                    && (!self.d().dirty()
                        || sheet::confirm(
                            self.h,
                            Tone::Warn,
                            "Reload from disk?",
                            "You'll lose your unsaved changes.",
                            "Reload",
                            "Cancel",
                        ))
                {
                    self.reload(self.i)
                }
            }
            302 => self.save_copy(),
            303 => self.close_many(None),
            304 => self.close_many(Some(self.d().h)),
            307 => {
                if let Some((p, caret)) = self.closed.pop() {
                    self.open(Some(p.clone()), false);
                    if self.d().path.as_ref() == Some(&p) {
                        self.d().s(2025, caret, 0);
                    }
                }
            }
            308 | 348 | 349 => self.shell(id),
            346 => self.print(),
            350..=359 => {
                let p = UI.with(|u| u.borrow().skin.recents.get(id - 350).cloned());
                if let Some(p) = p {
                    if p.exists() {
                        self.open(Some(p), false)
                    } else {
                        prefs::note(format!("{} no longer exists", p.display()));
                        let mut v = UI.with(|u| u.borrow().skin.recents.clone());
                        v.remove(id - 350);
                        prefs::set_recent(v);
                    }
                }
            }
            360 => prefs::set_recent(vec![]),
            370 => self.on_top(),
            371 => self.full_screen(),
            372 => flip(|p| &mut p.guides),
            373 => flip(|p| &mut p.numbers),
            374 => {
                flip(|p| &mut p.map);
                self.sync_map();
            }
            375 => {
                let d = &mut self.docs[self.i];
                d.tail = d.path.is_some() && !d.tail;
                if d.tail {
                    prefs::note("Following changes to this file");
                    self.reload(self.i)
                }
            }
            377 => self.select((self.i + self.docs.len() - 1) % self.docs.len()),
            380 => self.choose_font(),
            381..=383 => prefs::change(|p| p.tab = [2, 4, 8][id - 381]),
            384 | 38 => {
                let spaces = self.d().get(2125) != 0;
                prefs::change(|p| p.spaces = spaces);
                for d in &mut self.docs {
                    d.spaced = None
                }
            }
            385 => flip(|p| &mut p.indent),
            386 => flip(|p| &mut p.complete),
            387 => flip(|p| &mut p.close),
            388 => {
                let on = !session::enabled();
                session::toggle(on);
                prefs::change(|p| p.remember = on);
                if on {
                    session::announce(self.h);
                    session::arm(self.h)
                }
                prefs::note(if on {
                    "Tabs and unsaved text are stored on this PC, without encryption"
                } else {
                    "Nothing is kept when you close SwiftPad"
                })
            }
            510 => {
                if let Err(e) = std::env::current_exe()
                    .and_then(|exe| std::process::Command::new(exe).arg("--new").spawn())
                {
                    prefs::note(format!("Couldn't open a new window: {e}"))
                }
            }
            390 | 391 => prefs::change(|p| {
                p.size = (p.size + if id == 390 { 1 } else { -1 }).clamp(6, 40);
            }),
            393 => {
                let d = self.d();
                d.s(2186, 1 - d.get(2187).min(1), 0);
            }
            400..=499 if id - 400 < lang::LANGS.len() => {
                let d = &mut self.docs[self.i];
                if d.page.is_some() || d.get(2006) > 8 * 1024 * 1024 {
                    prefs::note("Files over 8 MiB are shown without syntax colours");
                } else {
                    d.picked = true;
                    d.set_lang(&lang::LANGS[id - 400]);
                    d.theme();
                }
            }
            102 => {
                let (from, to) = (arg as usize & 0xffff, arg as usize >> 16);
                if from < self.docs.len() && to < self.docs.len() {
                    self.docs.swap(from, to);
                    if self.i == from {
                        self.i = to
                    } else if self.i == to {
                        self.i = from
                    }
                }
            }
            105 => {
                self.select(arg as usize);
                self.refresh();
                chrome::context(
                    self.h,
                    &[
                        (7, "Close"),
                        (304, "Close all but this"),
                        (303, "Close all"),
                        (0, ""),
                        (4, "Save"),
                        (5, "Save as…"),
                        (301, "Reload from disk"),
                        (0, ""),
                        (328, "Copy full path"),
                        (329, "Copy file name"),
                        (308, "Show in File Explorer"),
                        (0, ""),
                        (514, "Compare with…"),
                        (344, "Read-only"),
                    ],
                    None,
                );
            }
            106 => {
                let at = POINT {
                    x: arg as i16 as i32,
                    y: (arg >> 16) as i16 as i32,
                };
                // The keyboard menu key reports -1, so open beside the caret.
                let at = if arg as i32 == -1 {
                    let d = self.d();
                    let pos = d.get(2008) as isize;
                    let mut p = POINT {
                        x: d.s(2164, 0, pos) as i32,
                        y: d.s(2165, 0, pos) as i32 + px(18),
                    };
                    ClientToScreen(d.h, &mut p);
                    p
                } else {
                    at
                };
                chrome::context(
                    self.h,
                    &[
                        (2176, "Undo"),
                        (2011, "Redo"),
                        (0, ""),
                        (2177, "Cut"),
                        (2178, "Copy"),
                        (2179, "Paste"),
                        (2013, "Select all"),
                        (0, ""),
                        (336, "Find selected word"),
                        (331, "Mark all matches"),
                        (325, "Toggle comment"),
                        (2341, "UPPERCASE"),
                        (2340, "lowercase"),
                        (0, ""),
                        (22, "Toggle bookmark"),
                    ],
                    Some(at),
                );
            }
            107 => self.check_disk(false),
            108 => {
                let i = arg as usize;
                if i < self.docs.len() {
                    let current = self.d().h;
                    if self.close(i) {
                        if let Some(i) = self.docs.iter().position(|d| d.h == current) {
                            self.select(i)
                        }
                    }
                }
            }
            109 => {
                let d = self.d();
                let middle = d.s(2220, arg.max(0) as _, 0) - d.s(2370, 0, 0) / 2;
                d.s(2613, middle.max(0) as _, 0);
            }
            _ => {}
        }
        if matches!(id, 38 | 372..=374 | 381..=391) {
            self.apply()
        }
    }
    unsafe fn select(&mut self, i: usize) {
        if i >= self.docs.len() {
            return;
        }
        if i != self.i {
            self.stop_recording()
        }
        if self.compare.is_some() {
            // Other tabs show up alone, and the pair is back with either of its own.
            self.panes = self.compares(self.docs[i].h);
        } else if let Some((l, r)) = self.panes {
            let next = self.docs[i].h;
            if next != l && next != r {
                self.panes = Some(if self.d().h == l {
                    (next, r)
                } else {
                    (l, next)
                })
            }
        }
        for d in &self.docs {
            ShowWindow(d.h, SW_HIDE);
        }
        self.i = i;
        self.layout();
        SetFocus(self.d().h);
        self.refresh();
    }
    /// An empty editor that isn't a tab yet.
    unsafe fn blank(&self) -> Option<Doc> {
        let h = child(
            self.h,
            "Scintilla",
            "",
            WS_VSCROLL | WS_HSCROLL | WS_TABSTOP | WS_CLIPSIBLINGS,
            99,
        );
        if h.is_null() {
            return None;
        }
        chrome::see_through(h, self.h);
        let doc = Doc::view(h, lang::plain());
        for (m, a, b) in [
            (2037, 65001, 0),
            (2240, 0, 1),
            (2242, 1, px(14) as isize),
            (2246, 1, 1),
            (2244, 1, 1),
            (2242, 2, 0),
            (2244, 3, 0x01e00000),
            (2563, 1, 0),
            (2565, 1, 0),
            (2274, 1, 0),
            (2516, 1, 0),
            (2371, 0, 0),
            (2210, 8, 0),
        ] {
            doc.s(m, a, b);
        }
        Some(doc)
    }
    unsafe fn open(&mut self, p: Option<PathBuf>, full: bool) {
        if let Some(path) = &p {
            if path.is_dir() {
                self.folder(path.clone());
                return;
            }
            if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(path)) {
                self.select(i);
                return;
            }
        }
        let Some(mut doc) = self.blank() else {
            sheet::tell(
                self.h,
                Tone::Fail,
                "Couldn't open a new tab",
                "Close some tabs or restart SwiftPad, then try again.",
            );
            if self.docs.is_empty() {
                std::process::exit(1)
            }
            return;
        };
        let h = doc.h;
        doc.path = p;
        if let Some(path) = doc.path.clone() {
            match doc.read(&path, 0, full) {
                Ok(()) => prefs::add_recent(&path),
                Err(e) => {
                    DestroyWindow(h);
                    sheet::tell(
                        self.h,
                        Tone::Fail,
                        "Couldn't open the file",
                        &format!("{}\n\n{e}", path.display()),
                    );
                    return;
                }
            }
        } else {
            doc.theme()
        }
        if self.docs.len() == 1
            && self.d().path.is_none()
            && !self.d().dirty()
            && doc.path.is_some()
        {
            DestroyWindow(self.docs.pop().unwrap().h);
        }
        self.docs.push(doc);
        self.select(self.docs.len() - 1)
    }
    unsafe fn folder(&mut self, p: PathBuf) {
        self.folder_worker(p, None)
    }
    unsafe fn folder_worker(
        &mut self,
        p: PathBuf,
        early: Option<mpsc::Receiver<std::io::Result<Vec<Entry>>>>,
    ) {
        self.make_file_list();
        self.cancel_scan();
        self.rx = if early.is_some() {
            early
        } else {
            let (tx, rx) = mpsc::channel();
            let dir = p.clone();
            let hwnd = self.h as usize;
            std::thread::spawn(move || {
                if tx.send(folder(&dir)).is_ok() {
                    PostMessageW(hwnd as HWND, WM_APP + 2, 0, 0);
                }
            });
            Some(rx)
        };
        self.root = Some(p);
        UI.with(|u| {
            let mut u = u.borrow_mut();
            u.status.clear();
            u.skin.redraw = true
        });
        send(self.file_list(), LB_SETCOUNT, 0, 0);
        let side = chrome::panel_width();
        UI.with(|u| {
            let mut u = u.borrow_mut();
            u.entries.clear();
            u.rows.clear();
            u.side = side;
            u.folder = "Loading…".into()
        });
        self.layout();
    }
    unsafe fn filter(&self) {
        let q = value(self.bar[0]).to_lowercase();
        let count = UI.with(|u| {
            let mut u = u.borrow_mut();
            u.rows = u
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    q.is_empty()
                        || if q.is_ascii() && e.name.is_ascii() {
                            e.name
                                .as_bytes()
                                .windows(q.len())
                                .any(|s| s.eq_ignore_ascii_case(q.as_bytes()))
                        } else {
                            e.name.to_lowercase().contains(&q)
                        }
                })
                .map(|(i, _)| i)
                .collect();
            u.rows.len()
        });
        send(self.file_list(), LB_SETCOUNT, count, 0);
        if !q.is_empty() {
            send(self.file_list(), LB_SETCURSEL, 0, 0);
        }
        redraw(self.file_list());
    }
    /// Whether something needs regular updates without any input.
    fn watching(&self) -> bool {
        self.docs.iter().any(|d| d.tail) || UI.with(|u| u.borrow().noted.is_some())
    }
    unsafe fn tick(&mut self) {
        if self.looked.elapsed().as_millis() >= 450 {
            self.looked = std::time::Instant::now();
            self.check_disk(true);
        }
        self.arrivals();
        if let Some(Ok(res)) = self.rx.as_ref().map(|r| r.try_recv()) {
            self.rx = None;
            match res {
                Ok(v) => {
                    let n = v.len();
                    let name = self
                        .root
                        .as_ref()
                        .unwrap()
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    let mut found = None;
                    UI.with(|u| {
                        let mut u = u.borrow_mut();
                        u.folder = format!(
                            "{}   ·   {}",
                            name,
                            n - v.first().is_some_and(|e| e.name == "..   Parent folder") as usize
                        );
                        if self.scanning.is_some() {
                            let files = v.iter().filter(|e| !e.line).count();
                            let s = if files == 1 { "" } else { "s" };
                            u.folder = format!("{} file{s}   ·   F5 returns", group(files));
                            found = Some((files, v.iter().map(|e| e.count).sum()));
                        }
                        u.entries = v;
                        u.rows = (0..n).collect();
                    });
                    send(self.file_list(), LB_SETCOUNT, n, 0);
                    if self.mode == 42 {
                        self.filter()
                    }
                    if let Some((files, matches)) = found {
                        self.found(files, matches)
                    }
                    redraw(self.file_list());
                    InvalidateRect(self.h, null(), 0);
                    if self.plan.is_some() {
                        UpdateWindow(self.h);
                        self.confirm_replace();
                    }
                }
                Err(e) => {
                    self.plan = None;
                    UI.with(|u| u.borrow_mut().folder = "Unavailable".into());
                    sheet::tell(
                        self.h,
                        Tone::Fail,
                        "Couldn't read the folder",
                        &e.to_string(),
                    );
                }
            }
        }
        self.finish_replace();
        self.refresh()
    }
    unsafe fn save(&mut self, as_new: bool) -> bool {
        if self.d().page.is_some() && (as_new || self.d().get(2140) != 0) {
            sheet::tell(
                self.h,
                Tone::Info,
                "This page is read-only",
                "Use File > Large file to edit this page or load the whole file. Save As needs the whole file.",
            );
            return false;
        }
        let Some(p) = self.d().path.clone().filter(|_| !as_new).or_else(|| {
            let name = self.d().name();
            let name = name.trim_start_matches("● ");
            let name = if self.d().path.is_none() { "" } else { name };
            dialog(self.h, true, name).into_iter().next()
        }) else {
            return false;
        };
        if self
            .docs
            .iter()
            .enumerate()
            .any(|(i, d)| i != self.i && d.path.as_ref() == Some(&p))
        {
            self.taken(&p);
            return false;
        }
        let d = &mut self.docs[self.i];
        if d.path.as_ref() == Some(&p)
            && std::fs::metadata(&p).and_then(|m| m.modified()).ok() != d.stamp
            && !sheet::confirm(
                self.h,
                Tone::Warn,
                "Replace the newer version?",
                &format!(
                    "{}\n\nAnother program changed this file after you opened it. Saving replaces those changes.",
                    p.display()
                ),
                "Replace",
                "Cancel",
            )
        {
            return false;
        }
        let there = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
        if d.path.as_ref() == Some(&p) && !d.dirty() && there.is_some() && there == d.stamp {
            // The file already has this text.
            return true;
        }
        if let Err(e) = d.write_file(&p) {
            sheet::tell(
                self.h,
                Tone::Fail,
                "Couldn't save the file",
                &format!("{}\n\n{e}", p.display()),
            );
            return false;
        }
        if let Some(off) = d.page {
            match load(&p, off, false) {
                Ok(data) => {
                    d.set_data(data);
                    return true;
                }
                Err(e) => {
                    sheet::tell(
                        self.h,
                        Tone::Fail,
                        "Saved, but couldn't show the page again",
                        &e.to_string(),
                    );
                    return false;
                }
            }
        }
        d.stamp = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
        prefs::add_recent(&p);
        d.path = Some(p);
        d.changed = false;
        d.seen = None;
        d.get(2014);
        d.syntax();
        d.theme();
        true
    }
    unsafe fn confirm(&mut self) -> bool {
        if !self.d().dirty() {
            return true;
        }
        let name = self.d().name();
        match sheet::choose(
            self.h,
            Tone::Ask,
            &format!("Save changes to {}?", name.trim_start_matches("● ")),
            "If you don't save, your changes will be lost.",
            &[(IDYES, "Save"), (IDNO, "Don't save"), (IDCANCEL, "Cancel")],
            IDYES,
        ) {
            IDYES => self.save(false),
            IDNO => true,
            _ => false,
        }
    }

    unsafe fn flags(&self) -> usize {
        [(6, 0xa00000), (5, 4), (8, 2)]
            .iter()
            .filter(|v| chrome::checked(self.bar[v.0]))
            .map(|v| v.1)
            .sum()
    }
    unsafe fn search(&self, id: usize) {
        let d = self.d();
        let q = value(self.bar[0]);
        if q.is_empty() {
            return;
        }
        if self.mode == 12 {
            if let Ok(n) = q.parse::<usize>() {
                d.s(2024, n.saturating_sub(1), 0);
            }
            return;
        }
        let r = value(self.bar[1]);
        let regex = chrome::checked(self.bar[6]);
        let flags = self.flags();
        d.s(2198, flags, 0);
        let mut end = d.get(2006);
        let mut pos = match id {
            21 | 62 => d.get(2143),
            63 => 0,
            _ => d.get(2145),
        };
        let mut count = 0;
        if id == 63 {
            if !regex && d.page.is_none() && d.get(2140) == 0 {
                let n = d.replace_all(q.as_bytes(), flags, r.as_bytes());
                return replaced(n);
            }
            d.get(2078);
        }
        loop {
            let mut hit = d.look(q.as_bytes(), flags, pos, if id == 21 { 0 } else { end });
            if hit.is_none() && id != 63 {
                // Go on from the other end of the file.
                let (from, to) = if id == 21 { (end, 0) } else { (0, end) };
                hit = d.look(q.as_bytes(), flags, from, to);
            }
            let Some((start, finish)) = hit else {
                break;
            };
            if id != 63 && (id != 62 || start != d.get(2143) || finish != d.get(2145)) {
                d.s(2160, start, finish as _);
                d.get(2169);
                self.tally(&q, flags, start);
                return;
            }
            if d.page.is_some() || start == finish {
                break;
            }
            let n = d.s(if regex { 2195 } else { 2194 }, r.len(), r.as_ptr() as _);
            if n < 0 {
                break;
            }
            count += 1;
            pos = start + n as usize;
            end = d.get(2006);
            if id != 63 {
                d.s(2556, pos, 0);
                self.search(60);
                return;
            }
        }
        if id == 63 {
            d.get(2079);
            replaced(count);
        } else {
            if id != 60 {
                prefs::note(format!("No match for \u{201c}{q}\u{201d}"));
            }
        }
    }
    /// Report which match was reached, for documents small enough to count.
    unsafe fn tally(&self, q: &str, flags: usize, at: usize) {
        let d = self.d();
        let len = d.get(2006);
        if len > 4 * 1024 * 1024 {
            return;
        }
        let (mut n, mut total) = (0, 0);
        d.matches(q.as_bytes(), flags, 0, len, |a, _| {
            total += 1;
            if a <= at {
                n = total
            }
            total < 100_000
        });
        prefs::note(format!("Match {} of {}", group(n), group(total)));
    }
    unsafe fn command(&mut self, id: usize, arg: isize) {
        // Files are being rewritten, so stay open until that is done.
        if id == 8 && self.work.is_some() {
            prefs::note("Still replacing text in files. Try again in a moment.");
            return;
        }
        let d = self.d();
        match id {
            120..=122 => {
                let dir = self
                    .root
                    .as_deref()
                    .or_else(|| self.d().path.as_ref().and_then(|p| p.parent()));
                if let Some(path) = dir.and_then(|p| p.ancestors().nth(id - 120)) {
                    self.folder(path.to_owned());
                }
            }
            1 => self.open(None, false),
            2 => {
                for p in dialog(self.h, false, "") {
                    self.open(Some(p), false)
                }
            }
            3 => {
                if let Some(p) = sheet::folder(self.h) {
                    self.folder(p)
                }
            }
            4 | 5 => {
                self.save(id == 5);
            }
            6 | 8 => {
                if id == 8 && session::keeps() {
                    match self.remember(true) {
                        Ok(()) => {
                            DestroyWindow(self.h);
                            return;
                        }
                        Err(e) => sheet::tell(
                            self.h,
                            Tone::Warn,
                            "Couldn't store your unsaved text",
                            &format!("Save it before you close SwiftPad.\n\n{e}"),
                        ),
                    }
                }
                let prev = self.i;
                for i in 0..self.docs.len() {
                    if self.docs[i].dirty() {
                        self.select(i);
                        if !(if id == 6 {
                            self.save(false)
                        } else {
                            self.confirm()
                        }) {
                            return;
                        }
                    }
                }
                if id == 8 {
                    self.discard();
                    DestroyWindow(self.h);
                    return;
                }
                self.select(prev)
            }
            7 => {
                self.close(self.i);
            }
            9 => self.select((self.i + 1) % self.docs.len()),
            43 => {
                if let Some(p) = self.root.clone() {
                    self.folder(p)
                }
            }
            44 => {
                if self.mode == 42 {
                    self.filter()
                }
            }
            49 => self.split(),
            51..=53 => self.macro_action(id),
            54 | 55 => self.session(id == 55),
            // Folded lines would push the two sides apart.
            58 | 59 if self.comparing() => {}
            58 | 59 => {
                d.s(2662, (id == 59) as _, 0);
            }
            64 => {
                let editor = d.h;
                if let Some(p) = dialog(self.h, false, "").into_iter().next() {
                    if let Err(e) = self.plugins.load(self.h, editor, p) {
                        sheet::tell(self.h, Tone::Fail, "Couldn't load the plugin", &e);
                    }
                }
            }
            5000..=65535 => self.plugins.invoke(self.h, d.h, id),
            103 => {
                if let Some((l, r)) = self.panes {
                    let h = arg as HWND;
                    if (h == l || h == r) && GetFocus() == h && h != d.h {
                        self.stop_recording();
                        if let Some(i) = self.docs.iter().position(|d| d.h == h) {
                            self.i = i;
                        }
                    }
                }
            }
            10..=12 | 42 | 46 | 48 | 502 | 505 => {
                if id == 46 && d.page.is_none() {
                    return;
                }
                if self.mode == 42 {
                    self.command(67, 0);
                }
                if matches!(id, 42 | 48 | 505) {
                    if self.root.is_none() {
                        self.command(14, 0);
                        if self.root.is_none() {
                            return;
                        }
                    }
                    let side = chrome::panel_width();
                    UI.with(|u| u.borrow_mut().side = side);
                }
                self.make_bar();
                let d = self.d();
                title(
                    self.bar[2],
                    if matches!(id, 48 | 505) {
                        "Find all"
                    } else if id == 502 {
                        "Insert"
                    } else if id == 42 {
                        "Open"
                    } else if id == 46 {
                        "Page"
                    } else if id == 12 {
                        "Go"
                    } else {
                        "Next"
                    },
                );
                title(
                    self.bar[4],
                    if id == 502 { "Insert" } else { "Replace all" },
                );
                if id == 502 {
                    prefs::note("Select lines first, or fill from the caret down to the last line");
                } else {
                    prefs::note("");
                }
                if matches!(id, 12 | 42 | 46 | 502) {
                    title(self.bar[0], "")
                } else {
                    let n = d.get(2161);
                    if n > 1 && n < 4096 {
                        let mut b = vec![0u8; n];
                        d.s(2161, 0, b.as_mut_ptr() as _);
                        title(self.bar[0], &String::from_utf8_lossy(&b[..n - 1]));
                    }
                }
                self.mode = id;
                self.layout();
                SetFocus(self.bar[0]);
                send(self.bar[0], 0xb1, 0, -1);
            }
            13 | 24 | 25 => {
                prefs::change(|p| {
                    let v = match id {
                        13 => &mut p.wrap,
                        24 => &mut p.blanks,
                        _ => &mut p.ends,
                    };
                    *v = !*v
                });
                self.apply();
            }
            14 => {
                if self.root.is_none() {
                    if let Some(p) = d.path.as_ref().and_then(|p| p.parent()) {
                        self.folder(p.into())
                    } else {
                        self.command(3, 0)
                    }
                } else {
                    let side = chrome::panel_width();
                    UI.with(|u| {
                        let mut u = u.borrow_mut();
                        u.side = if u.side == 0 { side } else { 0 }
                    });
                    self.layout()
                }
            }
            15 => {
                UI.with(|u| {
                    let mut u = u.borrow_mut();
                    u.dark = !u.dark;
                });
                let dark = UI.with(|u| u.borrow().dark);
                chrome::remember(dark);
                chrome::menu_theme(dark);
                for list in [self.file_list(), self.symbol_list()] {
                    if !list.is_null() {
                        chrome::theme(list, dark);
                    }
                }
                redraw(self.symbol_list());
                redraw(self.landing.get().copied().unwrap_or(null_mut()));
                for c in &self.bar {
                    redraw(*c);
                }
                for d in &self.docs {
                    d.theme()
                }
                InvalidateRect(self.h, null(), 1);
                redraw(self.file_list());
            }
            45 => {
                if d.page.is_some() {
                    if matches!(d.enc, Encoding::Utf8 | Encoding::Bom) && d.range.end > 0 {
                        d.s(2171, 0, 0);
                        SetFocus(d.h);
                    } else {
                        sheet::tell(
                            self.h,
                            Tone::Info,
                            "This page can't be edited",
                            "Editing one page at a time only works with UTF-8 text.",
                        );
                    }
                }
            }
            16..=18 | 39 | 40 | 47 => {
                if let Some(off) = d.page {
                    if d.dirty() {
                        sheet::tell(
                            self.h,
                            Tone::Info,
                            "This page has unsaved edits",
                            "Save or undo them before you go to another page.",
                        );
                        return;
                    }
                    let offset = match id {
                        47 => (arg.max(1) as u64 - 1).min((d.len - 1) / PAGE) * PAGE,
                        16 => off.saturating_sub(PAGE),
                        17 => off + PAGE,
                        40 => d.len - 1,
                        _ => 0,
                    };
                    if id == 18
                        && !sheet::confirm(
                            self.h,
                            Tone::Ask,
                            &format!("Load all {} MiB?", group((d.len / PAGE) as usize)),
                            "You can then edit the whole file. It can use several times the file's size in memory.",
                            "Load file",
                            "Cancel",
                        )
                    {
                        return;
                    }
                    let path = d.path.clone().unwrap();
                    match self.docs[self.i].read(&path, offset, id == 18) {
                        Ok(()) => {}
                        Err(e) => sheet::tell(
                            self.h,
                            Tone::Fail,
                            "Couldn't read the file",
                            &e.to_string(),
                        ),
                    }
                }
            }
            20 | 21 | 61..=63 => {
                if self.mode == 505 && id > 60 {
                    self.survey(id == 63);
                    return;
                }
                if self.mode == 502 {
                    if id > 60 {
                        self.column(id == 63)
                    }
                    return;
                }
                if self.mode == 48 && id > 60 {
                    self.scan();
                    return;
                }
                if self.mode == 46 {
                    if let Ok(n) = value(self.bar[0]).parse::<isize>() {
                        self.command(47, n);
                        self.command(67, 0)
                    }
                    return;
                }
                if self.mode == 42 {
                    self.command(50, 0);
                    return;
                }
                if value(self.bar[0]).is_empty() {
                    self.command(10, 0)
                } else {
                    self.search(id);
                    if self.mode == 12 {
                        self.command(67, 0)
                    }
                }
            }
            22 | 23 => {
                let line = d.s(2166, d.get(2008), 0) as usize;
                if id == 22 {
                    d.s(
                        if d.s(2046, line, 0) & 1 == 0 {
                            2043
                        } else {
                            2044
                        },
                        line,
                        0,
                    );
                } else {
                    let mut l = d.s(2047, line + 1, 1);
                    if l < 0 {
                        l = d.s(2047, 0, 1)
                    }
                    if l >= 0 {
                        d.s(2024, l as _, 0);
                    }
                }
            }
            26 | 27 | 310..=344 | 347 => self.edit_command(id),
            2340 | 2341 if d.change_case(id == 2341) => {}
            28 => {
                d.get(2373);
            }
            31..=33 => {
                let v = [0, 2, 1][id - 31];
                d.line_ends(v);
                d.s(2031, v, 0);
            }
            34..=37 => {
                if d.page.is_none() {
                    let doc = &mut self.docs[self.i];
                    doc.enc = [Encoding::Utf8, Encoding::Bom, Encoding::Le, Encoding::Be][id - 34];
                    doc.changed = true;
                }
            }
            394 => {
                if d.page.is_none() {
                    let doc = &mut self.docs[self.i];
                    doc.enc = Encoding::Ansi;
                    doc.changed = true;
                }
            }
            500 => {
                prefs::change(|p| p.outline = !p.outline);
                self.layout()
            }
            501 => self.jump_symbol(),
            508 => self.undo_replace(),
            509 => shell::ask(self.h),
            514..=539 => self.compare_command(id),
            511 => self.tidy(tidy::Job::Tidy),
            512 => self.tidy(tidy::Job::Shrink),
            513 => self.tidy(tidy::Job::Check),
            110 => self.rescaled((arg as i32).clamp(96, 960)),
            38 | 102 | 105..=109 | 301..=308 | 346..=393 | 400..=499 => self.extra(id, arg),
            41 => {
                sheet::about(self.h);
            }
            50 => {
                let i = send(self.file_list(), LB_GETCURSEL, 0, 0) as usize;
                let p = UI.with(|u| {
                    let u = u.borrow();
                    let &j = u.rows.get(i)?;
                    let hit = u.entries.get(j)?.hit();
                    // A line belongs to the last file above it.
                    let e = u.entries[..=j].iter().rfind(|e| !e.line)?;
                    let p = if e.path.as_os_str().is_empty() {
                        self.root.as_ref()?.join(&e.name)
                    } else {
                        e.path.clone()
                    };
                    Some((p, hit))
                });
                if let Some((p, hit)) = p {
                    if self.mode == 42 {
                        self.command(67, 0);
                    }
                    self.open(Some(p.clone()), false);
                    if let Some(hit) = hit {
                        self.reveal(&p, hit)
                    }
                }
            }
            67 => {
                if self.mode == 42 {
                    title(self.bar[0], "");
                    self.filter();
                }
                self.mode = 0;
                self.layout();
                SetFocus(self.d().h);
            }
            100 => self.select(arg as usize - 1),
            101 => self.layout(),
            2000..=3000 => {
                d.get(id as _);
            }
            _ => {}
        }
        self.refresh();
    }
    unsafe fn key(&mut self, k: usize) -> bool {
        let ctrl = GetKeyState(17) < 0;
        let shift = GetKeyState(16) < 0;
        let alt = GetKeyState(18) < 0;
        // AltGr reports as Ctrl+Alt and types characters on many layouts.
        if ctrl && alt {
            return false;
        }
        let focus = GetFocus();
        let editing = focus == self.d().h;
        if ctrl && k == 65 && self.bar.contains(&focus) {
            send(focus, 0xb1, 0, -1);
            return true;
        }
        let cmd = if ctrl {
            match k {
                84 if shift => 307,
                87 if shift => 303,
                9 if shift => 377,
                114 => 336 + shift as usize,
                187 | 107 => 2333,
                189 | 109 => 2334,
                48 | 96 => 28,
                66 if editing => 334,
                32 if editing => 347,
                68 if editing && shift => 338,
                74 if editing && shift => 511,
                74 if editing && self.d().page.is_none() => 318,
                76 if editing && shift => 2338,
                81 if editing => 325 + shift as usize,
                85 if editing => 2340 + shift as usize,
                38 if editing && shift => 2620,
                40 if editing && shift => 2621,
                78 if shift => 510,
                78 => 1,
                79 => {
                    if shift {
                        3
                    } else {
                        2
                    }
                }
                83 => {
                    if shift {
                        5
                    } else {
                        4
                    }
                }
                87 => 7,
                9 => 9,
                74 => 46,
                70 if shift => 48,
                72 if shift => 505,
                82 if shift => 51,
                80 if shift => 52,
                70 => 10,
                80 => 42,
                72 => 11,
                71 => 12,
                113 => 22,
                68 => 2469,
                _ => 0,
            }
        } else if alt {
            match k {
                70 | 69 | 83 | 86 | 78 | 76 | 84 | 79 | 77 | 80 | 72 => {
                    // File, Edit, Search, View, eNcoding, Language, seTtings,
                    // tOols, Macro, Plugins, Help.
                    let keys = [70, 69, 83, 86, 78, 76, 84, 79, 77, 80, 72];
                    let i = keys.iter().position(|&v| v == k).unwrap();
                    chrome::popup(self.h, 800 + i);
                    return true;
                }
                67 => 502,
                37 if self.d().page.is_some() => 16,
                39 if self.d().page.is_some() => 17,
                _ => 0,
            }
        } else {
            match k {
                113 if shift => 324,
                113 => 23,
                122 => 371,
                121 => {
                    chrome::popup(self.h, 800);
                    return true;
                }
                116 => 43,
                118 => 516 + shift as usize,
                119 => 514,
                117 => 49,
                114 => {
                    if shift {
                        21
                    } else {
                        20
                    }
                }
                27 if editing && self.d().excuse() != (0, 0) => return true,
                27 if self.mode != 0 => 67,
                13 if !focus.is_null() && focus == self.file_list() => 50,
                13 if self.mode != 0 && self.bar.contains(&focus) => {
                    if shift && matches!(self.mode, 10 | 11) {
                        21
                    } else if self.mode == 502 && focus != self.bar[0] {
                        63
                    } else {
                        61
                    }
                }
                9 if matches!(self.mode, 11 | 502 | 505) && self.bar.contains(&focus) => {
                    let order: &[usize] = if self.mode == 502 {
                        &[0, 12, 13]
                    } else {
                        &[0, 1]
                    };
                    let n = order.len();
                    let at = order.iter().position(|&i| self.bar[i] == focus);
                    let next = at.map_or(0, |i| (i + if shift { n - 1 } else { 1 }) % n);
                    SetFocus(self.bar[order[next]]);
                    send(self.bar[order[next]], 0xb1, 0, -1);
                    return true;
                }
                _ => 0,
            }
        };
        if cmd != 0 {
            self.command(cmd, 0);
            true
        } else {
            false
        }
    }
}
#[cfg(feature = "setup")]
fn main() {
    std::process::exit(unsafe { install::setup() })
}
#[cfg(not(feature = "setup"))]
fn main() {
    unsafe {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let mut paths = args.into_iter().peekable();
        if let Some(on) = paths.peek().and_then(|p| match p.to_str() {
            Some("--register") => Some(true),
            Some("--unregister") => Some(false),
            _ => None,
        }) {
            std::process::exit(shell::register(on).is_err() as i32)
        }
        if paths.peek().is_some_and(|p| p == "--uninstall") {
            std::process::exit(install::uninstall(paths.any(|p| p == "--quiet")))
        }
        let prefs = prefs::Prefs::load();
        let separate = paths.peek().is_some_and(|p| p == "--new");
        if separate {
            paths.next();
        }
        let files: Vec<String> = paths
            .clone()
            .map(|p| {
                if p == "--full" {
                    return "--full".into();
                }
                let path = std::path::absolute(&p).unwrap_or_else(|_| p.into());
                path.to_string_lossy().into_owned()
            })
            .collect();
        if prefs.remember && session::start(&files, separate) {
            return;
        }
        let early = paths
            .peek()
            .and_then(|p| std::path::absolute(p).ok())
            .filter(|p| p.is_dir())
            .map(|dir| {
                paths.next();
                let (tx, rx) = mpsc::channel();
                let p = dir.clone();
                let hwnd = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
                let notify = hwnd.clone();
                std::thread::spawn(move || {
                    if tx.send(folder(&p)).is_ok() {
                        let h = notify.load(std::sync::atomic::Ordering::SeqCst);
                        if h != 0 {
                            PostMessageW(h as _, WM_APP + 2, 0, 0);
                        }
                    }
                });
                (dir, rx, hwnd)
            });
        // Sharp on every monitor. Windows before 2017 only knows one scale for all.
        if late::SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
            SetProcessDPIAware();
        }
        chrome::init(GetDpiForSystem() as i32);

        if LoadLibraryW(
            wide(
                &std::env::current_exe()
                    .unwrap()
                    .with_file_name("Scintilla.dll"),
            )
            .as_ptr(),
        )
        .is_null()
        {
            sheet::tell(
                null_mut(),
                Tone::Fail,
                "SwiftPad can't start",
                "Scintilla.dll is missing. Extract the whole ZIP file and keep its files together.",
            );
            return;
        }
        let class = w("SwiftPadWindow");
        let mut wc: WNDCLASSW = zeroed();
        wc.style = CS_DBLCLKS;
        wc.lpszClassName = class.as_ptr();
        wc.hInstance = GetModuleHandleW(null());
        wc.lpfnWndProc = Some(proc);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hIcon = chrome::icon(32);
        UI.with(|u| u.borrow_mut().prefs = prefs);
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            w("SwiftPad").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            px(1150).min(GetSystemMetrics(SM_CXSCREEN)),
            px(760).min(GetSystemMetrics(SM_CYSCREEN) - 60),
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        let dpi = GetDpiForWindow(h) as i32;
        if dpi != 0 && dpi != chrome::DPI.get() {
            // It opened on a monitor with another scale than the main one.
            chrome::rescale(dpi);
            let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(h, null_mut(), 0, 0, px(1150), px(760), flags);
        }
        prefs::show_recent(prefs::load_recent());
        SetWindowPos(
            h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        // The same as DragAcceptFiles, without loading the Windows shell for it.
        SetWindowLongPtrW(
            h,
            GWL_EXSTYLE,
            GetWindowLongPtrW(h, GWL_EXSTYLE) | WS_EX_ACCEPTFILES as isize,
        );
        let app = Box::into_raw(Box::new(App {
            h,
            docs: vec![],
            i: 0,
            list: Default::default(),
            landing: Default::default(),
            bar: vec![null_mut(); BAR.len()],
            mode: 0,
            root: None,
            rx: None,
            panes: None,
            scanning: None,
            missed: Default::default(),
            plugins: Default::default(),
            closed: vec![],
            map: null_mut(),
            map_look: (0, "", false, 0),
            full: None,
            compare: None,
            strip: Default::default(),
            top: false,
            looked: std::time::Instant::now(),
            outline: Default::default(),
            plan: None,
            work: None,
            undo: vec![],
        }));
        let a = &mut *app;
        session::attach(app);

        replace::tidy();
        session::announce(h);
        let zoomed = session::place(h);
        a.reopen();
        let mut files = files;
        if let Some((dir, rx, hwnd)) = early {
            files.remove(0);
            if a.docs.is_empty() {
                a.open(None, false);
            }
            a.folder_worker(dir, Some(rx));
            hwnd.store(h as usize, std::sync::atomic::Ordering::SeqCst);
            a.tick();
        }
        a.launch(files);
        if a.docs.is_empty() {
            a.open(None, false)
        }
        ShowWindow(h, if zoomed { SW_SHOWMAXIMIZED } else { SW_SHOW });
        UpdateWindow(h);
        SetFocus(a.d().h);
        SetTimer(h, 1, 65, None);
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !matches!(msg.message, WM_TIMER | WM_PAINT | BLINK) {
                stir(h)
            }
            if matches!(msg.message, WM_KEYFIRST..=WM_KEYLAST | WM_LBUTTONDOWN..=WM_MOUSELAST) {
                blink(h)
            }
            match msg.message {
                CMD => a.command(msg.wParam, msg.lParam),
                m if (m == WM_TIMER && msg.wParam == 1 || m == WM_APP + 2) && msg.hwnd == h => {
                    a.tick();
                    if msg.message == WM_TIMER {
                        settle(h, a.watching())
                    }
                }
                WM_TIMER if msg.wParam == session::TIMER && msg.hwnd == h => {
                    a.remember_soon();
                    if PACE.get() == 0 {
                        lend_soon(h);
                    }
                }
                WM_TIMER if msg.wParam == LEND && msg.hwnd == h => lend(h),
                WM_TIMER if msg.wParam == REST && msg.hwnd == h => rest(h),
                WM_KEYDOWN | WM_SYSKEYDOWN if a.key(msg.wParam) => {}
                WM_DROPFILES => {
                    let drop = msg.wParam as HDROP;
                    for i in 0..late::DragQueryFileW(drop, u32::MAX, null_mut(), 0) {
                        let mut b = vec![0u16; 32768];
                        late::DragQueryFileW(drop, i, b.as_mut_ptr(), 32768);
                        a.open(Some(frombuf(&b)), false);
                    }
                    late::DragFinish(drop);
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}
