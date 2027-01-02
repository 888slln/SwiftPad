//! The popup for find and replace, and the small ones that ask for a line, a page or a
//! file name. It stays open next to the text while you work.
use super::*;
use edit::Next;
use find::{Finder, Query};
use pattern::Template;
use std::{cell::Cell, fs};

/// The kinds of popup, which are also the commands that open them.
pub const FIND: usize = 10;
pub const REPLACE: usize = 11;
pub const LINE: usize = 12;
pub const FILTER: usize = 42;
pub const PAGES: usize = 46;
pub const FILES: usize = 48;
pub const RENAME: usize = 98;
pub const COLUMN: usize = 502;
/// Opens the same as `FILES`.
const IN_FILES: usize = 505;
/// Commands of the popup.
const NEXT: usize = 61;
const ONE: usize = 62;
const ALL: usize = 63;
const CASE: usize = 65;
const REGEX: usize = 66;
const CLOSE: usize = 67;
const WORD: usize = 68;
pub const ZEROS: usize = 69;
const ESCAPES: usize = 80;
const SCOPE: usize = 81;
const MORE: usize = 82;
/// The earlier texts of the first and the second field.
const EARLIER: usize = 83;
const EXCHANGE: usize = 85;
const CAPITALS: usize = 86;
const TABS: usize = 87;
const DOT: usize = 88;
const WRAP: usize = 89;
const SELECT: usize = 91;
const LINES: usize = 93;
const FORGET: usize = 94;
const BACK: usize = 21;
const MARK: usize = 331;
const COUNT_ALL: usize = 333;
/// The first command for an earlier text, and how many there are for each field.
pub const PICK: usize = 160;
const KEPT: usize = 15;

pub const TIMER: usize = 8;
/// How much is searched in one go while the matches are counted, how many of them get
/// a number, and how far to look for the first one while typing.
const PART: usize = 16 * 1024 * 1024;
const NUMBERED: usize = 100_000;
const AHEAD: usize = 64 * 1024 * 1024;
const SLOW: usize = 4 * 1024 * 1024;

/// Heights at 100%: the title, a field and an option with the space below, the message
/// and the row of buttons.
const HEAD: i32 = 38;
const FIELD: i32 = 32;
const OPTION: i32 = 24;
const SAY: i32 = 24;
const FOOT: i32 = 48;
const PAD: i32 = 14;
/// The fields with their labels, the buttons on the left and the right, and the title.
type Parts = (
    &'static [(usize, &'static str)],
    &'static [usize],
    &'static [usize],
    &'static str,
);

thread_local! {
    /// Goes up with every change of a text.
    static EDITS: Cell<usize> = const { Cell::new(0) };
    static LOOK: RefCell<Look> = RefCell::default();
    static HOT: Cell<usize> = const { Cell::new(0) };
    static PRESS: Cell<usize> = const { Cell::new(0) };
    /// Writes the earlier texts down.
    static SAVING: Cell<Option<std::thread::JoinHandle<()>>> = const { Cell::new(None) };
}
pub fn edited() {
    EDITS.set(EDITS.get().wrapping_add(1));
}

