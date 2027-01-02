//! Loads and runs Notepad++ plugins from %LOCALAPPDATA%\SwiftPad\plugins.
//!
//! A plugin expects two editor windows that stay the same all the time, but here
//! every tab has its own. So plugins get two stand-ins, which pass everything on to
//! the editor that is showing on that side. The questions that plugins ask the main
//! window are answered in `answer.rs`, and their panels are in `dock.rs`.
use super::*;
use features::Notice;
use std::{
    cell::Cell,
    collections::VecDeque,
    fs,
    mem::replace,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};
use windows_sys::Win32::Storage::FileSystem::GetFileAttributesW;
use windows_sys::Win32::System::ApplicationInstallationAndServicing::*;

/// Commands of plugins, one after the other, and numbers that they can ask for.
const FIRST: usize = 22000;
const FREE: usize = 25000;
const LAST: usize = 29999;
/// One command for each installed plugin, to turn it off or remove it.
const MANAGE: usize = 21000;
pub const ADD: usize = 64;
pub const START: usize = 540;
pub const FOLDER: usize = 541;
const FAILED: usize = 542;
/// The place of this menu in the bar.
const MENU: usize = 9;

/// Events that Notepad++ has as well.
pub const READY: u32 = 1001;
pub const TOOLBAR: u32 = 1002;
pub const CLOSING: u32 = 1003;
pub const OPENED: u32 = 1004;
pub const CLOSED: u32 = 1005;
pub const OPENING: u32 = 1006;
pub const SAVING: u32 = 1007;
pub const SAVED: u32 = 1008;
pub const SHUTDOWN: u32 = 1009;
pub const ACTIVATED: u32 = 1010;
pub const LANGUAGE: u32 = 1011;
pub const STYLES: u32 = 1012;
pub const LOADING: u32 = 1014;
pub const FAILED_TO_LOAD: u32 = 1015;
pub const READ_ONLY: u32 = 1016;
pub const ORDER: u32 = 1017;
pub const LEAVING: u32 = 1019;
pub const STAYING: u32 = 1020;
pub const DARK: u32 = 1027;

#[repr(C)]
struct Handles {
    main: HWND,
    editor: HWND,
    second: HWND,
}
#[repr(C)]
struct Item {
    label: [u16; 64],
    action: usize,
    id: i32,
    checked: u8,
    /// Ctrl, Alt, Shift and the key.
    shortcut: *const [u8; 4],
}
struct Plugin {
    name: String,
    /// Its file name, which other plugins know it by.
    file: String,
    dll: HMODULE,
    notify: usize,
    message: usize,
    items: *mut Item,
    count: usize,
    /// The number of its first command.
    first: usize,
    /// It crashed, so leave it alone.
    broken: bool,
}
/// A folder with a plugin.
struct Known {
    name: String,
    on: bool,
}
#[derive(Clone, Copy)]
struct Shortcut {
    keys: [u8; 4],
    id: usize,
}
enum Event {
    App(u32, usize, usize),
    Editor(Box<Notice>, Vec<u8>),
}
/// A setting that a plugin made. Other tabs get it too once they show up.
struct Setting {
    side: usize,
    m: u32,
    a: usize,
    b: isize,
    /// Pixels, and their width and height.
    data: Vec<u8>,
    size: (usize, usize),
    number: usize,
}
struct Host {
    plugins: Vec<Plugin>,
    known: Vec<Known>,
    shortcuts: Vec<Shortcut>,
    /// The ones that plugins asked for.
    usual: Vec<Shortcut>,
    ticks: Vec<usize>,
    events: VecDeque<Event>,
    settings: Vec<Setting>,
    /// How many settings each editor has seen, for both sides.
    seen: Vec<(HWND, [usize; 2])>,
    made: usize,
    /// Size of the next picture for a marker or a list.
    picture: (usize, usize),
    /// The editor that has the keyboard, as far as plugins know.
    focus: HWND,
    /// Windows of plugins that want to handle keys like Tab themselves.
    dialogs: Vec<HWND>,
    /// Editors that plugins asked for.
    editors: Vec<HWND>,
    /// Next free command, marker and indicator.
    free: [usize; 3],
    /// Plugins that crashed and that the user doesn't know about yet.
    failed: Vec<String>,
}
impl Host {
    fn new() -> Self {
        Self {
            plugins: vec![],
            known: vec![],
            shortcuts: vec![],
            usual: vec![],
            ticks: vec![],
            events: VecDeque::new(),
            settings: vec![],
            seen: vec![],
            made: 0,
            picture: (0, 0),
            focus: null_mut(),
            dialogs: vec![],
            editors: vec![],
            free: [0; 3],
            failed: vec![],
        }
    }
    /// Plugins see one editor for all tabs, so it keeps the keyboard when another
    /// tab shows up. True when there is something to tell them.
    fn focused(&mut self, h: HWND, on: bool) -> bool {
        if !on {
            self.focus = null_mut();
            return true;
        }
        let lost = |e: &Event| matches!(e, Event::Editor(n, _) if n.h == h && n.code == BLUR);
        let same = match self.events.iter().rposition(lost) {
            Some(i) => self.events.remove(i).is_some(),
            None => self.focus == h,
        };
        self.focus = h;
        !same
    }
}
const FOCUS: u32 = 2028;
const BLUR: u32 = 2029;
#[derive(Clone, Copy)]
struct Target {
    h: HWND,
    call: usize,
    data: isize,
}
const NONE: Target = Target {
    h: null_mut(),
    call: 0,
    data: 0,
};
/// Also leave contexts that a plugin forgot about.
const EARLY: u32 = 1;
/// Changes that plugins hear about: text, undo, redo and indicators.
const USUAL: usize = 0x4063;

/// The main window, for plugins that work on another thread.
static MAIN: AtomicUsize = AtomicUsize::new(0);
/// Asked for every single message, so it has to be quick.
static ON: AtomicBool = AtomicBool::new(false);
thread_local! {
    static HOST: RefCell<Host> = RefCell::new(Host::new());
    /// How many times the app is at work right now. Plugins only run in between,
    /// when nothing is half done.
    static BUSY: Cell<u32> = const { Cell::new(0) };
    static STAND: Cell<[HWND; 2]> = const { Cell::new([null_mut(); 2]) };
    /// What the stand-ins did before, as real editors.
    static BASE: Cell<isize> = const { Cell::new(0) };
    static TARGET: Cell<[Target; 2]> = const { Cell::new([NONE; 2]) };
    /// The message that is on its way to an editor, through a plugin.
    static PASS: Cell<(HWND, u32)> = const { Cell::new((null_mut(), 0)) };
    static KINDS: Cell<usize> = const { Cell::new(USUAL) };
    static MASK: Cell<usize> = const { Cell::new(usize::MAX) };
    static FAULT: Cell<u32> = const { Cell::new(0) };
    static LOOKS: Cell<HANDLE> = const { Cell::new(null_mut()) };
    /// Set on the thread with the windows.
    static HERE: Cell<bool> = const { Cell::new(false) };
    /// The tab, language and state that plugins last heard of.
    static SHOWN: Cell<(HWND, *const lang::Lang, usize)> =
        const { Cell::new((null_mut(), null(), 0)) };
}

