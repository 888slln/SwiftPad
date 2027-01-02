//! Panels of plugins. They sit beside the text or in a window of their own, and
//! several on the same side share the space with tabs.
use super::*;
use std::{cell::Cell, mem::replace};
use windows_sys::Win32::UI::Controls::NMHDR;

/// Left, right, above and below the text, or in a window of its own.
const LEFT: usize = 0;
const RIGHT: usize = 1;
const ABOVE: usize = 2;
const BELOW: usize = 3;
const FLOAT: usize = 4;
const HEAD: i32 = 28;
const GRIP: i32 = 4;
/// Parts of the frame around a panel. Tabs come after these.
const CLOSE: usize = 1;
const EDGE: usize = 2;
const TITLE: usize = 3;
const TAB: usize = 10;

/// What a plugin says about its panel.
#[repr(C)]
pub struct Data {
    h: HWND,
    name: *const u16,
    id: i32,
    flags: u32,
    icon: HICON,
    info: *const u16,
    float: RECT,
    side: i32,
    file: *const u16,
}
struct Panel {
    h: HWND,
    name: String,
    info: String,
    /// Where the plugin keeps `info`, which it may change.
    source: *const u16,
    /// The plugin's file, and the place of the panel's command in its menu.
    file: String,
    id: i32,
    side: usize,
    /// Where it goes when it stops floating.
    back: usize,
    shown: bool,
    /// Its own window on the screen, when it floats.
    spot: RECT,
    /// The size that the plugin made it.
    size: (i32, i32),
    /// The plugin takes care of dark colours.
    own_colors: bool,
    frame: HWND,
}
/// A panel from the last time.
struct Before {
    file: String,
    id: i32,
    side: usize,
    back: usize,
    shown: bool,
    spot: RECT,
}
#[derive(Default)]
struct State {
    panels: Vec<Panel>,
    /// The windows beside the text, and which panel each shows.
    docks: [Dock; 4],
    before: Vec<Before>,
}
#[derive(Clone, Copy)]
struct Dock {
    h: HWND,
    front: HWND,
    /// Width or height at 96 dpi.
    size: i32,
}
impl Default for Dock {
    fn default() -> Self {
        Self {
            h: null_mut(),
            front: null_mut(),
            size: 240,
        }
    }
}
thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
    static HOT: Cell<(HWND, usize)> = const { Cell::new((null_mut(), 0)) };
    static PRESS: Cell<(HWND, usize)> = const { Cell::new((null_mut(), 0)) };
}
fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| f(&mut s.borrow_mut()))
}
unsafe fn read(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let n = (0..1024).take_while(|&i| *p.add(i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}
unsafe fn main_of() -> HWND {
    plugin::look(|a| a.h).unwrap_or(null_mut())
}
/// Tell a panel what happened to it: 1 closed, 2 docked, 3 floats, 4 in front, 5
/// behind another one.
unsafe fn report(h: HWND, what: u32, side: usize) {
    let n = NMHDR {
        hwndFrom: main_of(),
        idFrom: 0,
        code: (1050 + what) | ((side as u32) << 16),
    };
    send(h, WM_NOTIFY, 0, &raw const n as isize);
}
/// Take over a window that a plugin made, and show it.
pub unsafe fn register(d: &Data) {
    if IsWindow(d.h) == 0 {
        return;
    }
    let (name, file) = (read(d.name), read(d.file));
    let source = if d.flags & 4 != 0 { d.info } else { null() };
    let wanted = ((d.flags >> 28) & 3) as usize;
    let (side, back) = if d.flags & 0x8000_0000 != 0 {
        (FLOAT, RIGHT)
    } else {
        (wanted, wanted)
    };
    let style = GetWindowLongPtrW(d.h, GWL_STYLE) as u32;
    let keep = WS_VSCROLL | WS_HSCROLL | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | 0xffff;
    ShowWindow(d.h, SW_HIDE);
    SetWindowLongPtrW(d.h, GWL_STYLE, (style & keep | WS_CHILD) as isize);
    SetWindowLongPtrW(d.h, GWL_EXSTYLE, WS_EX_CONTROLPARENT as isize);
    let mut p = Panel {
        h: d.h,
        name,
        info: read(source),
        source,
        file,
        id: d.id,
        side,
        back,
        shown: false,
        spot: d.float,
        size: size(d.h),
        own_colors: d.flags & 8 != 0,
        frame: null_mut(),
    };
    let side = state(|s| {
        let same = |b: &&Before| b.id == p.id && b.file.eq_ignore_ascii_case(&p.file);
        if let Some(b) = s.before.iter().find(same) {
            (p.side, p.back, p.spot) = (b.side, b.back, b.spot);
        }
        s.panels.retain(|v| v.h != d.h);
        let side = p.side;
        s.panels.push(p);
        side
    });
    frame(d.h);
    if side == FLOAT {
        report(d.h, 3, 0)
    } else {
        report(d.h, 2, side)
    }
    show(d.h, true)
}
/// Make the window around a panel, or find the one that is there.
unsafe fn frame(h: HWND) {
    let Some((side, old)) = state(|s| find(s, h).map(|p| (p.side, p.frame))) else {
        return;
    };
    let main = main_of();
    let new = if side == FLOAT {
        make(main, true)
    } else {
        match state(|s| s.docks[side].h) {
            h if h.is_null() => {
                let h = make(main, false);
                state(|s| s.docks[side].h = h);
                h
            }
            h => h,
        }
    };
    SetParent(h, new);
    state(|s| {
        if let Some(p) = find(s, h) {
            p.frame = new
        }
    });
    if !old.is_null() && state(|s| !s.docks.iter().any(|d| d.h == old)) {
        DestroyWindow(old);
    }
    colors(h);
}
fn find(s: &mut State, h: HWND) -> Option<&mut Panel> {
    s.panels.iter_mut().find(|p| p.h == h)
}
unsafe fn make(main: HWND, float: bool) -> HWND {
    let class = w("SwiftPadPanel");
    let mut wc: WNDCLASSW = zeroed();
    wc.style = CS_DBLCLKS;
    wc.lpszClassName = class.as_ptr();
    wc.hInstance = GetModuleHandleW(null());
    wc.lpfnWndProc = Some(proc);
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    RegisterClassW(&wc);
    let (extra, style) = if float {
        (WS_EX_TOOLWINDOW, WS_POPUP | WS_THICKFRAME)
    } else {
        (0, WS_CHILD | WS_CLIPSIBLINGS)
    };
    CreateWindowExW(
        extra | WS_EX_CONTROLPARENT,
        class.as_ptr(),
        null(),
        style | WS_CLIPCHILDREN,
        0,
        0,
        1,
        1,
        main,
        null_mut(),
        wc.hInstance,
        null(),
    )
}
/// Show or hide a panel.
pub unsafe fn show(h: HWND, on: bool) {
    let was = state(|s| {
        let p = find(s, h)?;
        let was = p.shown;
        p.shown = on;
        let side = p.side;
        if side < FLOAT {
            if on {
                s.docks[side].front = h
            } else if s.docks[side].front == h {
                let next = s.panels.iter().rfind(|p| p.side == side && p.shown);
                s.docks[side].front = next.map_or(null_mut(), |p| p.h)
            }
        }
        Some(was)
    });
    let Some(was) = was else { return };
    if on && !was {
        colors(h)
    }
    if !on && IsChild(h, GetFocus()) != 0 {
        plugin::look(|a| SetFocus(a.d().h));
    }
    refresh()
}
/// Put everything where it belongs now.
unsafe fn refresh() {
    float();
    // Changes the room for the text too.
    if plugin::with(|a| a.layout()).is_none() {
        PostMessageW(main_of(), CMD, 101, 0);
    }
}
unsafe fn float() {
    let all: Vec<_> = state(|s| {
        let floating = s.panels.iter().filter(|p| p.side == FLOAT);
        floating
            .map(|p| (p.h, p.frame, p.shown, p.spot, p.size, p.name.clone()))
            .collect()
    });
    for (h, frame, shown, mut r, own, name) in all {
        if !shown {
            ShowWindow(frame, SW_HIDE);
            continue;
        }
        if IsWindowVisible(frame) != 0 {
            continue;
        }
        if r.right - r.left < px(80) || r.bottom - r.top < px(60) {
            GetWindowRect(main_of(), &mut r);
            r.right -= px(40);
            r.top += px(chrome::TOP + 20);
            r.left = r.right - own.0.max(px(180)) - px(2 * GRIP);
            r.bottom = r.top + own.1.max(px(80)) + px(HEAD + GRIP);
        }
        title(frame, &name);
        let (x, y) = on_screen(&r);
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        sheet::soften(frame, false);
        SetWindowPos(
            frame,
            null_mut(),
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
        place_inside(frame);
        ShowWindow(h, SW_SHOWNA);
    }
}
/// The place closest to this one that is on a monitor.
unsafe fn on_screen(r: &RECT) -> (i32, i32) {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as _;
    GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut info);
    let a = info.rcWork;
    (
        r.left.min(a.right - (r.right - r.left)).max(a.left),
        r.top.min(a.bottom - (r.bottom - r.top)).max(a.top),
    )
}
/// Give the docks their part of this area. Returns how much each side takes.
pub unsafe fn place(area: RECT) -> [i32; 4] {
    if !plugin::on() {
        return [0; 4];
    }
    let mut n = [0; 4];
    let docks = state(|s| s.docks);
    for (n, d) in n.iter_mut().zip(docks) {
        if IsWindow(d.front) != 0 {
            *n = px(d.size)
        }
    }
    // The text keeps some room.
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    for (a, b, room) in [
        (LEFT, RIGHT, width - px(220)),
        (ABOVE, BELOW, height - px(120)),
    ] {
        let sum = n[a] + n[b];
        if sum > room.max(0) {
            n[a] = n[a] * room.max(0) / sum;
            n[b] = n[b] * room.max(0) / sum;
        }
    }
    let (left, right) = (area.left + n[LEFT], area.right - n[RIGHT]);
    let places = [
        (area.left, area.top, n[LEFT], height),
        (right, area.top, n[RIGHT], height),
        (left, area.top, right - left, n[ABOVE]),
        (left, area.bottom - n[BELOW], right - left, n[BELOW]),
    ];
    for (d, (x, y, width, height)) in docks.into_iter().zip(places) {
        if d.h.is_null() {
            continue;
        }
        let shown = width > px(24) && height > px(24);
        if shown {
            MoveWindow(d.h, x, y, width, height, 1);
            place_inside(d.h);
            redraw(d.h);
        }
        let panels: Vec<_> = state(|s| {
            let here = s.panels.iter().filter(|p| p.frame == d.h);
            here.map(|p| p.h).collect()
        });
        for h in panels {
            ShowWindow(h, if h == d.front { SW_SHOWNA } else { SW_HIDE });
        }
        ShowWindow(d.h, if shown { SW_SHOWNA } else { SW_HIDE });
    }
    n
}
/// Which side of the text a frame is on, and the panel it shows.
fn front(h: HWND) -> Option<(usize, HWND)> {
    state(|s| {
        if let Some(i) = s.docks.iter().position(|d| d.h == h && !h.is_null()) {
            return Some((i, s.docks[i].front));
        }
        let p = s.panels.iter().find(|p| p.frame == h && p.side == FLOAT)?;
        Some((FLOAT, p.h))
    })
}
/// The part of the frame without the edge that changes its size.
unsafe fn inner(h: HWND, side: usize) -> RECT {
    let (width, height) = size(h);
    let g = px(GRIP);
    let mut r = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    match side {
        LEFT => r.right -= g,
        RIGHT => r.left += g,
        ABOVE => r.bottom -= g,
        BELOW => r.top += g,
        _ => {
            r.left += g;
            r.right -= g;
            r.bottom -= g;
        }
    }
    r
}
unsafe fn place_inside(h: HWND) {
    let Some((side, panel)) = front(h) else {
        return;
    };
    if !panel.is_null() {
        let r = inner(h, side);
        let top = r.top + px(HEAD);
        let (width, height) = (r.right - r.left, r.bottom - top);
        MoveWindow(panel, r.left, top, width.max(1), height.max(1), 1);
    }
}
/// The tabs in the head of a frame: which panel, its name and where.
unsafe fn tabs(h: HWND, side: usize) -> Vec<(HWND, String, RECT)> {
    let r = inner(h, side);
    let f = UI.with(|u| u.borrow().font);
    let names: Vec<_> = state(|s| {
        let here = s.panels.iter().filter(|p| p.frame == h && p.shown);
        here.map(|p| (p.h, p.name.clone())).collect()
    });
    if names.len() < 2 {
        return vec![];
    }
    let dc = GetDC(null_mut());
    let mut wide: Vec<_> = names
        .iter()
        .map(|n| chrome::extent(dc, f, &n.1) + px(20))
        .collect();
    ReleaseDC(null_mut(), dc);
    let room = (r.right - r.left - px(HEAD)).max(1);
    let sum: i32 = wide.iter().sum();
    if sum > room {
        for n in &mut wide {
            *n = *n * room / sum
        }
    }
    let mut x = r.left;
    names
        .into_iter()
        .zip(wide)
        .map(|((h, name), n)| {
            let at = RECT {
                left: x,
                top: r.top,
                right: x + n,
                bottom: r.top + px(HEAD),
            };
            x += n;
            (h, name, at)
        })
        .collect()
}
unsafe fn part(h: HWND, x: i32, y: i32) -> usize {
    let Some((side, _)) = front(h) else { return 0 };
    let r = inner(h, side);
    let inside = x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    if !inside {
        return if side < FLOAT { EDGE } else { 0 };
    }
    if y >= r.top + px(HEAD) {
        return 0;
    }
    if x >= r.right - px(HEAD) {
        return CLOSE;
    }
    let tab = tabs(h, side).iter().position(|t| x < t.2.right);
    tab.map_or(TITLE, |i| TAB + i)
}
unsafe fn paint(h: HWND, dc: HDC) {
    let Some((side, panel)) = front(h) else {
        return;
    };
    let (width, height) = size(h);
    let r = inner(h, side);
    let tabs = tabs(h, side);
    let info = state(|s| find(s, panel).map(|p| (p.name.clone(), p.info.clone())));
    let (name, info) = info.unwrap_or_default();
    let hot = |id: usize| HOT.get() == (h, id);
    UI.with(|u| {
        let u = u.borrow();
        let c = chrome::colors(u.dark);
        let s = &u.skin;
        SetBkMode(dc, TRANSPARENT as _);
        rect(dc, 0, 0, width, height, c.pane);
        // The line between the panel and the text.
        let busy = hot(EDGE) || PRESS.get() == (h, EDGE);
        let (n, ink) = if busy {
            (px(2), c.accent)
        } else {
            (px(1), c.line)
        };
        match side {
            LEFT => rect(dc, width - n, 0, width, height, ink),
            RIGHT => rect(dc, 0, 0, n, height, ink),
            ABOVE => rect(dc, 0, height - n, width, height, ink),
            BELOW => rect(dc, 0, 0, width, n, ink),
            _ => {}
        }
        let end = r.top + px(HEAD);
        let close = r.right - px(HEAD);
        for (i, (tab, name, at)) in tabs.iter().enumerate() {
            let front = *tab == panel;
            if front {
                rect(dc, at.left, at.top, at.right, end, c.sheet);
                rect(dc, at.left, at.top, at.right, at.top + px(2), c.accent);
            } else if hot(TAB + i) {
                rect(dc, at.left, at.top, at.right, end, c.hover);
            }
            let ink = if front { c.ink } else { c.sub };
            let (x, to) = (at.left + px(6), at.right - px(6));
            chrome::text(dc, u.font, name, x, at.top, to, end, ink, true);
        }
        if tabs.is_empty() {
            let x = r.left + px(12);
            chrome::text(dc, s.strong, &name, x, r.top, close, end, c.ink, false);
            if !info.is_empty() {
                let x = x + chrome::extent(dc, s.strong, &name) + px(8);
                chrome::text(dc, s.small, &info, x, r.top, close, end, c.sub, false);
            }
        }
        rect(dc, r.left, end - px(1), r.right, end, c.line);
        let ink = if hot(CLOSE) { c.ink } else { c.sub };
        let (x, y) = (close + px(HEAD) / 2, (r.top + end) / 2);
        if hot(CLOSE) {
            let n = px(11);
            chrome::round(dc, x - n, y - n, x + n, y + n, px(4), c.hover, c.hover);
        }
        chrome::glyph(dc, s.mini, 0xe711, x, y, ink);
    });
}
unsafe fn hover(h: HWND, id: usize) {
    let old = HOT.replace((h, id));
    if old != (h, id) {
        redraw(h);
        if old.0 != h {
            redraw(old.0)
        }
    }
}
unsafe fn press(h: HWND, id: usize) {
    let Some((_, panel)) = front(h) else { return };
    match id {
        CLOSE => close(panel),
        TAB.. => {
            let pick = tabs(h, front(h).map_or(0, |f| f.0));
            if let Some(&(new, ..)) = pick.get(id - TAB) {
                bring_up(new)
            }
        }
        _ => {}
    }
}
/// Put a panel in front of the others on its side.
unsafe fn bring_up(h: HWND) {
    let old = state(|s| {
        let side = find(s, h).filter(|p| p.side < FLOAT && p.shown)?.side;
        Some(replace(&mut s.docks[side].front, h))
    });
    if let Some(old) = old.filter(|o| *o != h) {
        if !old.is_null() {
            report(old, 5, 0)
        }
        refresh();
        report(h, 4, 0)
    }
}
unsafe fn close(h: HWND) {
    report(h, 1, 0);
    show(h, false)
}
/// Move a panel to another side, or into its own window.
unsafe fn move_to(h: HWND, to: usize) {
    let from = state(|s| {
        let p = find(s, h)?;
        let from = p.side;
        if from < FLOAT {
            p.back = from
        }
        p.side = to;
        if from < FLOAT && s.docks[from].front == h {
            let next = s.panels.iter().rfind(|p| p.side == from && p.shown);
            s.docks[from].front = next.map_or(null_mut(), |p| p.h)
        }
        if to < FLOAT {
            s.docks[to].front = h
        }
        Some(from)
    });
    if from.is_none_or(|f| f == to) {
        return;
    }
    if to == FLOAT {
        report(h, 3, 0)
    } else {
        report(h, 2, to)
    }
    frame(h);
    refresh()
}
/// Offer the places for a panel.
unsafe fn menu(h: HWND) {
    let Some((side, panel)) = front(h) else {
        return;
    };
    let m = CreatePopupMenu();
    for (i, name) in ["Left", "Right", "Top", "Bottom", "Own window"]
        .iter()
        .enumerate()
    {
        let flag = if i == side { MF_CHECKED } else { 0 };
        AppendMenuW(m, MF_STRING | flag, i + 1, w(&locale::text(name)).as_ptr());
    }
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, MF_STRING, 10, w(locale::word("Close")).as_ptr());
    let mut at = zeroed();
    GetCursorPos(&mut at);
    let pick = menus::track(main_of(), m, 0, at.x, at.y);
    DestroyMenu(m);
    match pick {
        0 => {}
        10 => close(panel),
        n => move_to(panel, n - 1),
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, a: usize, b: isize) -> isize {
    let (x, y) = (b as i16 as i32, (b >> 16) as i16 as i32);
    let side = || front(h).map_or(FLOAT, |f| f.0);
    match m {
        WM_NCCALCSIZE if a != 0 => return 0,
        WM_NCACTIVATE => return 1,
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST if side() == FLOAT => {
            let mut p = POINT { x, y };
            ScreenToClient(h, &mut p);
            let (width, height) = size(h);
            let g = px(GRIP + 1);
            let row = (p.y >= height - g) as u32 * 2 + (p.y < g) as u32;
            let column = (p.x >= width - g) as u32 * 2 + (p.x < g) as u32;
            return match (row, column) {
                (1, 1) => HTTOPLEFT,
                (1, 2) => HTTOPRIGHT,
                (2, 1) => HTBOTTOMLEFT,
                (2, 2) => HTBOTTOMRIGHT,
                (1, _) => HTTOP,
                (2, _) => HTBOTTOM,
                (_, 1) => HTLEFT,
                (_, 2) => HTRIGHT,
                _ if part(h, p.x, p.y) == TITLE => HTCAPTION,
                _ => HTCLIENT,
            } as isize;
        }
        WM_NCLBUTTONDBLCLK if a == HTCAPTION as usize => {
            let back = state(|s| {
                let p = s.panels.iter().find(|p| p.frame == h)?;
                Some((p.h, p.back))
            });
            if let Some((panel, back)) = back {
                move_to(panel, back)
            }
            return 0;
        }
        WM_NCRBUTTONUP if a == HTCAPTION as usize => {
            menu(h);
            return 0;
        }
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            paint(h, dc);
            EndPaint(h, &ps);
            return 0;
        }
        WM_SIZE => {
            place_inside(h);
            redraw(h);
        }
        WM_EXITSIZEMOVE => {
            let mut r: RECT = zeroed();
            GetWindowRect(h, &mut r);
            state(|s| {
                if let Some(p) = s.panels.iter_mut().find(|p| p.frame == h) {
                    p.spot = r
                }
            });
        }
        WM_DPICHANGED => {
            if let Some(r) = (b as *const RECT).as_ref() {
                let (width, height) = (r.right - r.left, r.bottom - r.top);
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                SetWindowPos(h, null_mut(), r.left, r.top, width, height, flags);
            }
            return 0;
        }
        WM_SETFOCUS => {
            if let Some((_, p)) = front(h) {
                SetFocus(p);
            }
            return 0;
        }
        WM_CLOSE => {
            if let Some((_, p)) = front(h) {
                close(p)
            }
            return 0;
        }
        WM_SETCURSOR if b & 0xffff == HTCLIENT as isize && a as HWND == h => {
            let edge = PRESS.get().1 == EDGE || HOT.get() == (h, EDGE);
            let shape = match side() {
                _ if !edge => IDC_ARROW,
                LEFT | RIGHT => IDC_SIZEWE,
                _ => IDC_SIZENS,
            };
            SetCursor(LoadCursorW(null_mut(), shape));
            return 1;
        }
        WM_MOUSEMOVE => {
            if PRESS.get() == (h, EDGE) {
                resize(h, side(), x, y);
                return 0;
            }
            chrome::track(h);
            hover(h, part(h, x, y));
        }
        0x02a3 => hover(h, 0),
        WM_LBUTTONDOWN => {
            let id = part(h, x, y);
            PRESS.set((h, id));
            SetCapture(h);
            if id >= TAB {
                press(h, id)
            }
        }
        WM_LBUTTONUP => {
            let was = PRESS.replace((null_mut(), 0));
            ReleaseCapture();
            redraw(h);
            if was == (h, part(h, x, y)) && was.1 < TAB {
                press(h, was.1)
            }
        }
        WM_CAPTURECHANGED => PRESS.set((null_mut(), 0)),
        WM_LBUTTONDBLCLK if part(h, x, y) >= TITLE => {
            if let Some((_, p)) = front(h) {
                move_to(p, FLOAT)
            }
        }
        WM_RBUTTONUP if part(h, x, y) >= TITLE => {
            let id = part(h, x, y);
            press(h, id);
            menu(h)
        }
        _ => return DefWindowProcW(h, m, a, b),
    }
    0
}
unsafe fn resize(h: HWND, side: usize, x: i32, y: i32) {
    let (width, height) = size(h);
    let n = match side {
        LEFT => x,
        RIGHT => width - x,
        ABOVE => y,
        BELOW => height - y,
        _ => return,
    };
    let n = (n * 96 / chrome::DPI.get()).clamp(80, 1200);
    let new = state(|s| replace(&mut s.docks[side].size, n)) != n;
    if new {
        refresh()
    }
}
/// Match the panel to SwiftPad's colours, unless the plugin does that.
unsafe fn colors(h: HWND) {
    if state(|s| find(s, h).is_some_and(|p| !p.own_colors)) {
        dark::dress(h)
    }
}
/// The colours changed.
pub unsafe fn recolor() {
    let all: Vec<_> = state(|s| s.panels.iter().map(|p| (p.h, p.frame)).collect());
    for (h, frame) in all {
        colors(h);
        redraw(frame);
    }
}
/// The plugin changed the text beside a panel's name.
pub unsafe fn update(h: HWND) {
    let Some((frame, source)) = state(|s| find(s, h).map(|p| (p.frame, p.source))) else {
        return;
    };
    let info = read(source);
    state(|s| {
        if let Some(p) = find(s, h) {
            p.info = info
        }
    });
    redraw(frame)
}
/// The panel with this name.
pub unsafe fn by_name(name: Option<&str>, file: &str) -> HWND {
    state(|s| {
        let found = s
            .panels
            .iter()
            .find(|p| p.file.eq_ignore_ascii_case(file) && name.is_none_or(|n| n == p.name));
        found.map_or(null_mut(), |p| p.h)
    })
}
pub unsafe fn view(name: &str) {
    let h = state(|s| s.panels.iter().find(|p| p.name == name).map(|p| p.h));
    if let Some(h) = h {
        bring_up(h)
    }
}
/// Whether a window is part of a panel.
pub unsafe fn holds(h: HWND) -> bool {
    let frames = state(|s| s.panels.iter().map(|p| (p.h, p.shown)).collect::<Vec<_>>());
    frames
        .iter()
        .any(|&(p, on)| on && (p == h || IsChild(p, h) != 0))
}
pub fn is_frame(h: HWND) -> bool {
    state(|s| s.panels.iter().any(|p| p.frame == h))
}
/// Hide a panel that crashed. Returns the file of its plugin.
pub unsafe fn crashed(h: HWND) -> Option<String> {
    let all: Vec<_> = state(|s| s.panels.iter().map(|p| (p.h, p.file.clone())).collect());
    let (panel, file) = all.into_iter().find(|p| p.0 == h || IsChild(p.0, h) != 0)?;
    show(panel, false);
    Some(file)
}
/// Remember where panels were, from `save`.
pub fn load(lines: impl Iterator<Item = String>) {
    state(|s| {
        for l in lines {
            let v: Vec<_> = l.split('|').collect();
            let n = |i: usize| v.get(i).and_then(|t| t.parse::<i32>().ok()).unwrap_or(0);
            if v[0] == "sizes" {
                for (i, d) in s.docks.iter_mut().enumerate() {
                    d.size = n(i + 1).clamp(80, 1200)
                }
                continue;
            }
            s.before.push(Before {
                file: v[0].into(),
                id: n(1),
                side: n(2).clamp(0, 4) as usize,
                back: n(3).clamp(0, 3) as usize,
                shown: n(4) != 0,
                spot: RECT {
                    left: n(5),
                    top: n(6),
                    right: n(7),
                    bottom: n(8),
                },
            })
        }
    })
}
/// The panels that were open, by plugin file and command.
pub fn open_before() -> Vec<(String, i32)> {
    state(|s| {
        let open = s.before.iter().filter(|b| b.shown);
        open.map(|b| (b.file.clone(), b.id)).collect()
    })
}
pub fn save() -> Vec<String> {
    state(|s| {
        // Plugins that are turned off keep their places.
        let old = s.before.iter().filter(|b| {
            let mut now = s.panels.iter();
            !now.any(|p| p.id == b.id && p.file.eq_ignore_ascii_case(&b.file))
        });
        let line = |file: &str, id, side, back, shown: bool, r: RECT| {
            let RECT {
                left,
                top,
                right,
                bottom,
            } = r;
            let shown = shown as i32;
            format!("{file}|{id}|{side}|{back}|{shown}|{left}|{top}|{right}|{bottom}")
        };
        let mut v: Vec<_> = old
            .map(|b| line(&b.file, b.id, b.side, b.back, b.shown, b.spot))
            .collect();
        let now = s.panels.iter().filter(|p| !p.file.is_empty());
        v.extend(now.map(|p| line(&p.file, p.id, p.side, p.back, p.shown, p.spot)));
        if !v.is_empty() {
            let n = s.docks.map(|d| d.size.to_string()).join("|");
            v.push(format!("sizes|{n}"))
        }
        v
    })
}