#[derive(Default)]
pub struct Prompt {
    pub mode: usize,
    /// Find, replace, and the start and step for numbers. Made when first needed.
    fields: [HWND; 4],
    /// The text to find, while the first field is used for a line or a file name.
    find: String,
    /// Options that are switched on, by command.
    on: Vec<usize>,
    /// The tab that gets another name.
    tab: usize,
    /// Where typing starts to search, and the match that was found last.
    anchor: usize,
    hit: Option<(usize, usize)>,
    /// Earlier texts, newest first, and whether they still have to be written down.
    earlier: [Vec<String>; 2],
    unsaved: bool,
    count: Count,
}
/// All matches in the tab, counted a part at a time.
#[derive(Default)]
struct Count {
    /// What was counted. Anything else starts over.
    query: Query,
    doc: usize,
    edits: usize,
    scope: bool,
    finder: Option<Finder>,
    /// Counted up to here, and whether that is all or it takes too long.
    at: usize,
    done: bool,
    long: bool,
    total: usize,
    starts: Vec<u32>,
}
/// The window, and what is painted in it.
#[derive(Default)]
struct Look {
    window: HWND,
    /// Without the rounded corners of Windows 11, it needs a line around it.
    square: bool,
    mode: usize,
    /// How far its right edge and its top are from those of the main window.
    spot: Option<(i32, i32)>,
    /// The field that gets the caret when the popup becomes active.
    last: HWND,
    boxes: Vec<(RECT, HWND)>,
    labels: Vec<(RECT, &'static str)>,
    buttons: Vec<(usize, RECT)>,
    on: Vec<usize>,
    /// Such as "3 of 12", and whether that is bad news.
    count: String,
    bad: bool,
    say: String,
}
fn searches(mode: usize) -> bool {
    matches!(mode, FIND | REPLACE | FILES)
}
fn label(mode: usize, id: usize) -> &'static str {
    locale::word(match id {
        FIND => "Find",
        REPLACE => "Replace",
        FILES => "In files",
        NEXT => match mode {
            FILES => "Find all",
            COLUMN => "Insert text",
            FILTER => "Open",
            LINE | PAGES => "Go",
            RENAME => "Rename",
            _ => "Next",
        },
        ONE => "Replace",
        ALL if mode == COLUMN => "Insert numbers",
        ALL => "Replace all",
        TABS => "All tabs",
        SELECT => "Select all",
        MARK => "Mark all",
        CASE => "Match case",
        WORD => "Whole words",
        REGEX => "Regular expression",
        ESCAPES => "Use \\n and \\t",
        SCOPE => "Only in selection",
        WRAP => "Wrap around",
        CAPITALS => "Keep capitals",
        DOT => "Dot matches line ends",
        ZEROS => "Leading zeros",
        _ => "",
    })
}
fn option(id: usize) -> bool {
    matches!(
        id,
        CASE | WORD | REGEX | ESCAPES | SCOPE | WRAP | CAPITALS | DOT | ZEROS
    )
}
fn hint(id: usize) -> &'static str {
    match id {
        NEXT => "Enter",
        BACK => "Previous match  (Shift+Enter)",
        ONE => "Replace this one and go to the next  (Enter in the second field)",
        ALL => "Ctrl+Enter",
        TABS => "Replace in all open tabs. You see how many first",
        SELECT => "Select all matches, to type in all places at once  (Alt+Enter)",
        MARK => "Mark all matches until you clear the marks",
        CASE => "Alt+C",
        WORD => "Alt+W",
        REGEX => "Alt+R",
        ESCAPES => "\\n finds a line break and \\t a tab  (Alt+X)",
        SCOPE => "Alt+I",
        CAPITALS => "one, One and ONE become two, Two and TWO  (Alt+K)",
        DOT => "For regular expressions",
        ZEROS => "Give all numbers the same length",
        MORE => "More",
        EXCHANGE => "Swap both texts",
        EARLIER => "Earlier searches  (Up)",
        84 => "Earlier replacements  (Up)",
        CLOSE => "Close  (Esc)",
        _ => "",
    }
}
/// A text for a menu or a message, in one line and not too long.
fn short(text: &str) -> String {
    let shown = |c: char| match c {
        '\n' => '\u{21b5}',
        '\t' => '\u{2192}',
        c => c,
    };
    let mut s: String = text
        .chars()
        .filter(|&c| c != '\r')
        .take(48)
        .map(shown)
        .collect();
    if text.chars().nth(48).is_some() {
        s.push('\u{2026}')
    }
    s
}
/// Wait until the earlier texts are written down.
pub fn stored() {
    if let Some(t) = SAVING.take() {
        let _ = t.join();
    }
}
/// Delete the earlier texts that were written down.
pub fn forget() {
    stored();
    let _ = fs::remove_file(prefs::folder().join("searches.txt"));
}
pub fn window() -> HWND {
    LOOK.with(|l| l.borrow().window)
}
/// Give the popup its corners and an edge in the colours of the theme. Windows waits for
/// the screen to do that, so it isn't part of the painting.
pub unsafe fn frame() {
    let h = window();
    if !h.is_null() {
        let square = !sheet::soften(h, false);
        LOOK.with(|l| l.borrow_mut().square = square)
    }
}
fn redraw() {
    unsafe {
        InvalidateRect(window(), null(), 0);
    }
}
/// Show a message in the popup, or in the status bar when it's closed.
pub fn say(s: impl Into<String>) {
    let s = locale::text(&s.into());
    let open = LOOK.with(|l| {
        let mut l = l.borrow_mut();
        l.say.clone_from(&s);
        l.mode != 0
    });
    if open {
        redraw()
    } else if !s.is_empty() {
        prefs::note(s)
    }
}
/// The part of the screen around this place that windows can use.
unsafe fn screen(r: &RECT) -> RECT {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as _;
    GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut info);
    info.rcWork
}
/// Keep the popup next to the main window, and always on the screen.
pub unsafe fn follow(main: HWND) {
    let (h, spot) = LOOK.with(|l| {
        let l = l.borrow();
        (l.window, l.spot)
    });
    if h.is_null() || IsIconic(main) != 0 {
        return;
    }
    let (mut r, mut own): (RECT, RECT) = zeroed();
    GetWindowRect(main, &mut r);
    GetWindowRect(h, &mut own);
    let (width, height) = (own.right - own.left, own.bottom - own.top);
    let (map, dock) = UI.with(|u| {
        let s = &u.borrow().skin;
        (s.map + s.dock[1], s.dock[2])
    });
    let (right, top) = spot.unwrap_or((map + px(28), dock + px(chrome::TOP + 10)));
    let (x, y) = (r.right - right - width, r.top + top);
    // It may be on another monitor than the main window.
    let area = screen(&RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    });
    let x = x.min(area.right - width).max(area.left);
    let y = y.min(area.bottom - height).max(area.top);
    let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE;
    SetWindowPos(h, null_mut(), x, y, 0, 0, flags);
}
/// Remember where the popup is now.
unsafe fn settle(h: HWND) {
    let (mut r, mut own): (RECT, RECT) = zeroed();
    GetWindowRect(GetWindow(h, GW_OWNER), &mut r);
    GetWindowRect(h, &mut own);
    LOOK.with(|l| l.borrow_mut().spot = Some((r.right - own.right, own.top - r.top)));
}
/// Move the popup up or down when it covers this part of the screen.
unsafe fn uncover(spot: RECT) {
    let h = window();
    let (mut own, mut both): (RECT, RECT) = zeroed();
    GetWindowRect(h, &mut own);
    if IntersectRect(&mut both, &own, &spot) == 0 {
        return;
    }
    let (mut r, main) = (zeroed::<RECT>(), GetWindow(h, GW_OWNER));
    GetWindowRect(main, &mut r);
    let height = own.bottom - own.top;
    let (below, above) = (spot.bottom + px(24), spot.top - px(24) - height);
    // Stay inside the main window if there's room.
    let y = if below + height < r.bottom || above < r.top && below + height <= screen(&own).bottom {
        below
    } else {
        above
    };
    LOOK.with(|l| l.borrow_mut().spot = Some((r.right - own.right, y - r.top)));
    follow(main)
}
fn inside(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}
fn hit(x: i32, y: i32) -> usize {
    LOOK.with(|l| {
        let l = l.borrow();
        let found = l.buttons.iter().find(|b| inside(&b.1, x, y));
        found.map_or(0, |b| b.0)
    })
}
/// The field with this place in its box, for a click next to its text.
fn field_at(x: i32, y: i32) -> Option<HWND> {
    LOOK.with(|l| {
        let l = l.borrow();
        let found = l.boxes.iter().find(|b| inside(&b.0, x, y));
        found.map(|b| b.1)
    })
}
unsafe fn hover(h: HWND, id: usize) {
    if HOT.replace(id) != id {
        chrome::hide_tip();
        if id != 0 {
            SetTimer(h, 6, 500, None);
        }
        redraw()
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, a: usize, l: isize) -> isize {
    let main = GetWindow(h, GW_OWNER);
    let (x, y) = (l as i16 as i32, (l >> 16) as i16 as i32);
    match m {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = zeroed();
            let target = BeginPaint(h, &mut ps);
            let (width, height) = size(h);
            let dc = CreateCompatibleDC(target);
            let bmp = CreateCompatibleBitmap(target, width.max(1), height.max(1));
            let old = SelectObject(dc, bmp);
            UI.with(|u| LOOK.with(|l| paint(dc, &u.borrow(), &l.borrow(), width, height)));
            BitBlt(target, 0, 0, width, height, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            EndPaint(h, &ps);
        }
        WM_CTLCOLOREDIT | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR => return send(main, m, a, l),
        WM_COMMAND => match (a >> 16) as u32 {
            EN_CHANGE => {
                PostMessageW(main, CMD, 44, (a & 0xffff) as isize - 70);
            }
            EN_SETFOCUS | EN_KILLFOCUS => {
                LOOK.with(|v| v.borrow_mut().last = l as _);
                redraw()
            }
            _ => {}
        },
        WM_SETFOCUS => {
            SetFocus(LOOK.with(|v| v.borrow().last));
        }
        // Drag the popup by any empty part.
        WM_NCHITTEST => {
            let mut at = POINT { x, y };
            ScreenToClient(h, &mut at);
            let free = hit(at.x, at.y) == 0 && field_at(at.x, at.y).is_none();
            return if free { HTCAPTION } else { HTCLIENT } as _;
        }
        WM_EXITSIZEMOVE => settle(h),
        WM_MOUSEMOVE => {
            chrome::track(h);
            hover(h, hit(x, y))
        }
        0x02a3 => hover(h, 0),
        WM_TIMER if a == 6 => {
            KillTimer(h, 6);
            let id = HOT.get();
            let r = LOOK.with(|v| v.borrow().buttons.iter().find(|b| b.0 == id).map(|b| b.1));
            if let (Some(r), 0) = (r, PRESS.get()) {
                chrome::show_tip(h, &locale::text(hint(id)), r)
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            chrome::hide_tip();
            match (hit(x, y), field_at(x, y)) {
                (0, Some(field)) => {
                    SetFocus(field);
                }
                (id, _) => {
                    PRESS.set(id);
                    SetCapture(h);
                    redraw()
                }
            }
        }
        WM_LBUTTONUP => {
            let id = PRESS.get();
            ReleaseCapture();
            if id != 0 && id == hit(x, y) {
                PostMessageW(main, CMD, id, 0);
            }
        }
        WM_CAPTURECHANGED => {
            PRESS.set(0);
            redraw()
        }
        WM_CLOSE => {
            PostMessageW(main, CMD, CLOSE, 0);
        }
        _ => return DefWindowProcW(h, m, a, l),
    }
    0
}
unsafe fn paint(dc: HDC, u: &Ui, b: &Look, width: i32, height: i32) {
    let p = px;
    let c = chrome::colors(u.dark);
    let s = &u.skin;
    let red = if u.dark { 0xf58a98 } else { 0xc42b47 };
    let foot = height - p(FOOT);
    rect(dc, 0, 0, width, foot, c.sheet);
    rect(dc, 0, p(HEAD) - p(1), width, p(HEAD), c.line);
    rect(dc, 0, foot, width, height, c.pane);
    rect(dc, 0, foot, width, foot + p(1), c.line);
    SetBkMode(dc, TRANSPARENT as _);
    let word = |f, s: &str, r: &RECT, ink, middle| {
        chrome::text(dc, f, s, r.left, r.top, r.right, r.bottom, ink, middle)
    };
    for (r, text) in &b.labels {
        let title = r.top == 0;
        word(
            if title { s.strong } else { u.font },
            text,
            r,
            if title { c.ink } else { c.sub },
            false,
        );
    }
    for (i, (r, field)) in b.boxes.iter().enumerate() {
        let edge = match i {
            0 if b.bad => red,
            _ if GetFocus() == *field => c.accent,
            _ => c.line,
        };
        chrome::round(dc, r.left, r.top, r.right, r.bottom, p(4), c.rail, edge);
        if i == 0 && !b.count.is_empty() {
            let mut r = *r;
            r.right -= p(26);
            r.left = r.right - chrome::extent(dc, s.small, &b.count);
            word(
                s.small,
                &b.count,
                &r,
                if b.bad { red } else { c.sub },
                false,
            );
        }
    }
    let say = RECT {
        left: p(PAD),
        top: foot - p(SAY),
        right: width - p(PAD),
        bottom: foot - p(4),
    };
    word(u.font, &b.say, &say, c.sub, false);
    for (id, r) in &b.buttons {
        let id = *id;
        let hot = HOT.get() == id && (PRESS.get() == 0 || PRESS.get() == id);
        let on = b.on.contains(&id);
        let (mx, my) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        if option(id) {
            // This one only means something in a pattern.
            let off = id == DOT && !b.on.contains(&REGEX);
            let n = p(14);
            let top = my - n / 2;
            let (fill, edge) = match (on && !off, hot) {
                (true, _) => (c.purple, c.purple),
                (_, true) => (c.rail, c.accent),
                _ => (c.rail, chrome::blend(c.line, c.sub, 70)),
            };
            chrome::round(dc, r.left, top, r.left + n, top + n, p(3), fill, edge);
            if on && !off {
                chrome::glyph(dc, s.mini, 0xe73e, r.left + n / 2, my, 0xffffff);
            }
            let mut r = *r;
            r.left += p(21);
            let ink = if off {
                chrome::blend(c.sheet, c.sub, 120)
            } else {
                c.ink
            };
            word(u.font, label(b.mode, id), &r, ink, false);
            continue;
        }
        if matches!(id, FIND | REPLACE | FILES) {
            let own = b.mode == id;
            let ink = if own || hot { c.ink } else { c.sub };
            word(u.font, label(b.mode, id), r, ink, true);
            if own {
                let (from, to) = (r.left + p(8), r.right - p(8));
                rect(dc, from, p(HEAD) - p(2), to, p(HEAD), c.accent);
            }
            continue;
        }
        let icon = match id {
            BACK => 0xe70e,
            CLOSE => 0xe711,
            MORE => 0xe712,
            EXCHANGE => 0xe8cb,
            EARLIER | 84 => 0xe70d,
            _ => 0,
        };
        let flat = matches!(id, CLOSE | EXCHANGE | EARLIER | 84);
        let (mut fill, mut edge, mut ink) = match id {
            NEXT => (c.purple, c.purple, 0xffffff),
            EARLIER | 84 => (c.rail, c.rail, c.sub),
            _ if flat => (c.sheet, c.sheet, c.sub),
            _ => (c.rail, c.line, c.ink),
        };
        if hot {
            let light = if u.dark || id == NEXT { 0xffffff } else { 0 };
            fill = chrome::blend(fill, light, if PRESS.get() == id { 34 } else { 18 });
            edge = if flat || id == NEXT { fill } else { edge };
            if flat {
                ink = c.ink
            }
        }
        chrome::round(dc, r.left, r.top, r.right, r.bottom, p(4), fill, edge);
        if icon == 0 {
            let mut r = *r;
            r.bottom -= p(1);
            word(u.font, label(b.mode, id), &r, ink, true);
        } else {
            let large = matches!(id, EXCHANGE | MORE);
            chrome::glyph(dc, if large { s.glyph } else { s.mini }, icon, mx, my, ink)
        }
    }
    if b.square {
        let line = CreateSolidBrush(rgb(c.line));
        let all = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        FrameRect(dc, &all, line);
        DeleteObject(line);
    }
}
/// Room for the number of matches in the first field.
const COUNT: i32 = 92;

impl Prompt {
    /// Whether this is one of the text fields.
    pub fn holds(&self, h: HWND) -> bool {
        self.fields.contains(&h)
    }
    pub fn new() -> Self {
        Self {
            on: vec![WRAP],
            ..Default::default()
        }
    }
    pub fn has(&self, id: usize) -> bool {
        self.on.contains(&id)
    }
    fn switch(&mut self, id: usize, on: bool) {
        self.on.retain(|&v| v != id);
        if on {
            self.on.push(id)
        }
        LOOK.with(|l| l.borrow_mut().on.clone_from(&self.on));
        redraw()
    }
    pub unsafe fn typed(&self, field: usize) -> String {
        value(self.fields[field])
    }
    unsafe fn focus(&self, field: usize) {
        SetFocus(self.fields[field]);
        send(self.fields[field], 0xb1, 0, -1);
    }
    fn add(&mut self, field: usize, text: &str) {
        let list = &mut self.earlier[field];
        if text.is_empty() || list.first().is_some_and(|t| t == text) {
            return;
        }
        list.retain(|t| t != text);
        list.insert(0, text.into());
        list.truncate(KEPT);
        self.unsaved = true
    }
    /// Earlier texts are only written down if tabs are remembered as well. The window
    /// doesn't wait for it, because a disk can be slow.
    fn store(&mut self) {
        if !take(&mut self.unsaved) || !prefs::get().remember {
            return;
        }
        let all = self.earlier.iter().zip(["find", "replace"]);
        let lines = all.flat_map(|(v, name)| v.iter().map(move |t| format!("{name}\t{t}\n")));
        let text = lines.collect::<String>();
        let before = SAVING.take();
        let write = move || {
            before.map(std::thread::JoinHandle::join);
            prefs::write("searches.txt", &text);
        };
        let thread = std::thread::Builder::new().stack_size(64 << 10);
        SAVING.set(thread.spawn(write).ok())
    }
}
impl App {
    /// Make the window when it's needed for the first time.
    unsafe fn make_prompt(&mut self) {
        if !window().is_null() {
            return;
        }
        let class = w("SwiftPadPrompt");
        let mut wc: WNDCLASSW = zeroed();
        wc.style = CS_DROPSHADOW;
        wc.lpszClassName = class.as_ptr();
        wc.hInstance = GetModuleHandleW(null());
        wc.lpfnWndProc = Some(proc);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            1,
            1,
            self.h,
            null_mut(),
            wc.hInstance,
            null(),
        );
        for (i, text) in ["", "", "1", "1"].iter().enumerate() {
            let field = child(h, "EDIT", text, ES_AUTOHSCROLL as u32, 70 + i);
            send(field, 0xd3, 3, (px(2) | (px(2) << 16)) as _);
            menus::field(field);
            self.prompt.fields[i] = field;
        }
        LOOK.with(|l| l.borrow_mut().window = h);
        frame();
        let file = prefs::folder().join("searches.txt");
        for line in fs::read_to_string(file).unwrap_or_default().lines() {
            if let Some((name, text)) = line.split_once('\t') {
                self.prompt.earlier[(name == "replace") as usize].push(text.into())
            }
        }
    }
    /// New fonts for another display scale.
    pub unsafe fn rescale_prompt(&self, font: usize) {
        if window().is_null() {
            return;
        }
        for field in self.prompt.fields {
            send(field, WM_SETFONT, font, 0);
            send(field, 0xd3, 3, (px(2) | (px(2) << 16)) as _);
        }
        LOOK.with(|l| l.borrow_mut().spot = None);
        self.layout_prompt()
    }
    /// Give everything in the popup its place, and the popup its size.
    unsafe fn layout_prompt(&self) {
        let mode = self.prompt.mode;
        let (fields, left, right, title): Parts = match mode {
            FIND => (&[(0, "Find")], &[SELECT, MARK, MORE], &[BACK, NEXT], ""),
            REPLACE => (
                &[(0, "Find"), (1, "Replace")],
                &[ONE, ALL, TABS, MORE],
                &[BACK, NEXT],
                "",
            ),
            FILES => (&[(0, "Find"), (1, "Replace")], &[ALL], &[NEXT], ""),
            LINE => (&[(0, "Line")], &[], &[NEXT], "Go to line"),
            PAGES => (&[(0, "Page")], &[], &[NEXT], "Jump to page"),
            FILTER => (&[(0, "Name")], &[], &[NEXT], "Filter files"),
            RENAME => (&[(0, "Name")], &[], &[NEXT], "Rename tab"),
            COLUMN => (
                &[(0, "Text"), (2, "Numbers"), (3, "step")],
                &[],
                &[ALL, NEXT],
                "Insert in a column",
            ),
            _ => return,
        };
        let options: &[[usize; 2]] = match mode {
            FIND => &[[CASE, SCOPE], [WORD, WRAP], [REGEX, ESCAPES], [DOT, 0]],
            REPLACE => &[
                [CASE, SCOPE],
                [WORD, WRAP],
                [REGEX, ESCAPES],
                [DOT, CAPITALS],
            ],
            FILES => &[[CASE, REGEX], [WORD, ESCAPES], [CAPITALS, 0]],
            _ => &[],
        };
        let area = |x, y, width, height| RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        let (font, strong) = UI.with(|u| (u.borrow().font, u.borrow().skin.strong));
        let dc = GetDC(null_mut());
        let title = locale::word(title);
        let long = |id| px(30).max(chrome::extent(dc, font, label(mode, id)) + px(24));
        // Some languages need more room than English does.
        let pad = px(PAD);
        let name = |i: usize| chrome::extent(dc, font, locale::word(fields[i].1)) + px(8);
        let first = (0..fields.len()).filter(|&i| fields[i].0 < 3).map(name);
        let start = pad + first.fold(px(60), i32::max);
        let step = if mode == COLUMN {
            (name(2) + px(8)).max(px(38))
        } else {
            0
        };
        let both = left.iter().chain(right);
        let row: i32 = both.map(|&id| long(id) + px(6)).sum();
        let mut wide = (row + pad * 2).max(px(match mode {
            FIND | REPLACE | FILES => 440,
            COLUMN => 380,
            _ => 320,
        }));
        if mode == COLUMN {
            let zeros = chrome::extent(dc, font, label(mode, ZEROS)) + px(26);
            wide = wide.max(start + px(70 * 2 + 14) + step + zeros + pad);
        }
        for id in options.iter().flatten().filter(|&&id| id != 0) {
            let half = chrome::extent(dc, font, label(mode, *id)) + px(26);
            wide = wide.max(start + pad + half * 2);
        }
        let (mut boxes, mut labels, mut buttons) = (vec![], vec![], vec![]);
        let mut x = px(6);
        if searches(mode) {
            for id in [FIND, REPLACE, FILES] {
                let n = chrome::extent(dc, font, label(mode, id)) + px(16);
                buttons.push((id, area(x, 0, n, px(HEAD))));
                x += n;
            }
        } else {
            let n = chrome::extent(dc, strong, title);
            labels.push((area(pad, 0, n + px(4), px(HEAD)), title));
        }
        buttons.push((CLOSE, area(wide - px(34), px(6), px(26), px(26))));
        let mut y = px(HEAD + 12);
        // Two texts have a button to swap them next to them.
        let twin = fields.iter().any(|f| f.0 == 1);
        let end = wide - pad - if twin { px(32) } else { 0 };
        if twin {
            let top = y + px((FIELD * 2 - 6 - 28) / 2);
            buttons.push((EXCHANGE, area(wide - pad - px(26), top, px(26), px(28))));
        }
        let high = px(FIELD - 6);
        for &(i, name) in fields {
            let mut spot = area(start, y, end - start, high);
            let mut from = pad;
            if i > 1 {
                spot = area(start + (px(70) + step) * (i as i32 - 2), y, px(70), high);
                from = if i == 2 {
                    pad
                } else {
                    spot.left - step + px(8)
                };
            }
            labels.push((area(from, y, spot.left - from, high), locale::word(name)));
            let mut inner = spot.right - spot.left - px(12);
            if i < 2 && searches(mode) {
                let r = area(spot.right - px(23), y + px(2), px(21), high - px(4));
                buttons.push((EARLIER + i, r));
                inner -= px(17);
            }
            if i == 0 && matches!(mode, FIND | REPLACE) {
                inner -= px(COUNT)
            }
            MoveWindow(
                self.prompt.fields[i],
                spot.left + px(6),
                y + px(5),
                inner.max(1),
                px(17),
                1,
            );
            boxes.push((spot, self.prompt.fields[i]));
            if i == 3 {
                buttons.push((
                    ZEROS,
                    area(
                        spot.right + px(14),
                        y,
                        wide - pad - spot.right - px(14),
                        high,
                    ),
                ));
            }
            // The step is next to the number.
            if i != 2 {
                y += px(FIELD);
            }
        }
        let half = (wide - pad - start) / 2;
        for row in options {
            for (id, x) in row.iter().zip([start, start + half]) {
                if *id != 0 {
                    buttons.push((*id, area(x, y, half, px(OPTION))));
                }
            }
            y += px(OPTION);
        }
        if searches(mode) || mode == COLUMN {
            y += px(SAY)
        }
        y += px(6);
        let (mut from, mut to) = (pad, wide - pad);
        for &id in left {
            buttons.push((id, area(from, y + px(10), long(id), px(28))));
            from += long(id) + px(6);
        }
        for &id in right.iter().rev() {
            to -= long(id);
            buttons.push((id, area(to, y + px(10), long(id), px(28))));
            to -= px(6);
        }
        ReleaseDC(null_mut(), dc);
        for (i, h) in self.prompt.fields.iter().enumerate() {
            let shown = fields.iter().any(|f| f.0 == i);
            ShowWindow(*h, if shown { SW_SHOWNA } else { SW_HIDE });
        }
        LOOK.with(|l| {
            let l = &mut *l.borrow_mut();
            (l.mode, l.boxes, l.labels, l.buttons) = (mode, boxes, labels, buttons);
            l.on.clone_from(&self.prompt.on);
        });
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE;
        SetWindowPos(window(), null_mut(), 0, 0, wide, y + px(FOOT), flags);
        follow(self.h);
        redraw()
    }
    unsafe fn open_prompt(&mut self, id: usize) {
        let id = if id == IN_FILES { FILES } else { id };
        if id == PAGES && self.d().page.is_none() {
            return;
        }
        if id == RENAME && self.d().path.is_some() {
            return prefs::note("Only tabs without a file can be renamed");
        }
        if self.prompt.mode != 0 && !searches(self.prompt.mode) {
            self.close_prompt();
        }
        if matches!(id, FILTER | FILES) {
            if self.root.is_none() {
                self.command(14, 0);
                if self.root.is_none() {
                    return;
                }
            }
            let side = chrome::panel_width();
            UI.with(|u| u.borrow_mut().side = side);
            self.layout()
        }
        self.make_prompt();
        if searches(id) {
            let d = self.d();
            let (a, b) = d.range();
            let lines = d.s(2166, a, 0) != d.s(2166, b, 0);
            if !searches(self.prompt.mode) {
                self.search_within(lines && id != FILES);
            }
            // What the popup found itself doesn't change what it looks for.
            if a != b && b - a < 4096 && !lines && self.prompt.hit != Some((a, b)) {
                self.seed(a, b);
            }
        } else {
            self.prompt.find = self.prompt.typed(0);
            let name = self.d().title.clone().filter(|_| id == RENAME);
            title(self.prompt.fields[0], &name.unwrap_or_default());
            self.prompt.tab = self.d().h as usize;
        }
        self.prompt.mode = id;
        self.layout_prompt();
        say(match (id, &self.root) {
            (COLUMN, _) => "Select lines first, or it goes from the caret down".into(),
            (FILES, Some(root)) => locale::fill("In {}", &[&root.display().to_string()]),
            _ => String::new(),
        });
        ShowWindow(window(), SW_SHOW);
        self.prompt.focus(0);
    }
    /// Give the tab the name that was typed. It doesn't need to be saved for that.
    unsafe fn rename(&mut self) {
        let typed = self.prompt.typed(0);
        let name: String = typed.chars().filter(|c| !c.is_control()).collect();
        let name: String = name.trim().chars().take(100).collect();
        if name.is_empty() {
            return say("Type a name first");
        }
        // Another tab can be in front by now.
        let same = |d: &&mut Doc| d.h as usize == self.prompt.tab && d.path.is_none();
        let taken = |d: &Doc| {
            let other = d.h as usize != self.prompt.tab && d.path.is_none();
            other && d.title.as_ref() == Some(&name)
        };
        if self.docs.iter().any(taken) {
            return say("Another tab has this name");
        }
        if let Some(d) = self.docs.iter_mut().find(same) {
            d.title = Some(name);
            session::arm(self.h)
        }
        self.close_prompt()
    }
    /// Look for the text between two positions from now on.
    unsafe fn seed(&mut self, a: usize, b: usize) {
        let mut text = String::from_utf8_lossy(&self.d().slice(a, b)).into_owned();
        if self.prompt.has(REGEX) {
            text = pattern::escape(&text)
        } else if self.prompt.has(ESCAPES) {
            text = text.replace('\\', "\\\\")
        }
        title(self.prompt.fields[0], &text)
    }
    pub unsafe fn close_prompt(&mut self) {
        if self.prompt.mode == FILTER {
            title(self.prompt.fields[0], "");
            self.filter();
        }
        if self.prompt.mode != 0 && !searches(self.prompt.mode) {
            title(self.prompt.fields[0], &self.prompt.find)
        }
        self.search_within(false);
        self.prompt.mode = 0;
        LOOK.with(|l| l.borrow_mut().mode = 0);
        self.sync_prompt();
        SetFocus(self.d().h);
        ShowWindow(window(), SW_HIDE);
    }
    /// Search only in the selected text, or everywhere again.
    unsafe fn search_within(&mut self, on: bool) {
        let d = self.d();
        let mut parts = vec![];
        if on {
            for i in 0..d.get(2570) {
                let (a, b) = (d.s(2585, i, 0) as usize, d.s(2587, i, 0) as usize);
                if a < b {
                    parts.push((a, b))
                }
            }
            if parts.is_empty() {
                say("Select some text first, then search in it");
                return;
            }
        } else if !self.prompt.has(SCOPE) {
            return;
        }
        self.d().set_scope(&parts);
        self.prompt.switch(SCOPE, on);
    }
    /// What to look for. Patterns are faster when nothing is going to be replaced.
    unsafe fn query(&self, edits: bool) -> Query {
        let b = &self.prompt;
        Query {
            find: b.typed(0),
            case: b.has(CASE),
            word: b.has(WORD),
            regex: b.has(REGEX),
            escapes: b.has(ESCAPES),
            dot: b.has(DOT),
            replace: edits,
        }
    }
    /// The same, ready to search and to replace. When something is missing or wrong, it
    /// says what.
    pub unsafe fn wanted(&mut self, edits: bool) -> Option<(Query, Finder, Template)> {
        let query = self.query(edits);
        if query.find.is_empty() {
            say("Type the text to find first");
            return None;
        }
        let all = Finder::new(&query).and_then(|finder| {
            let with = if edits {
                self.prompt.typed(1)
            } else {
                "".into()
            };
            let mut with = query.template(&finder, &with)?;
            with.capitals = self.prompt.has(CAPITALS);
            Ok((finder, with))
        });
        match all {
            Ok((finder, with)) => {
                self.prompt.add(0, &query.find);
                Some((query, finder, with))
            }
            Err(e) => {
                say(e);
                None
            }
        }
    }
    /// Where to search: everywhere, or in the parts that were selected.
    pub unsafe fn parts(&self) -> Vec<(usize, usize)> {
        if self.prompt.has(SCOPE) {
            self.d().scope()
        } else {
            vec![(0, self.d().get(2006))]
        }
    }
    /// The next match, and whether the search had to go on from the other end for it.
    unsafe fn seek(&self, q: &Finder, from: usize, back: bool) -> (Next, bool) {
        let d = self.d();
        let mut parts = self.parts();
        if back {
            parts.reverse()
        }
        for round in [false, true] {
            if round && !self.prompt.has(WRAP) {
                break;
            }
            for &(a, b) in &parts {
                let (at, to) = match (back, round) {
                    (false, false) => (a.max(from), b),
                    (true, false) => (b.min(from), a),
                    (false, true) => (a, b),
                    (true, true) => (b, a),
                };
                if back == (at < to) && at != to {
                    continue;
                }
                let next = d.next(q, at, to, back, (!round).then_some(from));
                if next != Next::None {
                    return (next, round);
                }
            }
        }
        (Next::None, false)
    }
    unsafe fn show(&mut self, a: usize, b: usize) {
        let d = self.d();
        d.s(2160, a, b as _);
        d.get(2169);
        let place = |p| POINT {
            x: d.s(2164, 0, p as _) as i32,
            y: d.s(2165, 0, p as _) as i32,
        };
        let (mut from, mut to) = (place(a), place(b));
        ClientToScreen(d.h, &mut from);
        ClientToScreen(d.h, &mut to);
        if self.prompt.mode != 0 {
            uncover(RECT {
                left: from.x,
                top: from.y,
                right: to.x.max(from.x + px(8)),
                bottom: from.y + d.s(2279, 0, 0) as i32,
            })
        }
        self.prompt.hit = Some((a, b));
    }
    /// Go to the next or the previous match.
    unsafe fn go(&mut self, back: bool) {
        let Some((query, q, with)) = self.wanted(self.prompt.mode == REPLACE) else {
            return;
        };
        let (a, b) = self.d().range();
        let (next, round) = self.seek(&q, if back { a } else { b }, back);
        match next {
            Next::Hit(a, b) => {
                self.show(a, b);
                self.prompt.anchor = a;
                say(match (round, back) {
                    (true, false) => "Went on from the top",
                    (true, true) => "Went on from the end",
                    _ => "",
                });
                if !round && self.prompt.mode == REPLACE {
                    self.preview(&q, &with)
                }
            }
            Next::None => say(self.nothing(&query)),
            Next::TooLong => say(SIMPLER),
        }
    }
    fn nothing(&self, query: &Query) -> String {
        let form = if self.prompt.has(SCOPE) {
            "No match for \u{201c}{}\u{201d} in the selected text"
        } else if !query.regex
            && !query.escapes
            && ["\\n", "\\t"].iter().any(|v| query.find.contains(v))
        {
            "No match for \u{201c}{}\u{201d}. Tick \u{201c}Use \\n and \\t\u{201d} to find line breaks and tabs"
        } else {
            "No match for \u{201c}{}\u{201d}"
        };
        locale::fill(form, &[&short(&query.find)])
    }
    /// Say what this match turns into, when that isn't simply the typed text.
    unsafe fn preview(&self, q: &Finder, with: &Template) {
        let d = self.d();
        let (a, b) = d.range();
        if with.fixed().is_some() || b - a > 10_000 {
            return;
        }
        if let Some(new) = d.new_text(q, with, (a, b)) {
            let old = String::from_utf8_lossy(&d.slice(a, b)).into_owned();
            say(locale::fill(
                "\u{201c}{}\u{201d} becomes \u{201c}{}\u{201d}",
                &[&short(&old), &short(&new)],
            ))
        }
    }
    unsafe fn writable(&self) -> bool {
        let ok = self.d().get(2140) == 0;
        if !ok {
            say("This text can't be changed here")
        }
        ok
    }
    /// Replace the selected match and go on to the next.
    unsafe fn replace_one(&mut self) {
        let Some((_, q, with)) = self.wanted(true).filter(|_| self.writable()) else {
            return;
        };
        let typed = self.prompt.typed(1);
        self.prompt.add(1, &typed);
        let d = self.d();
        let (a, b) = d.range();
        let inside = self.parts().iter().any(|p| p.0 <= a && b <= p.1);
        if let Some(new) = d.new_text(&q, &with, (a, b)).filter(|_| inside) {
            d.replace_in(a, b, &new, self.prompt.has(SCOPE));
            let end = a + new.len();
            d.s(2160, end, end as _);
        }
        self.go(false)
    }
    unsafe fn replace_all(&mut self) {
        let Some((query, q, with)) = self.wanted(true).filter(|_| self.writable()) else {
            return;
        };
        let typed = self.prompt.typed(1);
        self.prompt.add(1, &typed);
        say(match self.d().replace_all(&q, &with, &self.parts()) {
            None => SIMPLER.into(),
            Some(0) => self.nothing(&query),
            Some(n) if self.d().page.is_some() => plural(n, "replacement") + " on this page",
            Some(n) => plural(n, "replacement"),
        });
    }
    /// Replace in every open tab that can be changed, after asking.
    unsafe fn replace_in_tabs(&mut self) {
        let Some((query, q, with)) = self.wanted(true) else {
            return;
        };
        let (mut total, mut names, mut tabs) = (0, vec![], vec![]);
        for (i, d) in self.docs.iter().enumerate() {
            if d.page.is_some() || d.get(2140) != 0 {
                continue;
            }
            let mut n = 0;
            let done = d.each(&q, 0, d.get(2006), &mut |_| {
                n += 1;
                true
            });
            if !done {
                return say(SIMPLER);
            }
            if n > 0 {
                total += n;
                let name = d.name();
                names.push(format!("{}:  {}", name.trim_start_matches("● "), group(n)));
                tabs.push(i)
            }
        }
        if tabs.is_empty() {
            return say("No match in any open tab");
        }
        let typed = self.prompt.typed(1);
        let head = format!(
            "Replace {} in {}?",
            plural(total, "match"),
            plural(tabs.len(), "tab")
        );
        let text = format!(
            "{}\n\n{}\n\nYou can undo this in each tab.",
            crate::replace::change_text(&query.find, &typed),
            crate::replace::sample(&names)
        );
        if !sheet::confirm(self.h, Tone::Ask, &head, &text, "Replace all", "Cancel") {
            return say("Nothing was changed");
        }
        self.prompt.add(1, &typed);
        for &i in &tabs {
            let d = &self.docs[i];
            d.replace_all(&q, &with, &[(0, d.get(2006))]);
        }
        say(format!(
            "{} in {}",
            plural(total, "replacement"),
            plural(tabs.len(), "tab")
        ));
    }
    /// Visit every match in the tab for one of the commands below.
    unsafe fn every(&mut self, f: &mut dyn FnMut(&Doc, usize, usize) -> bool) -> Option<usize> {
        let (query, q, _) = self.wanted(false)?;
        let d = self.d();
        let mut n = 0;
        for (a, b) in self.parts() {
            let done = d.each(&q, a, b, &mut |m| {
                n += 1;
                f(d, m.a, m.b)
            });
            if !done {
                say(SIMPLER);
                return None;
            }
        }
        if n == 0 {
            say(self.nothing(&query));
        }
        (n > 0).then_some(n)
    }
    /// Select all matches, to type in all of these places at once.
    unsafe fn select_all(&mut self) {
        const MOST: usize = 10_000;
        let mut all = vec![];
        let found = self.every(&mut |_, a, b| {
            all.push((a, b));
            all.len() < MOST
        });
        if found.is_none() {
            return;
        }
        let d = self.d();
        for (i, &(a, b)) in all.iter().enumerate() {
            d.s(if i == 0 { 2572 } else { 2573 }, b, a as _);
        }
        d.s(2574, 0, 0);
        d.get(2169);
        SetFocus(d.h);
        say(if all.len() == MOST {
            "Selected the first 10,000 matches".into()
        } else {
            format!("Selected {}", plural(all.len(), "match"))
        });
    }
    unsafe fn bookmark_all(&mut self) {
        let mut last = usize::MAX;
        let mut lines = 0;
        self.every(&mut |d, a, _| {
            let line = d.s(2166, a, 0) as usize;
            if line != last {
                d.s(2043, line, edit::BOOKMARK as _);
                (last, lines) = (line, lines + 1);
            }
            true
        });
        if lines > 0 {
            say(format!(
                "Bookmarked {}. The Search menu can copy or remove them",
                plural(lines, "line")
            ))
        }
    }
    /// The finder of the popup while it is open.
    pub unsafe fn searched(&self) -> Option<Finder> {
        let query = self.query(self.prompt.mode == REPLACE);
        let open = matches!(self.prompt.mode, FIND | REPLACE) && !query.find.is_empty();
        open.then(|| Finder::new(&query).ok()).flatten()
    }
    /// Look for the word at the caret.
    pub unsafe fn find_word(&mut self, back: bool) {
        if let Some((a, b)) = self.d().word() {
            self.d().s(2160, a, b as _);
            self.make_prompt();
            self.seed(a, b);
            self.go(back);
        }
    }
    /// Commands of the popup. False for any other.
    pub unsafe fn prompt_command(&mut self, id: usize, arg: isize) -> bool {
        let known = self.obey(id, arg);
        self.prompt.store();
        known
    }
    unsafe fn obey(&mut self, id: usize, arg: isize) -> bool {
        let mode = self.prompt.mode;
        match id {
            FIND | REPLACE | LINE | FILTER | PAGES | FILES | COLUMN | IN_FILES | RENAME => {
                self.open_prompt(id)
            }
            CLOSE => self.close_prompt(),
            20 | BACK | NEXT | ONE | ALL => match mode {
                FILES if id == ALL => self.survey(),
                COLUMN if id > 60 => self.column(id == ALL),
                COLUMN => {}
                FILES if id > 60 => self.scan(),
                FILTER => self.command(50, 0),
                RENAME => self.rename(),
                LINE | PAGES => {
                    if let Ok(n) = self.prompt.typed(0).trim().parse::<usize>() {
                        if mode == PAGES {
                            self.command(47, n as _)
                        } else {
                            self.d().s(2024, n.saturating_sub(1), 0);
                        }
                        self.close_prompt()
                    }
                }
                _ if self.prompt.typed(0).is_empty() => self.open_prompt(FIND),
                _ if id == ONE => self.replace_one(),
                _ if id == ALL => self.replace_all(),
                _ => self.go(id == BACK),
            },
            // Something was typed in the first field, or in the second.
            44 => match mode {
                FILTER => self.filter(),
                REPLACE if arg == 1 => self.again(),
                FIND | REPLACE => self.live(),
                _ => {}
            },
            CASE | WORD | REGEX | ESCAPES | DOT | WRAP | CAPITALS | ZEROS => {
                let on = !self.prompt.has(id);
                self.prompt.switch(id, on);
                if on && matches!(id, REGEX | ESCAPES) {
                    self.prompt.switch(REGEX + ESCAPES - id, false)
                }
                if matches!(mode, FIND | REPLACE) && !matches!(id, WRAP | CAPITALS) {
                    self.live()
                } else if mode == REPLACE {
                    self.again()
                }
            }
            SCOPE => {
                let on = !self.prompt.has(SCOPE);
                self.search_within(on);
                if on && self.prompt.has(SCOPE) {
                    self.live()
                }
            }
            EXCHANGE => {
                let texts = [self.prompt.typed(1), self.prompt.typed(0)];
                for (h, text) in self.prompt.fields.iter().zip(texts) {
                    title(*h, &text)
                }
            }
            MORE => self.more(),
            EARLIER | 84 => self.show_earlier(id - EARLIER),
            FORGET => {
                self.prompt.earlier = Default::default();
                forget();
            }
            // The count that is already shown.
            COUNT_ALL => match self.counted() {
                Some(n) => say(plural(n, "match")),
                None => return false,
            },
            TABS => self.replace_in_tabs(),
            SELECT => self.select_all(),
            LINES => self.bookmark_all(),
            _ if (PICK..PICK + 2 * KEPT).contains(&id) => {
                let (field, i) = ((id - PICK) / KEPT, (id - PICK) % KEPT);
                if let Some(text) = self.prompt.earlier[field].get(i) {
                    title(self.prompt.fields[field], text);
                    self.prompt.focus(field)
                }
            }
            _ => return false,
        }
        true
    }
    unsafe fn menu_under(&self, id: usize, items: &[(usize, &str)]) {
        let r = LOOK.with(|l| l.borrow().buttons.iter().find(|b| b.0 == id).map(|b| b.1));
        let mut at = r.map_or(POINT { x: 0, y: 0 }, |r| POINT {
            x: r.left,
            y: r.bottom + px(2),
        });
        ClientToScreen(window(), &mut at);
        chrome::context(self.h, items, Some(at));
    }
    unsafe fn more(&self) {
        let all = [
            (SELECT, "Select all matches\tAlt+Enter"),
            (MARK, "Mark all matches"),
            (332, "Clear marks"),
            (LINES, "Bookmark lines with a match"),
        ];
        self.menu_under(MORE, &all[if self.prompt.mode == FIND { 2 } else { 0 }..])
    }
    unsafe fn show_earlier(&self, field: usize) {
        let list = &self.prompt.earlier[field];
        let texts: Vec<_> = list.iter().map(|t| short(t).replace('&', "&&")).collect();
        let first = PICK + field * KEPT;
        let mut items: Vec<_> = texts
            .iter()
            .enumerate()
            .map(|(i, t)| (first + i, t.as_str()))
            .collect();
        if items.is_empty() {
            return say("Nothing here yet. Texts you search for show up here");
        }
        items.extend([(0, ""), (FORGET, "Clear both lists")]);
        self.menu_under(EARLIER + field, &items)
    }
    /// Keys in the fields of the popup, as the command they stand for. Some are done here
    /// and give 0.
    pub unsafe fn prompt_key(
        &mut self,
        k: usize,
        ctrl: bool,
        shift: bool,
        alt: bool,
    ) -> Option<usize> {
        let mode = self.prompt.mode;
        let at = self.prompt.fields.iter().position(|&f| f == GetFocus());
        let at = at.filter(|_| mode != 0 && !self.prompt.fields[0].is_null())?;
        let text = matches!(mode, FIND | REPLACE);
        Some(match k {
            65 if ctrl => {
                send(self.prompt.fields[at], 0xb1, 0, -1);
                0
            }
            13 if alt && text => SELECT,
            13 if ctrl && matches!(mode, REPLACE | FILES | COLUMN) => ALL,
            13 if ctrl || alt => return None,
            13 if shift && text => BACK,
            13 if mode == COLUMN && at > 0 => ALL,
            13 if mode == REPLACE && at == 1 => ONE,
            13 => NEXT,
            9 if !ctrl && matches!(mode, REPLACE | FILES | COLUMN) => {
                let order: &[usize] = if mode == COLUMN { &[0, 2, 3] } else { &[0, 1] };
                let n = order.len();
                let i = order.iter().position(|&f| f == at).unwrap_or(0);
                self.prompt
                    .focus(order[(i + if shift { n - 1 } else { 1 }) % n]);
                0
            }
            38 | 40 if !ctrl && !alt && searches(mode) => {
                let list = &self.prompt.earlier[at];
                let now = list.iter().position(|t| *t == self.prompt.typed(at));
                let next = match (now, k) {
                    (None, 38) => Some(0),
                    (Some(i), 38) => Some(i + 1),
                    (Some(i), _) => i.checked_sub(1),
                    _ => None,
                };
                if let Some(text) = next.and_then(|i| list.get(i)) {
                    title(self.prompt.fields[at], text);
                    self.prompt.focus(at)
                }
                0
            }
            _ if alt && !ctrl && searches(mode) => match k {
                67 => CASE,
                87 => WORD,
                82 => REGEX,
                88 => ESCAPES,
                73 if text => SCOPE,
                75 if mode != FIND => CAPITALS,
                _ => return None,
            },
            _ => return None,
        })
    }
    /// Show the first match from where the search began while the text is being typed.
    unsafe fn live(&mut self) {
        say("");
        let query = self.query(false);
        if query.find.is_empty() {
            return;
        }
        // Start at the caret, unless it is still where the last match put it.
        let range = self.d().range();
        if self.prompt.hit != Some(range) {
            self.prompt.anchor = range.0
        }
        let at = self.prompt.anchor;
        match Finder::new(&query) {
            Ok(q) => {
                // Large texts wait for the Enter key.
                if self.d().get(2006) > if q.across() { SLOW } else { AHEAD } {
                    return;
                }
                if let (Next::Hit(a, b), _) = self.seek_from_here(&q, at) {
                    self.show(a, b);
                    self.again()
                }
            }
            Err(e) => say(e),
        }
    }
    /// Like `seek`, but an empty match right here counts as well.
    unsafe fn seek_from_here(&self, q: &Finder, at: usize) -> (Next, bool) {
        for (a, b) in self.parts() {
            if a.max(at) < b {
                let next = self.d().next(q, a.max(at), b, false, None);
                if next != Next::None {
                    return (next, false);
                }
            }
        }
        self.seek(q, at, false)
    }
    /// Refresh the preview after the replacement has changed.
    unsafe fn again(&mut self) {
        if self.prompt.mode != REPLACE {
            return;
        }
        let Some(q) = self.searched() else { return };
        match self.query(true).template(&q, &self.prompt.typed(1)) {
            Ok(mut with) => {
                with.capitals = self.prompt.has(CAPITALS);
                say("");
                self.preview(&q, &with)
            }
            Err(e) => say(e),
        }
    }
    /// Keep the number of matches and the colours in the text up to date.
    pub unsafe fn sync_prompt(&mut self) {
        let h = self.d().h as usize;
        let open = matches!(self.prompt.mode, FIND | REPLACE);
        let count = &self.prompt.count;
        if count.doc != 0 && (count.doc != h || !open) {
            // That tab goes back to normal.
            if let Some(d) = self.docs.iter().find(|d| d.h as usize == count.doc) {
                d.light_up(None);
                d.set_scope(&[]);
            }
            self.prompt.switch(SCOPE, false);
            KillTimer(self.h, TIMER);
            self.prompt.count = Count::default();
            self.say_count("".into(), false);
        }
        if !open {
            return;
        }
        let query = self.query(false);
        let (edits, scope) = (EDITS.get(), self.prompt.has(SCOPE));
        let wanted = !query.find.is_empty();
        let count = &mut self.prompt.count;
        let same = count.query == query && count.doc == h && count.scope == scope;
        if same && count.edits == edits {
            return self.number();
        }
        let finder = if same {
            count.finder.take()
        } else {
            Finder::new(&query).ok()
        };
        *count = Count {
            query,
            doc: h,
            edits,
            scope,
            finder: finder.filter(|_| wanted),
            ..Default::default()
        };
        self.light_up();
        // Wait for a pause while the text is being changed.
        SetTimer(self.h, TIMER, if same { 250 } else { 10 }, None);
        if self.prompt.count.finder.is_none() {
            self.count_on()
        }
    }
    /// Whether the matches in the tab are shown.
    pub fn searching_here(&self) -> bool {
        matches!(self.prompt.mode, FIND | REPLACE) && self.prompt.count.finder.is_some()
    }
    pub unsafe fn light_up(&self) {
        if self.searching_here() {
            self.d().light_up(self.prompt.count.finder.as_ref())
        }
    }
    /// Count a part of the text, and say how far that got.
    pub unsafe fn count_on(&mut self) {
        let mut count = take(&mut self.prompt.count);
        let d = self.d();
        let len = d.get(2006);
        let mut parts = vec![(count.at, len)];
        let mut fine = true;
        if let Some(q) = &count.finder {
            if self.prompt.has(SCOPE) {
                parts = d.scope();
            } else if q.across() {
                // This can't be done in parts, so leave it out where it takes long.
                fine = len <= SLOW;
            } else if len - count.at > PART {
                let line = d.s(2166, count.at + PART, 0) as usize;
                let end = d.s(2167, line + 1, 0);
                parts[0].1 = if end < 0 { len } else { end as usize };
            }
            for &(a, b) in &parts {
                fine = fine
                    && d.each(q, a, b, &mut |m| {
                        count.total += 1;
                        if count.starts.len() < NUMBERED {
                            count.starts.push(m.a as u32)
                        }
                        true
                    });
            }
            count.at = parts.last().map_or(len, |p| p.1);
            count.long = !fine;
            count.done = !fine || self.prompt.has(SCOPE) || count.at >= len;
        } else {
            count.done = true;
        }
        let done = count.done;
        self.prompt.count = count;
        if done {
            KillTimer(self.h, TIMER);
        } else {
            SetTimer(self.h, TIMER, 10, None);
        }
        self.number()
    }
    /// The number of matches, when the popup is looking for something.
    pub unsafe fn counted(&mut self) -> Option<usize> {
        self.sync_prompt();
        while self.searching_here() && !self.prompt.count.done {
            self.count_on()
        }
        let count = &self.prompt.count;
        (self.searching_here() && !count.long).then_some(count.total)
    }
    unsafe fn number(&self) {
        let count = &self.prompt.count;
        if count.finder.is_none() {
            let wrong = !count.query.find.is_empty();
            return self.say_count(locale::text(if wrong { "Not valid" } else { "" }), wrong);
        }
        if !count.done {
            return;
        }
        if count.long {
            return self.say_count("".into(), false);
        }
        let (a, b) = self.d().range();
        let total = group(count.total);
        let at = count.starts.binary_search(&(a as u32));
        let text = match at {
            _ if count.total == 0 => locale::text("No results"),
            Ok(i) if self.prompt.hit == Some((a, b)) => {
                locale::fill("{} of {}", &[&group(i + 1), &total])
            }
            _ => locale::fill("{total} found", &[&total]),
        };
        self.say_count(text, count.total == 0)
    }
    unsafe fn say_count(&self, text: String, bad: bool) {
        LOOK.with(|l| {
            let l = &mut *l.borrow_mut();
            if l.count != text || l.bad != bad {
                (l.count, l.bad) = (text, bad);
                InvalidateRect(l.window, null(), 0);
            }
        });
    }
}
const SIMPLER: &str = "This pattern takes too long here. Try a simpler one";