// Calls a function of a plugin and comes back even if it crashes. Rust has no
// `__try`, so this is a function with an exception handler written by hand.
#[cfg(target_arch = "aarch64")]
std::arch::global_asm!(
    ".globl swiftpad_try",
    ".globl swiftpad_after",
    ".p2align 4",
    ".seh_proc swiftpad_try",
    "swiftpad_try:",
    "stp x29, x30, [sp, #-16]!",
    ".seh_save_fplr_x 16",
    "mov x29, sp",
    ".seh_set_fp",
    ".seh_endprologue",
    "mov x8, x0",
    "mov x0, x1",
    "mov x1, x2",
    "mov x2, x3",
    "blr x8",
    "swiftpad_after:",
    "nop",
    ".seh_startepilogue",
    "ldp x29, x30, [sp], #16",
    ".seh_save_fplr_x 16",
    ".seh_endepilogue",
    "ret",
    ".seh_handler swiftpad_fault, @except",
    ".seh_endproc",
);
#[cfg(target_arch = "x86_64")]
std::arch::global_asm!(
    ".globl swiftpad_try",
    ".globl swiftpad_after",
    ".p2align 4",
    ".seh_proc swiftpad_try",
    "swiftpad_try:",
    "push rbp",
    ".seh_pushreg rbp",
    "mov rbp, rsp",
    ".seh_setframe rbp, 0",
    "sub rsp, 32",
    ".seh_stackalloc 32",
    ".seh_endprologue",
    "mov rax, rcx",
    "mov rcx, rdx",
    "mov rdx, r8",
    "mov r8, r9",
    "call rax",
    "swiftpad_after:",
    "nop",
    "add rsp, 32",
    "pop rbp",
    "ret",
    ".seh_handler swiftpad_fault, @except",
    ".seh_endproc",
);
extern "C" {
    fn swiftpad_try(f: usize, a: usize, b: usize, c: usize) -> isize;
    fn swiftpad_after();
}
#[link(name = "kernel32")]
extern "system" {
    fn RtlUnwindEx(
        frame: *const core::ffi::c_void,
        to: *const core::ffi::c_void,
        record: *const Exception,
        value: *const core::ffi::c_void,
        context: usize,
        history: usize,
    );
}
#[repr(C)]
struct Exception {
    code: u32,
    flags: u32,
}
/// Windows asks this about every exception that the plugin didn't handle itself.
#[no_mangle]
unsafe extern "C" fn swiftpad_fault(
    record: *const Exception,
    frame: *const core::ffi::c_void,
    _: usize,
    dispatch: *const [usize; 9],
) -> i32 {
    const UNWINDING: u32 = 0x66;
    const STACK_FULL: u32 = 0xc00000fd;
    let e = &*record;
    // Errors of Windows and C++, and those of Delphi.
    let error = e.code >> 30 == 3 || e.code == 0x0eedfade;
    if e.flags & UNWINDING == 0 && error && e.code != STACK_FULL {
        FAULT.set(e.code);
        let to = swiftpad_after as *const core::ffi::c_void;
        let (context, history) = ((*dispatch)[5], (*dispatch)[8]);
        RtlUnwindEx(frame, to, record, null(), context, history);
    }
    // ExceptionContinueSearch.
    1
}
/// Whether any plugin is loaded. Nothing else here takes time without one.
pub fn on() -> bool {
    ON.load(Relaxed)
}
pub fn busy() -> bool {
    BUSY.get() > 0
}
pub fn folder() -> PathBuf {
    prefs::folder().join("plugins")
}
/// Whether there is a folder for plugins. Asking this way doesn't open it, which
/// would make every start slower.
pub fn any() -> bool {
    let path = wide(&folder());
    unsafe { GetFileAttributesW(path.as_ptr()) != u32::MAX }
}
fn list() -> PathBuf {
    prefs::folder().join("plugins.txt")
}
fn host<T>(f: impl FnOnce(&mut Host) -> T) -> T {
    HOST.with(|h| f(&mut h.borrow_mut()))
}
/// Let the app do something, and tell plugins about it afterwards. Nothing happens
/// when the app is already at work.
pub unsafe fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    if busy() {
        return None;
    }
    let app = session::app();
    if app.is_null() {
        return None;
    }
    BUSY.set(1);
    // Windows made here shouldn't look like those of plugins.
    let mut old = 0;
    let looks = on() && ActivateActCtx(null_mut(), &mut old) != 0;
    let r = f(&mut *app);
    if looks {
        DeactivateActCtx(EARLY, old);
    }
    BUSY.set(0);
    flush();
    Some(r)
}
/// Read something from the app, which also works while it is at work.
pub unsafe fn look<T>(f: impl FnOnce(&App) -> T) -> Option<T> {
    session::app()
        .as_ref()
        .filter(|a| a.i < a.docs.len())
        .map(f)
}
/// Call a function of a plugin.
unsafe fn call(i: usize, f: usize, a: usize, b: usize, c: usize) -> isize {
    if f == 0 {
        return 0;
    }
    let (r, fault) = guard(f, a, b, c);
    if fault {
        broke(i);
    }
    r
}
pub unsafe fn guard(f: usize, a: usize, b: usize, c: usize) -> (isize, bool) {
    let (busy, hooks, pass) = (BUSY.get(), hook::depth(), PASS.get());
    let mut old = 0;
    let looks = !LOOKS.get().is_null() && ActivateActCtx(LOOKS.get(), &mut old) != 0;
    let r = swiftpad_try(f, a, b, c);
    if looks {
        DeactivateActCtx(EARLY, old);
    }
    let fault = FAULT.take() != 0;
    if fault {
        BUSY.set(busy);
        hook::unwind(hooks);
        PASS.set(pass);
        ReleaseCapture();
    }
    (r, fault)
}
/// Stop using a plugin that crashed.
unsafe fn broke(i: usize) {
    let new = host(|v| {
        let p = &mut v.plugins[i];
        if p.broken {
            return false;
        }
        p.broken = true;
        v.failed.push(p.name.clone());
        true
    });
    if new {
        PostMessageW(main_window(), CMD, FAILED, 0);
    }
}
fn main_window() -> HWND {
    MAIN.load(Relaxed) as HWND
}

/// Tell plugins about something once the app is done with it.
pub unsafe fn note(code: u32, id: usize) {
    note_from(code, main_window() as usize, id)
}
pub unsafe fn note_from(code: u32, from: usize, id: usize) {
    if on() {
        host(|v| v.events.push_back(Event::App(code, from, id)));
        if !busy() {
            flush()
        }
    }
}
/// Tell plugins about something right now, because it can't wait.
pub unsafe fn note_now(code: u32, id: usize) {
    if on() {
        deliver(Event::App(code, main_window() as usize, id))
    }
}
unsafe fn flush() {
    while !busy() {
        match host(|v| v.events.pop_front()) {
            Some(e) => deliver(e),
            None => return,
        }
    }
}
unsafe fn deliver(event: Event) {
    let mut n = match &event {
        Event::App(code, from, id) => {
            let mut n: Notice = zeroed();
            (n.h, n.id, n.code) = (*from as HWND, *id, *code);
            n
        }
        Event::Editor(n, text) => {
            let mut n = **n;
            if !text.is_empty() {
                n.text = text.as_ptr();
            }
            n
        }
    };
    announce(&mut n)
}
unsafe fn announce(n: &mut Notice) {
    for i in 0.. {
        let f = host(|v| {
            let p = v.plugins.get(i)?;
            Some(if p.broken { 0 } else { p.notify })
        });
        let Some(f) = f else { return };
        // A plugin may change its copy.
        let mut copy = *n;
        call(i, f, &raw mut copy as usize, 0, 0);
    }
}
/// An editor reports something.
pub unsafe fn editor(n: &Notice) {
    if !on() {
        return;
    }
    let targets = TARGET.get();
    let own = || host(|v| v.editors.contains(&n.h));
    let h = match targets.iter().position(|t| t.h == n.h && !n.h.is_null()) {
        Some(k) => STAND.get()[k],
        None if own() => n.h,
        None => return,
    };
    let text = n.code == 2008;
    if text && h != n.h && n.kind as usize & KINDS.get() & MASK.get() == 0 {
        return;
    }
    let mut n = *n;
    n.h = h;
    if matches!(n.code, FOCUS | BLUR) && !host(|v| v.focused(h, n.code == FOCUS)) {
        return;
    }
    // The text has to be read while it is there, so changes are never put off.
    if text || !busy() {
        return announce(&mut n);
    }
    let bytes = if n.text.is_null() {
        vec![]
    } else {
        std::ffi::CStr::from_ptr(n.text.cast())
            .to_bytes_with_nul()
            .to_vec()
    };
    n.text = null();
    host(|v| v.events.push_back(Event::Editor(Box::new(n), bytes)))
}
/// Whether the memory at `p` belongs to a call that is running right now. Other
/// programs can send us any number, but not one of these.
pub unsafe fn on_stack(p: isize) -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentThreadStackLimits;
    let (mut low, mut high) = (0, 0);
    GetCurrentThreadStackLimits(&mut low, &mut high);
    let here = &raw const low as usize;
    (here..high.saturating_sub(size_of::<Notice>())).contains(&(p as usize))
}
/// Pass a message of the main window on to all plugins.
pub unsafe fn relay(m: u32, a: usize, b: isize) {
    for i in 0.. {
        let f = host(|v| {
            v.plugins
                .get(i)
                .map(|p| if p.broken { 0 } else { p.message })
        });
        let Some(f) = f else { return };
        call(i, f, m as usize, a, b as usize);
    }
}
/// Pass a message from one plugin on to another.
pub unsafe fn tell(file: &str, what: isize) -> bool {
    let to = host(|v| {
        let i = v
            .plugins
            .iter()
            .position(|p| p.file.eq_ignore_ascii_case(file) && !p.broken)?;
        Some((i, v.plugins[i].message))
    });
    match to {
        Some((i, f)) => {
            const TO_PLUGIN: usize = 2024 + 47;
            call(i, f, TO_PLUGIN, 0, what as usize);
            true
        }
        None => false,
    }
}

/// Settings of an editor window, which in Notepad++ apply to every tab.
fn lasting(m: u32, a: usize) -> bool {
    match m {
        // Markers. The higher ones are SwiftPad's own.
        2040..=2042 | 2292..=2297 | 2476 | 2626 => a < edit::BOOKMARK,
        // Margins, and the width of additional ones.
        2242 => a > 3,
        2240 | 2244 | 2246 | 2248 | 2250 | 2252 => true,
        // Indicators.
        2080 | 2082 | 2510 | 2523 | 2558 | 2680 | 2682 | 2684 | 2751 => true,
        // Key bindings, selections, hovering, pictures, notes and separators.
        2070..=2072 | 2563 | 2565 | 2596 | 2614 | 2668 => true,
        2106 | 2264 | 2286 | 2548 | 2627 | 2651 | 2660 => true,
        _ => false,
    }
}
unsafe fn keep(side: usize, m: u32, a: usize, b: isize) {
    let size = host(|v| v.picture);
    let data = if matches!(m, 2626 | 2627) && b != 0 && size.0.max(size.1) <= 256 {
        std::slice::from_raw_parts(b as *const u8, size.0 * size.1 * 4).to_vec()
    } else {
        vec![]
    };
    host(|v| {
        v.settings
            .retain(|s| s.side != side || s.m != m || s.a != a);
        v.made += 1;
        let number = v.made;
        v.settings.push(Setting {
            side,
            m,
            a,
            b,
            data,
            size,
            number,
        });
        let h = TARGET.get()[side].h;
        if let Some(s) = v.seen.iter_mut().find(|s| s.0 == h) {
            s.1[side] = number
        }
    })
}
/// Give an editor what plugins have set up for this side since it was last here.
unsafe fn catch_up(side: usize, h: HWND) {
    let todo = host(|v| {
        let made = v.made;
        let from = match v.seen.iter_mut().find(|s| s.0 == h) {
            Some(s) => replace(&mut s.1[side], made),
            None => {
                let mut seen = [0; 2];
                seen[side] = made;
                v.seen.push((h, seen));
                0
            }
        };
        v.settings
            .iter()
            .filter(|s| s.side == side && s.number > from)
            .map(|s| (s.m, s.a, s.b, s.data.clone(), s.size))
            .collect::<Vec<_>>()
    });
    for (m, a, mut b, data, (width, height)) in todo {
        if matches!(m, 2626 | 2627) {
            if data.is_empty() {
                continue;
            }
            send(h, 2624, width, 0);
            send(h, 2625, height, 0);
            b = data.as_ptr() as isize;
        }
        send(h, m, a, b);
    }
}
/// Notepad++ has 64-bit positions in the messages that find text, read a range or
/// print. The editor takes those under other numbers.
fn roomy(m: u32) -> u32 {
    match m {
        2015 => 2778,
        2150 => 2196,
        2151 => 2777,
        2162 => 2039,
        _ => m,
    }
}
/// Pass an editor message on to the editor behind this stand-in.
unsafe fn forward(side: usize, m: u32, a: usize, b: isize) -> isize {
    let m = roomy(m);
    let t = TARGET.get()[side];
    let pass = |m: u32, a: usize, b: isize| {
        if t.call != 0 {
            let f: unsafe extern "C" fn(isize, u32, usize, isize) -> isize = transmute(t.call);
            f(t.data, m, a, b)
        } else {
            original(STAND.get()[side], m, a, b)
        }
    };
    match m {
        // Direct access, which has to come back here as well.
        2184 => return direct as *const () as isize,
        2772 => return direct_status as *const () as isize,
        2185 => return side as isize + 1,
        // Which changes the editor reports. SwiftPad always has to know about text.
        2359 => {
            MASK.set(a);
            session::unsure();
            return pass(m, a | 3, b);
        }
        2378 => return (MASK.get() & 0x7fffff) as isize,
        2358 => session::unsure(),
        2624 => host(|v| v.picture.0 = a),
        2625 => host(|v| v.picture.1 = a),
        _ if lasting(m, a) => keep(side, m, a, b),
        _ => {}
    }
    pass(m, a, b)
}
unsafe extern "C" fn direct(p: isize, m: u32, a: usize, b: isize) -> isize {
    let side = (p - 1).clamp(0, 1) as usize;
    if !HERE.get() {
        // Another thread, so go through the window.
        let message = (m, a, b);
        let p = &raw const message as isize;
        return send(main_window(), STAND_IN, side, p);
    }
    forward(side, m, a, b)
}
unsafe extern "C" fn direct_status(
    p: isize,
    m: u32,
    a: usize,
    b: isize,
    status: *mut i32,
) -> isize {
    let r = direct(p, m, a, b);
    if let Some(s) = status.as_mut() {
        *s = direct(p, 2383, 0, 0) as i32
    }
    r
}
unsafe fn original(h: HWND, m: u32, a: usize, b: isize) -> isize {
    CallWindowProcW(transmute::<isize, WNDPROC>(BASE.get()), h, m, a, b)
}
/// The window procedure of both stand-ins.
unsafe extern "system" fn stand(h: HWND, m: u32, a: usize, b: isize) -> isize {
    let side = (STAND.get()[1] == h) as usize;
    if m >= WM_USER {
        return forward(side, m, a, b);
    }
    let pass = PASS.get();
    if pass.1 == m && !pass.0.is_null() {
        // It came from the editor and went through a plugin. Now it goes back.
        PASS.set((null_mut(), 0));
        let r = hook::next(pass.0, m, a, b);
        PASS.set(pass);
        return r;
    }
    let to = TARGET.get()[side].h;
    match m {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            ValidateRect(h, null());
            0
        }
        WM_DESTROY | WM_NCDESTROY => original(h, m, a, b),
        WM_SETFOCUS => {
            if !to.is_null() {
                SetFocus(to);
            }
            0
        }
        // Painting stops until the plugin turns it on again, perhaps on another tab.
        WM_SETREDRAW => {
            if a != 0 {
                redraw(to)
            }
            0
        }
        WM_SETTEXT
        | WM_GETTEXT
        | WM_GETTEXTLENGTH
        | WM_KEYFIRST..=WM_KEYLAST
        | WM_COMMAND
        | WM_HSCROLL
        | WM_VSCROLL
        | WM_MOUSEFIRST..=WM_MOUSELAST
        | WM_CUT..=WM_UNDO
            if !to.is_null() =>
        {
            send(to, m, a, b)
        }
        _ => DefWindowProcW(h, m, a, b),
    }
}
/// Runs for the messages of an editor. Plugins may have changed how the stand-in
/// handles keys and clicks, so those take a detour.
unsafe extern "system" fn detour(h: HWND, m: u32, a: usize, b: isize, _: usize, _: usize) -> isize {
    if m < WM_USER && !matches!(m, WM_DESTROY | WM_NCDESTROY | WM_PAINT | WM_ERASEBKGND) {
        if let Some(k) = TARGET.get().iter().position(|t| t.h == h) {
            let s = STAND.get()[k];
            let f = GetWindowLongPtrW(s, GWLP_WNDPROC);
            if f != stand as *const () as isize && f != 0 && PASS.get().0.is_null() {
                PASS.set((h, m));
                let r = CallWindowProcW(transmute::<isize, WNDPROC>(f), s, m, a, b);
                PASS.set((null_mut(), 0));
                return r;
            }
        }
    }
    hook::next(h, m, a, b)
}
/// The message that `direct` sends from another thread.
pub const STAND_IN: u32 = WM_APP + 40;
pub unsafe fn from_thread(side: usize, p: isize) -> isize {
    let &(m, a, b) = &*(p as *const (u32, usize, isize));
    forward(side, m, a, b)
}
unsafe fn make_stand_ins(h: HWND) {
    if !STAND.get()[0].is_null() {
        return;
    }
    HERE.set(true);
    MAIN.store(h as usize, Relaxed);
    // .NET, drag and drop and many dialogs need this on the thread with the windows.
    late::OleInitialize(null());
    SetMenu(h, chrome::menu_handle());
    STAND.set([0, 1].map(|_| {
        let s = child(h, "Scintilla", "", WS_CLIPSIBLINGS, 0);
        send(s, 2037, 65001, 0);
        BASE.set(GetWindowLongPtrW(s, GWLP_WNDPROC));
        SetWindowLongPtrW(s, GWLP_WNDPROC, stand as *const () as isize);
        s
    }));
    // Plugins expect the modern look for their buttons and lists.
    let mut looks: ACTCTXW = zeroed();
    looks.cbSize = size_of::<ACTCTXW>() as _;
    looks.dwFlags = 0x88;
    looks.lpResourceName = 2 as _;
    looks.hModule = GetModuleHandleW(null());
    let made = CreateActCtxW(&looks);
    if made != INVALID_HANDLE_VALUE {
        LOOKS.set(made)
    }
}
/// Which side of the split view plugins should think of.
pub fn side(app: &App) -> usize {
    app.panes.is_some_and(|(_, r)| r == app.d().h) as usize
}
/// Let the stand-ins follow the editors on screen. `moved` when those have a new
/// place.
pub unsafe fn follow(app: &App, moved: bool) {
    if !on() || app.i >= app.docs.len() {
        return;
    }
    let (left, right) = app.panes.unwrap_or((app.d().h, null_mut()));
    let mut targets = TARGET.get();
    for (k, h) in [left, right].into_iter().enumerate() {
        let new = targets[k].h != h;
        if new {
            targets[k] = if h.is_null() {
                NONE
            } else {
                hook::add(h, detour, 3, 0);
                Target {
                    h,
                    call: send(h, 2184, 0, 0) as usize,
                    data: send(h, 2185, 0, 0),
                }
            };
            TARGET.set(targets);
            if !h.is_null() {
                catch_up(k, h);
            }
        }
        if new || moved {
            let s = STAND.get()[k];
            if h.is_null() {
                // Out of sight, but beside the other one, where it would open.
                let (width, height) = size(app.h);
                let flags = SWP_NOACTIVATE | SWP_HIDEWINDOW;
                SetWindowPos(s, HWND_BOTTOM, width, 0, width, height, flags);
                continue;
            }
            let mut r: RECT = zeroed();
            GetWindowRect(h, &mut r);
            let (width, height) = (r.right - r.left, r.bottom - r.top);
            let mut p = POINT {
                x: r.left,
                y: r.top,
            };
            ScreenToClient(app.h, &mut p);
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            SetWindowPos(s, HWND_BOTTOM, p.x, p.y, width, height, flags);
        }
    }
}
/// The editor of a closed tab is about to go.
pub fn forget(h: HWND) {
    if on() {
        TARGET.set(TARGET.get().map(|t| if t.h == h { NONE } else { t }));
        host(|v| v.seen.retain(|s| s.0 != h))
    }
}
/// Tell plugins when another tab is showing, or when it has changed its state.
pub unsafe fn watch(app: &App) {
    if !on() {
        return;
    }
    follow(app, false);
    let d = app.d();
    let state = (d.get(2140) != 0) as usize | (d.dirty() as usize) << 1;
    let (h, lang, was) = SHOWN.replace((d.h, d.lang, state));
    if h != d.h {
        note(ACTIVATED, d.h as usize);
        return;
    }
    if !eq(lang, d.lang) {
        note(LANGUAGE, d.h as usize)
    }
    if was & 1 != state & 1 {
        note_from(READ_ONLY, d.h as usize, state)
    }
}

/// Whether plugins and their menu take care of this command.
pub fn owns(id: usize) -> bool {
    matches!(id, ADD | START..=FAILED | MANAGE..=LAST)
}
/// Run a command from the menu, the toolbar or a key. Only call this while the app
/// isn't at work.
pub unsafe fn run(h: HWND, id: usize) {
    match id {
        ADD => add(h),
        START => start(h),
        FOLDER => {
            let _ = fs::create_dir_all(folder());
            let show = wide(&folder());
            let open = w("open");
            late::ShellExecuteW(
                h,
                open.as_ptr(),
                show.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }
        FAILED => {
            for name in host(|v| take(&mut v.failed)) {
                sheet::tell(
                    h,
                    Tone::Warn,
                    &format!("{name} stopped working"),
                    "SwiftPad turned the plugin off until you open SwiftPad again. Your files are fine.",
                );
            }
        }
        MANAGE..FIRST => manage(h, id - MANAGE),
        FREE.. => {
            // The way Notepad++ does it, for plugins that listen to the window.
            send(h, WM_COMMAND, id, 0);
        }
        _ => {
            let found = host(|v| {
                let i = v
                    .plugins
                    .iter()
                    .position(|p| (p.first..p.first + p.count).contains(&id))?;
                let p = &v.plugins[i];
                let action = (*p.items.add(id - p.first)).action;
                Some((i, if p.broken { 0 } else { action }))
            });
            if let Some((i, action)) = found.filter(|f| f.1 != 0) {
                if guard(action, 0, 0, 0).1 {
                    let name = host(|v| v.plugins[i].name.clone());
                    sheet::tell(
                        h,
                        Tone::Warn,
                        &format!("{name} had a problem"),
                        "The command stopped halfway, so check your text before you save it. A newer version of the plugin may help.",
                    );
                }
            }
        }
    }
    with(|a| a.refresh());
}
/// Run the command with this place in a plugin's list.
unsafe fn run_item(h: HWND, file: &str, item: i32) {
    let id = host(|v| {
        let p = v
            .plugins
            .iter()
            .find(|p| p.file.eq_ignore_ascii_case(file))?;
        (0..p.count as i32)
            .contains(&item)
            .then_some(p.first + item as usize)
    });
    if let Some(id) = id {
        run(h, id)
    }
}
/// A command that a plugin sent to the window. False if it isn't one.
pub unsafe fn command(h: HWND, a: usize, b: isize) -> bool {
    match a & 0xffff {
        FREE..=LAST => relay(WM_COMMAND, a, b),
        id @ FIRST..FREE if !busy() => run(h, id),
        id if a >> 16 == 0 => return answer::menu(h, id),
        _ => return false,
    }
    true
}
/// Run the plugin command for this key, if there is one.
pub unsafe fn key(h: HWND, msg: &MSG) -> bool {
    const RIGHT_ALT: i32 = 0xa5;
    if !on() || GetAncestor(msg.hwnd, GA_ROOT) != h {
        return false;
    }
    let down = |k: i32| GetKeyState(k) < 0;
    // AltGr types characters, and Windows reports it as Ctrl and Alt.
    if down(17) && down(RIGHT_ALT) {
        return false;
    }
    let keys = [
        down(17) as u8,
        down(18) as u8,
        down(16) as u8,
        msg.wParam as u8,
    ];
    let keys = keys::plain(keys);
    // Esc closes an open popup first.
    if keys == [0, 0, 0, 27] && IsWindowVisible(prompt::window()) != 0 {
        return false;
    }
    let id = host(|v| v.shortcuts.iter().find(|s| s.keys == keys).map(|s| s.id));
    if let Some(id) = id {
        run(h, id)
    }
    id.is_some()
}
/// Keys of a command, or None when it has none.
pub fn keys_of(id: usize) -> Option<[u8; 4]> {
    host(|v| v.shortcuts.iter().find(|s| s.id == id).map(|s| s.keys))
}
pub fn drop_keys(id: usize) -> bool {
    host(|v| {
        let n = v.shortcuts.len();
        v.shortcuts.retain(|s| s.id != id);
        v.shortcuts.len() != n
    })
}
/// Keys that SwiftPad uses itself: Ctrl, Ctrl+Shift, Alt and alone.
fn taken(keys: [u8; 4]) -> bool {
    let set: &[u8] = match keys {
        [1, 0, 0, _] => {
            b"ABCDFGHJKLNOPQRSTUVWXYZ0\x09\x20\x25\x26\x27\x28\x2d\x2e\x60\x6b\x6d\x71\x72\xbb\xbd"
        }
        [1, 0, 1, _] => b"DFHJLNOPQRSTUWZ\x09\x25\x26\x27\x28\x72",
        [0, 1, 0, _] => b"CEFHLMNOPSTV\x25\x26\x27\x28\x73",
        [0, 0, 0, k] if !(0x70..=0x87).contains(&k) => return true,
        [0, 0, 0, _] => b"\x71\x72\x74\x75\x76\x77\x79\x7a",
        [0, 0, 1, k] if !(0x70..=0x87).contains(&k) => return true,
        [0, 0, 1, _] => b"\x71\x72\x76",
        _ => return false,
    };
    set.contains(&keys[3])
}

/// The menu with all plugins.
pub unsafe fn menu() -> HMENU {
    chrome::own_menu(MENU)
}
pub unsafe fn tick(id: usize, on: bool) {
    let flag = if on { MF_CHECKED } else { MF_UNCHECKED };
    CheckMenuItem(chrome::menu_handle(), id as _, flag);
    host(|v| {
        v.ticks.retain(|t| *t != id);
        if on {
            v.ticks.push(id)
        }
    })
}
/// Commands of plugins that are switched on.
pub fn ticks() -> Vec<usize> {
    if on() {
        host(|v| v.ticks.clone())
    } else {
        vec![]
    }
}
pub fn label(id: usize) -> String {
    host(|v| {
        let p = v
            .plugins
            .iter()
            .find(|p| (p.first..p.first + p.count).contains(&id))?;
        let item = unsafe { &*p.items.add(id - p.first) };
        let name = text_of(&item.label).replace('&', "");
        Some(match keys_text_of(&v.shortcuts, id) {
            Some(keys) => format!("{name}  ({keys})"),
            None => name,
        })
    })
    .unwrap_or_default()
}
fn keys_text_of(all: &[Shortcut], id: usize) -> Option<String> {
    let s = all.iter().find(|s| s.id == id)?;
    Some(keys::shown(s.keys)).filter(|s| !s.is_empty())
}
/// The commands of all plugins, for the list of shortcuts.
pub fn rows() -> Vec<keys::Row> {
    if !on() {
        return vec![];
    }
    host(|v| {
        let mut rows = vec![];
        for p in &v.plugins {
            for i in 0..p.count {
                let item = unsafe { &*p.items.add(i) };
                if item.action == 0 {
                    continue;
                }
                let id = p.first + i;
                let find = |all: &[Shortcut]| all.iter().find(|s| s.id == id).map(|s| s.keys);
                let label = plain_label(item);
                rows.push(keys::Row {
                    id,
                    group: "Plugins".into(),
                    name: format!("{} > {label}", p.name),
                    mark: format!("{}|{label}", p.file),
                    usual: find(&v.usual),
                    keys: find(&v.shortcuts),
                })
            }
        }
        rows
    })
}
fn plain_label(item: &Item) -> String {
    let label = text_of(&item.label).replace('&', "");
    let label = label.split('\t').next().unwrap_or("");
    label.replace(char::is_control, " ").trim().into()
}
/// Give a command of a plugin other keys, or none.
pub fn set_keys(id: usize, keys: Option<[u8; 4]>) {
    if !owns(id) {
        return;
    }
    drop_keys(id);
    if let Some(keys) = keys {
        host(|v| v.shortcuts.push(Shortcut { keys, id }))
    }
}
fn text_of(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|v| *v == 0).unwrap_or(b.len())])
}
/// Set numbers aside for a plugin: commands, markers or indicators.
pub fn allocate(kind: usize, count: usize) -> Option<usize> {
    let (from, to) = [
        (FREE, LAST + 1),
        // The markers of comparisons come after these.
        (1, 10),
        // Below are SwiftPad's own, above those for typing in Chinese or Japanese.
        (13, 32),
    ][kind];
    host(|v| {
        let start = v.free[kind].max(from);
        if count == 0 || start + count > to {
            return None;
        }
        v.free[kind] = start + count;
        Some(start)
    })
}
pub fn report_also(kinds: usize) {
    KINDS.set(KINDS.get() | kinds)
}
/// Add or remove a window that handles its own keys.
pub fn dialog(h: HWND, add: bool) {
    host(|v| {
        v.dialogs.retain(|d| *d != h);
        if add {
            v.dialogs.push(h)
        }
    })
}
/// Another editor for a plugin.
pub unsafe fn new_editor(h: HWND) -> HWND {
    let e = child(h, "Scintilla", "", WS_CLIPSIBLINGS, 0);
    if !e.is_null() {
        send(e, 2037, 65001, 0);
        DIRECT.store(send(e, 2184, 0, 0) as usize, Relaxed);
        hook::add(e, own_editor, 4, 0);
        host(|v| v.editors.push(e));
    }
    e
}
/// Direct access to editors, which is the same for all of them.
static DIRECT: AtomicUsize = AtomicUsize::new(0);
unsafe extern "C" fn own_direct(p: isize, m: u32, a: usize, b: isize) -> isize {
    let f: unsafe extern "C" fn(isize, u32, usize, isize) -> isize =
        transmute(DIRECT.load(Relaxed));
    f(p, roomy(m), a, b)
}
unsafe extern "C" fn own_direct_status(
    p: isize,
    m: u32,
    a: usize,
    b: isize,
    status: *mut i32,
) -> isize {
    let r = own_direct(p, m, a, b);
    if let Some(s) = status.as_mut() {
        *s = own_direct(p, 2383, 0, 0) as i32
    }
    r
}
/// The messages of an editor that a plugin made.
unsafe extern "system" fn own_editor(
    h: HWND,
    m: u32,
    a: usize,
    b: isize,
    _: usize,
    _: usize,
) -> isize {
    match m {
        2184 => own_direct as *const () as isize,
        2772 => own_direct_status as *const () as isize,
        _ => hook::next(h, roomy(m), a, b),
    }
}
/// Offer a message to the windows of plugins. True when one of them took it.
pub unsafe fn handled(msg: &MSG) -> bool {
    if !on() {
        return false;
    }
    let keys = matches!(msg.message, WM_KEYFIRST..=WM_KEYLAST);
    let (dialogs, main) = (host(|v| v.dialogs.clone()), main_window());
    for d in dialogs {
        if IsWindow(d) == 0 {
            dialog(d, false);
        } else if (d == msg.hwnd || IsChild(d, msg.hwnd) != 0)
            && guard(
                IsDialogMessageW as *const () as usize,
                d as _,
                &raw const *msg as _,
                0,
            )
            .0 as i32
                != 0
        {
            return true;
        }
    }
    let foreign = dock::holds(msg.hwnd) || {
        let root = GetAncestor(msg.hwnd, GA_ROOT);
        !root.is_null() && root != main && root != prompt::window() && !dock::is_frame(root)
    };
    if !foreign || msg.hwnd.is_null() {
        return false;
    }
    // Keys typed into a panel are for the panel, except for SwiftPad's own ones.
    if keys && msg.message == WM_KEYDOWN && GetKeyState(17) < 0 && dock::holds(msg.hwnd) {
        let own = matches!(msg.wParam, 78 | 79 | 83 | 87 | 9);
        if own && with(|a| a.key(msg.wParam, msg.lParam & 1 << 30 != 0)) == Some(true) {
            return true;
        }
    }
    TranslateMessage(msg);
    let (_, fault) = guard(
        DispatchMessageW as *const () as usize,
        &raw const *msg as _,
        0,
        0,
    );
    if fault {
        if let Some(file) = dock::crashed(msg.hwnd) {
            if let Some(i) = host(|v| {
                v.plugins
                    .iter()
                    .position(|p| p.file.eq_ignore_ascii_case(&file))
            }) {
                broke(i)
            }
        }
    }
    true
}

/// What is known about each plugin, one per line, such as `off=Name`.
fn notes() -> Vec<(String, String)> {
    fs::read_to_string(list())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.into(), v.into()))
        .collect()
}
fn write_notes(v: &[(String, String)]) {
    let text: String = v.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    if fs::read_to_string(list()).unwrap_or_default() != text {
        prefs::write("plugins.txt", &text);
    }
}
fn change_notes(key: &str, name: &str, add: bool) {
    let mut v = notes();
    v.retain(|(k, n)| k != key || n != name);
    if add {
        v.push((key.into(), name.into()))
    }
    write_notes(&v)
}
use std::{io::Write, os::windows::fs::OpenOptionsExt};
/// Names the plugin that is being loaded, in case it takes SwiftPad down with it.
struct Trying(PathBuf);
impl Trying {
    fn path() -> PathBuf {
        prefs::folder().join("plugins.loading")
    }
    fn begin(name: &str) -> Self {
        let p = Self::path();
        // It only lives for a moment, so it doesn't have to reach the disk.
        const TEMPORARY: u32 = 0x100;
        let file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .attributes(TEMPORARY)
            .open(&p);
        if let Ok(mut f) = file {
            let _ = write!(f, "{}\t{name}", std::process::id());
        }
        Self(p)
    }
    /// The plugin that ended an earlier SwiftPad.
    unsafe fn failed() -> Option<String> {
        use windows_sys::Win32::System::Threading::*;
        let text = fs::read_to_string(Self::path()).ok()?;
        let (id, name) = text.split_once('\t')?;
        let other = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id.parse().ok()?);
        if !other.is_null() {
            // Still loading it, in another window.
            let mut code = 0;
            GetExitCodeProcess(other, &mut code);
            CloseHandle(other);
            if code == STILL_ACTIVE as u32 {
                return None;
            }
        }
        let _ = fs::remove_file(Self::path());
        Some(name.into())
    }
}
impl Drop for Trying {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
/// Load all plugins, once the window is there.
unsafe fn start(h: HWND) {
    let Ok(all) = fs::read_dir(folder()) else {
        return;
    };
    let mut names: Vec<String> = all
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    let mut known = notes();
    for (_, name) in known.iter().filter(|(k, _)| k == "remove") {
        if fs::remove_dir_all(folder().join(name)).is_ok() || !folder().join(name).exists() {
            names.retain(|n| n != name)
        }
    }
    let gone = |k: &str, n: &str| k == "remove" && !folder().join(n).exists();
    if known.iter().any(|(k, n)| gone(k, n)) {
        known.retain(|(k, n)| !gone(k, n));
        write_notes(&known);
    }
    // Updates wait until the old version isn't in use.
    for new in names.iter().filter(|n| n.ends_with(".new")) {
        let (from, to) = (
            folder().join(new),
            folder().join(new.trim_end_matches(".new")),
        );
        if fs::remove_dir_all(&to).is_ok() || !to.exists() {
            let _ = fs::rename(from, to);
        }
    }
    names.retain(|n| !n.ends_with(".new") && file_of(n).exists());
    if names.is_empty() {
        return;
    }
    if let Some(name) = Trying::failed() {
        change_notes("off", &name, true);
        known.push(("off".into(), name.clone()));
        sheet::tell(
            h,
            Tone::Warn,
            &format!("{name} is turned off"),
            "SwiftPad closed while it was loading this plugin. You can turn it on again in the Plugins menu.",
        );
    }
    let mut failed = vec![];
    for name in names {
        let on = !known.iter().any(|(k, n)| k != "panel" && *n == name);
        host(|v| {
            v.known.push(Known {
                name: name.clone(),
                on,
            })
        });
        if on {
            if let Err(e) = load(h, &name) {
                failed.push(format!("{name}: {e}"));
                list_missing(&name, "not loaded")
            }
        } else {
            list_missing(&name, "off")
        }
    }
    begin(h);
    if !failed.is_empty() {
        sheet::tell(
            h,
            Tone::Fail,
            "Some plugins couldn't be loaded",
            &failed.join("\n\n"),
        );
    }
}
fn file_of(name: &str) -> PathBuf {
    folder().join(name).join(format!("{name}.dll"))
}
/// Show a plugin in the menu that isn't loaded.
unsafe fn list_missing(name: &str, why: &str) {
    let id = host(|v| v.known.iter().position(|k| k.name == name)).unwrap_or(0);
    entry(0, MANAGE + id, &format!("{name} ({})", locale::text(why)))
}
/// Take such a plugin out of the menu, and the separator after the last one.
unsafe fn unlist(i: usize) {
    DeleteMenu(menu(), (MANAGE + i) as u32, MF_BYCOMMAND);
    if GetMenuState(menu(), 0, MF_BYPOSITION) & MF_SEPARATOR != 0 {
        DeleteMenu(menu(), 0, MF_BYPOSITION);
    }
}
/// Add a row above the ones that are always there, sorted by name.
unsafe fn entry(flag: u32, id: usize, name: &str) {
    let m = menu();
    let count = GetMenuItemCount(m);
    let label = |i: i32| {
        let mut b = [0; 256];
        let n = GetMenuStringW(m, i as _, b.as_mut_ptr(), 256, MF_BYPOSITION);
        String::from_utf16_lossy(&b[..n.max(0) as usize])
    };
    // The first separator comes with the first plugin.
    let end = (0..count).find(|&i| GetMenuItemID(m, i) as usize == ADD);
    let end = end.unwrap_or(count);
    let mut plugins = end - 1;
    if end == 0 {
        InsertMenuW(m, 0, MF_BYPOSITION | MF_SEPARATOR, 0, null());
        plugins = 0;
    }
    let lower = name.to_lowercase();
    let at = (0..plugins).find(|&i| label(i).to_lowercase() > lower);
    let name = w(&name.replace('&', "&&"));
    let at = at.unwrap_or(plugins) as u32;
    InsertMenuW(m, at, MF_BYPOSITION | MF_STRING | flag, id, name.as_ptr());
}
/// Load one plugin from its folder and put it in the menu.
unsafe fn load(h: HWND, name: &str) -> Result<usize, String> {
    let path = file_of(name);
    check(&path)?;
    let _trying = Trying::begin(name);
    make_stand_ins(h);
    let (dll, fault) = guard(
        load_file as *const () as usize,
        wide(&path).as_ptr() as usize,
        0,
        0,
    );
    if fault {
        return Err("It stopped working while it was loading.".into());
    }
    let dll = dll as HMODULE;
    if dll.is_null() {
        return Err(match GetLastError() {
            ERROR_MOD_NOT_FOUND => {
                "It needs another file that isn't there. Many plugins need the Microsoft Visual C++ Redistributable.".into()
            }
            ERROR_PROC_NOT_FOUND => "It needs a newer version of Windows or of another file.".into(),
            _ => std::io::Error::last_os_error().to_string(),
        });
    }
    let find = |name: &std::ffi::CStr| {
        GetProcAddress(dll, name.as_ptr().cast()).map_or(0, |f| f as *const () as usize)
    };
    let [set, funcs, title, notify, message, unicode] = [
        c"setInfo",
        c"getFuncsArray",
        c"getName",
        c"beNotified",
        c"messageProc",
        c"isUnicode",
    ]
    .map(find);
    if set == 0 || funcs == 0 {
        return Err("This isn't a Notepad++ plugin.".into());
    }
    if unicode != 0 && guard(unicode, 0, 0, 0).0 & 0xff == 0 {
        return Err("It's too old. SwiftPad needs a version that supports Unicode.".into());
    }
    ON.store(true, Relaxed);
    look(|a| follow(a, true));
    let [editor, second] = STAND.get();
    let mut handles = Handles {
        main: h,
        editor,
        second,
    };
    let failed = "It stopped working while it was starting.";
    if guard(set, &raw mut handles as usize, 0, 0).1 {
        return Err(failed.into());
    }
    let mut shown = name.to_owned();
    if title != 0 {
        let p = guard(title, 0, 0, 0).0 as *const u16;
        if !p.is_null() {
            let n = (0..260).take_while(|&i| *p.add(i) != 0).count();
            let own = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            if !own.trim().is_empty() {
                shown = own.replace('&', "").trim().to_owned()
            }
        }
    }
    let mut count = 0i32;
    let (items, fault) = guard(funcs, &raw mut count as usize, 0, 0);
    let items = items as *mut Item;
    if fault {
        return Err(failed.into());
    }
    let count = if items.is_null() {
        0
    } else {
        count.max(0) as usize
    };
    let first = host(|v| v.plugins.last().map_or(FIRST, |p| p.first + p.count));
    if first + count > FREE {
        return Err("There are too many plugins.".into());
    }
    add_languages(name, dll);
    let sub = CreatePopupMenu();
    let mut ticks = vec![];
    host(|v| {
        for i in 0..count {
            let item = &mut *items.add(i);
            let id = first + i;
            let mut label = text_of(&item.label);
            if item.action == 0 {
                AppendMenuW(sub, MF_SEPARATOR, 0, null());
                continue;
            }
            item.id = id as i32;
            let usual = item.shortcut.as_ref().filter(|k| k[3] != 0);
            let usual = usual.map(|k| [k[0].min(1), k[1].min(1), k[2].min(1), k[3]]);
            let usual = usual.filter(|k| !taken(*k) && !v.usual.iter().any(|s| s.keys == *k));
            if let Some(keys) = usual {
                v.usual.push(Shortcut { keys, id })
            }
            let now = keys::changed(&format!("{name}.dll|{}", plain_label(item)));
            let now = now.unwrap_or(usual.filter(|k| !keys::chosen(*k)));
            if let Some(keys) = now {
                v.shortcuts.push(Shortcut { keys, id });
                let keys = keys::shown(keys);
                if !keys.is_empty() {
                    label = format!("{}\t{keys}", label.split('\t').next().unwrap_or(""));
                }
            }
            AppendMenuW(sub, MF_STRING, id, w(&label).as_ptr());
            if item.checked != 0 {
                ticks.push(id)
            }
        }
        v.plugins.push(Plugin {
            name: shown.clone(),
            file: format!("{name}.dll"),
            dll,
            notify,
            message,
            items,
            count,
            first,
            broken: false,
        });
    });
    let manage = host(|v| v.known.iter().position(|k| k.name == name)).unwrap_or(0);
    if count > 0 {
        AppendMenuW(sub, MF_SEPARATOR, 0, null());
    }
    let label = w(locale::word("Turn off or remove…"));
    AppendMenuW(sub, MF_STRING, MANAGE + manage, label.as_ptr());
    entry(MF_POPUP, sub as usize, &shown);
    for id in ticks {
        tick(id, true)
    }
    Ok(host(|v| v.plugins.len() - 1))
}
/// Offer the languages that a plugin can colour.
unsafe fn add_languages(name: &str, dll: HMODULE) {
    let find = |name: &std::ffi::CStr| {
        GetProcAddress(dll, name.as_ptr().cast()).map_or(0, |f| f as *const () as usize)
    };
    let [count, title, create] = [c"GetLexerCount", c"GetLexerName", c"CreateLexer"].map(find);
    if count == 0 || title == 0 || create == 0 {
        return;
    }
    let Ok(xml) = fs::read(folder().join("Config").join(format!("{name}.xml"))) else {
        return;
    };
    let mut names = vec![];
    for i in 0..(guard(count, 0, 0, 0).0 as i32).clamp(0, 30) {
        let mut b = [0u8; 256];
        guard(title, i as usize, b.as_mut_ptr() as usize, b.len());
        let text = std::ffi::CStr::from_bytes_until_nul(&b).unwrap_or_default();
        names.push(text.to_string_lossy().into_owned())
    }
    names.retain(|n| !n.is_empty());
    let first = lang::count();
    lang::add(&String::from_utf8_lossy(&xml), &names, create);
    let menu = chrome::own_menu(5);
    if first < lang::count() && lang::get_added(0).is_some_and(|l| lang::place(l) == first) {
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
    }
    for (i, l) in lang::all().iter().enumerate().skip(first) {
        AppendMenuW(menu, MF_STRING, 400 + i, w(l.name).as_ptr());
    }
    with(|a| {
        for d in &mut a.docs {
            d.syntax();
            d.theme()
        }
    });
}
unsafe extern "C" fn load_file(path: *const u16) -> HMODULE {
    LoadLibraryExW(
        path,
        null_mut(),
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
    )
}
const ARM: bool = cfg!(target_arch = "aarch64");
/// Only files for the same processor can be loaded, so say so before Windows does.
fn check(path: &Path) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut kind = [0u8; 6];
    let mut read = || -> std::io::Result<()> {
        let mut f = fs::File::open(path)?;
        let mut at = [0u8; 4];
        f.seek(SeekFrom::Start(0x3c))?;
        f.read_exact(&mut at)?;
        f.seek(SeekFrom::Start(u32::from_le_bytes(at) as u64))?;
        f.read_exact(&mut kind)
    };
    read().map_err(|e| e.to_string())?;
    match kind {
        [b'P', b'E', 0, 0, 0x64, 0x86] if ARM => Err(
            "It's the x64 version. This SwiftPad needs the Arm64 one, or you can use the x64 SwiftPad."
                .into(),
        ),
        [b'P', b'E', 0, 0, 0x64, 0xaa] if !ARM => {
            Err("It's the Arm64 version. This SwiftPad needs the x64 one.".into())
        }
        [b'P', b'E', 0, 0, 0x64, 0x86 | 0xaa] => Ok(()),
        [b'P', b'E', ..] => Err("It's the 32-bit version. SwiftPad needs the 64-bit one.".into()),
        _ => Err("This isn't a plugin file.".into()),
    }
}
/// Everything is loaded, so plugins can start.
unsafe fn begin(h: HWND) {
    if !on() {
        return;
    }
    note_now(TOOLBAR, 0);
    let files = look(|a| {
        let open = a.docs.iter().filter(|d| d.path.is_some());
        open.map(|d| d.h as usize).collect::<Vec<_>>()
    });
    for id in files.unwrap_or_default() {
        note_now(OPENING, id);
        note_now(OPENED, id);
    }
    with(|a| watch(a));
    // Bring back the panels that were open.
    dock::load(notes().into_iter().filter(|n| n.0 == "panel").map(|n| n.1));
    for (file, item) in dock::open_before() {
        run_item(h, &file, item)
    }
    note_now(READY, 0);
    with(|a| {
        a.layout();
        a.refresh()
    });
}
/// SwiftPad is closing.
pub unsafe fn end() {
    if !on() {
        return;
    }
    let mut v = notes();
    v.retain(|n| n.0 != "panel");
    v.extend(dock::save().into_iter().map(|p| ("panel".into(), p)));
    write_notes(&v);
    note_now(SHUTDOWN, 0);
    host(|v| v.events.clear());
    ON.store(false, Relaxed);
}
/// The windows are gone, so let go of the plugins too. Some wait for their own threads
/// then, and Windows ends those as soon as SwiftPad does.
pub unsafe fn unload() {
    let all: Vec<_> = host(|v| {
        let fine = v.plugins.iter().filter(|p| !p.broken);
        fine.map(|p| p.dll as usize).collect()
    });
    for dll in all {
        guard(FreeLibrary as *const () as usize, dll, 0, 0);
    }
}
/// Turn a plugin on or off, or remove it.
unsafe fn manage(h: HWND, i: usize) {
    let Some((name, on)) = host(|v| v.known.get(i).map(|k| (k.name.clone(), k.on))) else {
        return;
    };
    let (switch, now) = if on {
        (
            "Turn off",
            "This takes effect when you open SwiftPad again.",
        )
    } else {
        ("Turn on", "SwiftPad doesn't load this plugin.")
    };
    let pick = sheet::choose(
        h,
        Tone::Ask,
        &name,
        now,
        &[(IDYES, switch), (IDNO, "Remove"), (IDCANCEL, "Cancel")],
        IDYES,
    );
    match pick {
        IDYES if on => {
            change_notes("off", &name, true);
            host(|v| v.known[i].on = false);
            prefs::note(format!("{name} is off from the next start"));
        }
        IDYES => {
            change_notes("off", &name, false);
            change_notes("remove", &name, false);
            host(|v| v.known[i].on = true);
            if loaded(&name) {
                return prefs::note(format!("{name} stays on"));
            }
            unlist(i);
            bring_in(h, &name);
        }
        IDNO => {
            let folder = folder().join(&name);
            let sure = sheet::confirm(
                h,
                Tone::Warn,
                &format!("Remove {name}?"),
                &format!("This deletes {}. Its settings stay.", folder.display()),
                "Remove",
                "Cancel",
            );
            if !sure {
                return;
            }
            if !loaded(&name) && fs::remove_dir_all(&folder).is_ok() {
                change_notes("off", &name, false);
                unlist(i);
                prefs::note(format!("Removed {name}"));
            } else {
                change_notes("remove", &name, true);
                host(|v| v.known[i].on = false);
                prefs::note(format!("{name} will be gone when you open SwiftPad again"));
            }
        }
        _ => {}
    }
}
fn loaded(name: &str) -> bool {
    let file = format!("{name}.dll");
    host(|v| v.plugins.iter().any(|p| p.file == file))
}
/// Load a plugin while SwiftPad is already open.
unsafe fn bring_in(h: HWND, name: &str) {
    match load(h, name) {
        Ok(i) => {
            for code in [TOOLBAR, READY, ACTIVATED] {
                let id = if code == ACTIVATED {
                    look(|a| a.d().h as usize).unwrap_or(0)
                } else {
                    0
                };
                let mut n: Notice = zeroed();
                (n.h, n.id, n.code) = (h, id, code);
                let f = host(|v| v.plugins[i].notify);
                call(i, f, &raw mut n as usize, 0, 0);
            }
            with(|a| a.layout());
            prefs::note(format!("{name} is ready in the Plugins menu"));
        }
        Err(e) => {
            sheet::tell(h, Tone::Fail, &format!("Couldn't load {name}"), &e);
        }
    }
}
/// Ask for a plugin and install it.
unsafe fn add(h: HWND) {
    let Some(from) = pick(h) else { return };
    match unpack(&from) {
        Ok((name, stage)) => {
            let sure = sheet::confirm(
                h,
                Tone::Warn,
                &format!("Add {name}?"),
                "Only add plugins you trust. A plugin can do anything your account can.",
                "Add plugin",
                "Cancel",
            );
            if !sure {
                let _ = fs::remove_dir_all(stage);
                return;
            }
            install(h, &name, &stage);
        }
        Err(e) => {
            sheet::tell(h, Tone::Fail, "Couldn't add the plugin", &e);
        }
    }
}
unsafe fn pick(h: HWND) -> Option<PathBuf> {
    let filter = locale::text("Plugins") + " (*.dll, *.zip)\0*.dll;*.zip\0";
    ask_file(h, &filter, false, "", false).pop()
}
/// Copy a plugin next to where it will be, and find out its name.
unsafe fn unpack(from: &Path) -> Result<(String, PathBuf), String> {
    let stage = folder().join(format!(".adding-{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    let done = fill(from, &stage);
    if done.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    done.map(|name| (name, stage))
}
/// Unpack a ZIP file into a folder.
pub fn expand(from: &Path, to: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    // Part of Windows since 2018.
    let tar = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("System32\\tar.exe");
    let done = std::process::Command::new(tar)
        .arg("-xf")
        .arg(from)
        .arg("-C")
        .arg(to)
        .creation_flags(NO_WINDOW)
        .status();
    done.is_ok_and(|s| s.success())
}
unsafe fn fill(from: &Path, stage: &Path) -> Result<String, String> {
    let ending = from.extension().unwrap_or_default().to_ascii_lowercase();
    if ending == "zip" {
        if !expand(from, stage) {
            return Err("The ZIP file couldn't be opened.".into());
        }
    } else if ending == "dll" {
        check(from)?;
        let folder = from.parent().unwrap_or(Path::new(""));
        let own = folder.file_name().map(|s| s.to_ascii_lowercase())
            == from.file_stem().map(|s| s.to_ascii_lowercase());
        let copied = if own {
            // The plugin's own folder has everything it needs.
            copy_all(folder, stage)
        } else {
            fs::copy(from, stage.join(from.file_name().unwrap_or_default())).map(|_| ())
        };
        copied.map_err(|e| e.to_string())?;
    } else {
        return Err("Pick a plugin's .dll file, or the .zip file it came in.".into());
    }
    // Some ZIP files have everything in one more folder.
    let mut root = stage.to_owned();
    for _ in 0..2 {
        let inside: Vec<_> = fs::read_dir(&root)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.path())
            .collect();
        match &inside[..] {
            [one] if one.is_dir() => root = one.clone(),
            _ => break,
        }
    }
    let mut problem = "There is no plugin in this file.".to_owned();
    let mut files: Vec<_> = fs::read_dir(&root)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")))
        .collect();
    files.sort();
    for file in files {
        if let Err(e) = check(&file) {
            problem = e;
            continue;
        }
        if !is_plugin(&file) {
            continue;
        }
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        let name = name.into_owned();
        if root != stage {
            // Everything moves up to where it belongs.
            let away = stage.with_extension("up");
            let _ = fs::remove_dir_all(&away);
            fs::rename(&root, &away).map_err(|e| e.to_string())?;
            fs::remove_dir_all(stage).map_err(|e| e.to_string())?;
            fs::rename(&away, stage).map_err(|e| e.to_string())?;
        }
        return Ok(name);
    }
    Err(problem)
}
/// Look for a plugin's functions without running any of it.
unsafe fn is_plugin(file: &Path) -> bool {
    let path = wide(file);
    let dll = LoadLibraryExW(path.as_ptr(), null_mut(), DONT_RESOLVE_DLL_REFERENCES);
    if dll.is_null() {
        return false;
    }
    let found = GetProcAddress(dll, c"getFuncsArray".as_ptr().cast()).is_some()
        && GetProcAddress(dll, c"setInfo".as_ptr().cast()).is_some();
    FreeLibrary(dll);
    found
}
fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_all(&e.path(), &target)?
        } else {
            fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}
unsafe fn install(h: HWND, name: &str, stage: &Path) {
    let to = folder().join(name);
    let later = folder().join(format!("{name}.new"));
    let _ = fs::remove_dir_all(&later);
    for key in ["off", "remove"] {
        change_notes(key, name, false);
    }
    let known = host(|v| v.known.iter().position(|k| k.name == name));
    if loaded(name) {
        // Windows keeps the files of a loaded plugin locked.
        match fs::rename(stage, &later) {
            Ok(()) => prefs::note(format!("Open SwiftPad again to finish updating {name}")),
            Err(e) => sheet::tell(h, Tone::Fail, "Couldn't add the plugin", &e.to_string()),
        }
        return;
    }
    let moved = if to.exists() {
        fs::remove_dir_all(&to).and_then(|_| fs::rename(stage, &to))
    } else {
        fs::rename(stage, &to)
    };
    if let Err(e) = moved {
        let _ = fs::remove_dir_all(stage);
        return sheet::tell(h, Tone::Fail, "Couldn't add the plugin", &e.to_string());
    }
    match known {
        Some(i) => {
            host(|v| v.known[i].on = true);
            unlist(i);
        }
        None => host(|v| {
            v.known.push(Known {
                name: name.into(),
                on: true,
            })
        }),
    }
    bring_in(h, name)
}
