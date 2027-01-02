//! SwiftPad's own popups: messages, questions, the font picker and printing.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::{
    Graphics::Printing::*,
    Storage::Xps::DC_COPIES,
    System::{DataExchange::*, Diagnostics::Debug::MessageBeep, Memory::*},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Info,
    Ask,
    Warn,
    Fail,
}
const WAITING: i32 = i32::MIN;
const PAD: i32 = 20;
const FOOTER: i32 = 52;
// Control ids. Buttons use the caller's ids, which stay below 100.
const TITLE: usize = 100;
const BODY: usize = 101;
const LABEL: usize = 102;
const VALUE: usize = 103;
const LIST: usize = 110;
const LESS: usize = 111;
const NUMBER: usize = 112;
const MORE: usize = 113;
const FIRST: usize = 114;
const SECOND: usize = 115;
const SETUP: usize = 116;
// Button looks, kept in the button's user data.
const MAIN: isize = 1;
const TOGGLE: isize = 2;
const ON: isize = 4;
/// Lets a popup handle a key before anything else does.
const KEY: u32 = WM_APP + 60;
type Handler<'a> = &'a dyn Fn(HWND, u32, usize, isize) -> Option<isize>;
struct State<'a> {
    result: Cell<i32>,
    cancel: i32,
    tone: Option<Tone>,
    logo: bool,
    handler: Handler<'a>,
}
thread_local! {static HOT:Cell<HWND>=const{Cell::new(null_mut())};}

/// Rounded corners and a matching edge. Windows 10 has neither, so the caller
/// draws a plain line when this returns false.
pub unsafe fn soften(h: HWND, small: bool) -> bool {
    let corner: u32 = if small { 3 } else { 2 };
    let line = rgb(look().line);
    late::DwmSetWindowAttribute(h, 34, (&raw const line).cast(), 4);
    late::DwmSetWindowAttribute(h, 33, (&raw const corner).cast(), 4) == 0
}
fn look() -> chrome::Colors {
    UI.with(|u| chrome::colors(u.borrow().dark))
}
/// The width of a text in the language of SwiftPad.
unsafe fn broad(s: &'static str) -> i32 {
    let dc = GetDC(null_mut());
    let n = chrome::extent(dc, UI.with(|u| u.borrow().font), locale::word(s));
    ReleaseDC(null_mut(), dc);
    n
}
unsafe fn measure(f: HFONT, s: &str, width: i32) -> i32 {
    let dc = GetDC(null_mut());
    let old = SelectObject(dc, f);
    let mut r = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: 0,
    };
    DrawTextW(
        dc,
        w(s).as_ptr(),
        -1,
        &mut r,
        DT_CALCRECT | DT_WORDBREAK | DT_EDITCONTROL | DT_EXPANDTABS | DT_NOPREFIX,
    );
    SelectObject(dc, old);
    ReleaseDC(null_mut(), dc);
    r.bottom
}
unsafe fn put(
    h: HWND,
    class: &str,
    label: &str,
    style: u32,
    id: usize,
    at: (i32, i32, i32, i32),
) -> HWND {
    let c = child(h, class, label, WS_VISIBLE | style, id);
    MoveWindow(c, at.0, at.1, at.2, at.3, 0);
    c
}
unsafe fn words(h: HWND, s: &str, f: HFONT, id: usize, at: (i32, i32, i32, i32)) -> HWND {
    // 0x2080: show & as typed, and break long paths anywhere.
    let c = put(h, "STATIC", &locale::text(s), 0x2080, id, at);
    send(c, WM_SETFONT, f as _, 0);
    c
}
/// Keep a path on one line by leaving out its middle.
unsafe fn shorten(c: HWND) {
    let style = GetWindowLongPtrW(c, GWL_STYLE);
    SetWindowLongPtrW(c, GWL_STYLE, style & !0x2000 | 0x8000);
}
unsafe fn press(h: HWND, s: &str, kind: isize, id: usize, at: (i32, i32, i32, i32)) -> HWND {
    let c = put(
        h,
        "BUTTON",
        &locale::text(s),
        WS_TABSTOP | BS_OWNERDRAW as u32,
        id,
        at,
    );
    SetWindowLongPtrW(c, GWLP_USERDATA, kind);
    hook::add(c, button_proc, 1, 0);
    c
}
unsafe extern "system" fn button_proc(
    h: HWND,
    m: u32,
    a: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    let hot = match m {
        WM_MOUSEMOVE => h,
        0x02a3 => null_mut(),
        _ => return hook::next(h, m, a, l),
    };
    if HOT.replace(hot) != hot {
        if !hot.is_null() {
            chrome::track(h);
        }
        InvalidateRect(h, null(), 0);
    }
    hook::next(h, m, a, l)
}
unsafe fn draw_button(item: &DRAWITEMSTRUCT) {
    let (h, dc) = (item.hwndItem, item.hDC);
    let (width, height) = size(h);
    let kind = GetWindowLongPtrW(h, GWLP_USERDATA);
    let c = look();
    let hot = HOT.get() == h;
    let down = item.itemState & 1 != 0;
    let (mut fill, mut edge, mut ink) = if kind & MAIN != 0 {
        (c.purple, c.purple, 0xffffff)
    } else if kind & ON != 0 {
        (c.active, c.accent, c.accent)
    } else {
        (c.rail, c.line, c.ink)
    };
    if down || hot {
        let amount = if down { 60 } else { 28 };
        fill = chrome::blend(fill, if c.dark { 0xffffff } else { 0 }, amount / 2);
        edge = chrome::blend(edge, fill, 128);
    }
    if item.itemState & 4 != 0 {
        ink = chrome::blend(fill, c.sub, 110);
    }
    // The button that Enter presses.
    if item.itemState & 16 != 0 {
        edge = if kind & MAIN != 0 { c.ink } else { c.accent };
    }
    let back = if GetDlgCtrlID(h) < 100 {
        c.pane
    } else {
        c.sheet
    };
    rect(dc, 0, 0, width, height, back);
    chrome::round(dc, 0, 0, width, height, px(4), fill, edge);
    SetBkMode(dc, TRANSPARENT as _);
    let f = UI.with(|u| u.borrow().font);
    chrome::text(dc, f, &value(h), 0, 0, width, height - px(1), ink, true);
}
unsafe extern "system" fn sheet_proc(h: HWND, m: u32, a: usize, l: isize) -> isize {
    let state = GetWindowLongPtrW(h, GWLP_USERDATA) as *const State;
    let Some(s) = state.as_ref() else {
        return DefWindowProcW(h, m, a, l);
    };
    if let Some(r) = (s.handler)(h, m, a, l) {
        return r;
    }
    match m {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            paint(h, dc, s);
            (s.handler)(h, WM_PRINTCLIENT, dc as _, 0);
            EndPaint(h, &ps);
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let c = look();
            let id = GetDlgCtrlID(l as HWND) as usize;
            let quiet = matches!(id, BODY | LABEL);
            let back = if m == WM_CTLCOLORSTATIC {
                c.sheet
            } else {
                c.rail
            };
            SetTextColor(a as _, rgb(if quiet { c.sub } else { c.ink }));
            SetBkColor(a as _, rgb(back));
            SetDCBrushColor(a as _, rgb(back));
            return GetStockObject(DC_BRUSH) as _;
        }
        WM_DRAWITEM => {
            let item = &*(l as *const DRAWITEMSTRUCT);
            if item.CtlType == 1 {
                menus::draw(item)
            } else {
                draw_button(item)
            }
            return 1;
        }
        WM_MEASUREITEM => {
            let item = &mut *(l as *mut MEASUREITEMSTRUCT);
            if item.CtlType == 1 {
                menus::measure(item);
            }
            return 1;
        }
        WM_MENUCHAR => return menus::letter((a & 65535) as _, l as _),
        WM_COMMAND if a >> 16 == 0 && a < 100 => s.result.set(a as i32),
        WM_CLOSE => s.result.set(s.cancel),
        // Drag the popup by any empty part.
        WM_NCHITTEST => return HTCAPTION as _,
        _ => return DefWindowProcW(h, m, a, l),
    }
    0
}
unsafe fn paint(h: HWND, dc: HDC, s: &State) {
    let (width, height) = size(h);
    let p = px;
    let c = look();
    let foot = height - p(FOOTER);
    rect(dc, 0, 0, width, foot, c.sheet);
    rect(dc, 0, foot, width, height, c.pane);
    rect(dc, 0, foot, width, foot + 1, c.line);
    SetBkMode(dc, TRANSPARENT as _);
    if let Some(tone) = s.tone {
        let pick = |dark, light| if c.dark { dark } else { light };
        let (sign, ink) = match tone {
            Tone::Info => (0xe946, c.accent),
            Tone::Ask => (0xe9ce, c.accent),
            Tone::Warn => (0xe7ba, pick(0xf0bf6a, 0x9a5b00)),
            Tone::Fail => (0xea39, pick(0xff8b9a, 0xc02a45)),
        };
        let back = chrome::blend(c.sheet, ink, 40);
        chrome::round(dc, p(PAD), p(20), p(PAD + 32), p(52), p(8), back, back);
        let f = UI.with(|u| u.borrow().skin.sign);
        chrome::glyph(dc, f, sign, p(PAD + 16), p(36), ink);
    }
    if s.logo {
        let big = UI.with(|u| u.borrow().skin.big);
        let n = p(40);
        DrawIconEx(dc, p(PAD), p(20), big, n, n, 0, null_mut(), DI_NORMAL);
    }
    if !soften(h, false) {
        let line = CreateSolidBrush(rgb(c.line));
        let mut r = zeroed();
        GetClientRect(h, &mut r);
        FrameRect(dc, &r, line);
        DeleteObject(line);
    }
}
struct Plan<'a> {
    title: &'a str,
    size: (i32, i32),
    tone: Option<Tone>,
    logo: bool,
    buttons: &'a [(i32, &'a str)],
    /// The button that has the focus at first.
    focus: i32,
}
/// Show a popup and wait for an answer. Escape gives the last button's id.
unsafe fn run(owner: HWND, plan: Plan, fill: impl FnOnce(HWND), handler: Handler) -> i32 {
    let labels: Vec<_> = plan.buttons.iter().map(|b| locale::text(b.1)).collect();
    let named = plan.buttons.iter().zip(&labels);
    let named: Vec<_> = named.map(|(b, l)| (b.0, l.as_str())).collect();
    let title = locale::text(plan.title);
    let plan = Plan {
        title: &title,
        buttons: &named,
        ..plan
    };
    let owner = if owner.is_null() {
        owner
    } else {
        GetAncestor(owner, GA_ROOT)
    };
    let class = w("SwiftPadPopup");
    let mut wc: WNDCLASSW = zeroed();
    wc.style = CS_DROPSHADOW;
    wc.lpszClassName = class.as_ptr();
    wc.hInstance = GetModuleHandleW(null());
    wc.lpfnWndProc = Some(sheet_proc);
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    RegisterClassW(&wc);
    let (width, height) = plan.size;
    let (x, y) = place(owner, width, height);
    let h = CreateWindowExW(
        WS_EX_CONTROLPARENT,
        class.as_ptr(),
        w(plan.title).as_ptr(),
        WS_POPUP | WS_CLIPCHILDREN,
        x,
        y,
        width,
        height,
        owner,
        null_mut(),
        wc.hInstance,
        null(),
    );
    let cancel = plan.buttons.last().map_or(IDCANCEL, |b| b.0);
    let state = State {
        result: Cell::new(WAITING),
        cancel,
        tone: plan.tone,
        logo: plan.logo,
        handler,
    };
    fill(h);
    // The main button comes first, and the row ends at the right edge.
    let mut right = width - px(PAD);
    let font = UI.with(|u| u.borrow().font);
    let dc = GetDC(null_mut());
    let top = height - px(FOOTER) + px(12);
    let mut spots = vec![];
    for (id, label) in plan.buttons.iter().rev() {
        let n = (chrome::extent(dc, font, label) + px(28)).max(px(84));
        spots.push((*id, *label, right - n, n));
        right -= n + px(8);
    }
    ReleaseDC(null_mut(), dc);
    for (i, (id, label, x, n)) in spots.into_iter().rev().enumerate() {
        let kind = if i == 0 { MAIN } else { 0 };
        press(h, label, kind, id as _, (x, top, n, px(28)));
    }
    SetWindowLongPtrW(h, GWLP_USERDATA, &raw const state as isize);
    let before = GetFocus();
    HOT.set(null_mut());
    soften(h, false);
    // The popup for find and replace waits as well.
    let mut others = vec![owner, prompt::window()];
    others.retain(|h| !h.is_null() && IsWindowEnabled(*h) != 0);
    let enable = |on| {
        for h in &others {
            EnableWindow(*h, on);
        }
    };
    enable(0);
    if matches!(plan.tone, Some(Tone::Warn | Tone::Fail)) {
        MessageBeep(MB_ICONWARNING);
    }
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    SetFocus(GetDlgItem(h, plan.focus));
    let mut msg: MSG = zeroed();
    while state.result.get() == WAITING {
        if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
            PostQuitMessage(msg.wParam as _);
            state.result.set(cancel);
            break;
        }
        let ours = msg.hwnd == h || IsChild(h, msg.hwnd) != 0;
        let down = matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN);
        if ours && down && handler(h, KEY, msg.wParam, 0).is_some() {
            continue;
        }
        if ours && msg.message == WM_KEYDOWN && key(h, &state, msg.wParam, &plan) {
            continue;
        }
        if !ours || IsDialogMessageW(h, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    // Enable the owner first, or Windows activates some other program.
    enable(1);
    SetWindowLongPtrW(h, GWLP_USERDATA, 0);
    DestroyWindow(h);
    if !before.is_null() {
        SetFocus(before);
    }
    state.result.get()
}
unsafe fn key(h: HWND, s: &State, code: usize, plan: &Plan) -> bool {
    let focus = GetFocus();
    let id = GetDlgCtrlID(focus);
    let typing = matches!(id as usize, LIST | NUMBER);
    match code as u16 {
        VK_ESCAPE => s.result.set(s.cancel),
        VK_RETURN if plan.buttons.iter().any(|b| b.0 == id) => s.result.set(id),
        VK_RETURN if id as usize >= LESS && !typing => {
            send(focus, BM_CLICK, 0, 0);
        }
        VK_RETURN => s.result.set(plan.buttons[0].0),
        // Copy the text, as in a standard message box.
        67 if GetKeyState(VK_CONTROL as _) < 0 && !typing => {
            let mut all = vec![];
            for i in [TITLE, BODY] {
                let c = GetDlgItem(h, i as _);
                if !c.is_null() {
                    all.push(value(c).replace('\n', "\r\n"));
                }
            }
            copy(h, &all.join("\r\n\r\n"));
        }
        // The first letter of a button presses it.
        65..=90 if !typing && GetKeyState(VK_CONTROL as _) >= 0 => {
            let letter = code as u8 as char;
            let hit = |b: &&(i32, &str)| b.1.to_uppercase().starts_with(letter);
            let mut all = plan.buttons.iter().filter(hit);
            if let (Some(b), None) = (all.next(), all.next()) {
                s.result.set(b.0)
            }
        }
        _ => return false,
    }
    true
}
unsafe fn copy(h: HWND, s: &str) {
    let text = w(s);
    // Another program may be reading it.
    if !(0..100).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(10))
        }
        OpenClipboard(h) != 0
    }) {
        return;
    }
    EmptyClipboard();
    let mem = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
    let to = GlobalLock(mem).cast::<u16>();
    if !to.is_null() {
        copy_nonoverlapping(text.as_ptr(), to, text.len());
        GlobalUnlock(mem);
        SetClipboardData(13, mem);
    }
    CloseClipboard();
}
/// Centre over the owner, but always fully on its monitor.
unsafe fn place(owner: HWND, width: i32, height: i32) -> (i32, i32) {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as _;
    let near = if owner.is_null() {
        MONITOR_DEFAULTTOPRIMARY
    } else {
        MONITOR_DEFAULTTONEAREST
    };
    GetMonitorInfoW(MonitorFromWindow(owner, near), &mut info);
    let area = info.rcWork;
    let mut r = area;
    if !owner.is_null() && IsIconic(owner) == 0 {
        GetWindowRect(owner, &mut r);
    }
    let x = (r.left + r.right - width) / 2;
    let y = r.top + (r.bottom - r.top - height) * 2 / 5;
    (
        x.min(area.right - width).max(area.left),
        y.min(area.bottom - height).max(area.top),
    )
}
/// A message with an icon, a headline, some text and a row of buttons.
pub unsafe fn choose(
    owner: HWND,
    tone: Tone,
    title: &str,
    body: &str,
    buttons: &[(i32, &str)],
    focus: i32,
) -> i32 {
    let (font, head) = UI.with(|u| {
        let u = u.borrow();
        (u.font, u.skin.head)
    });
    let (title, body) = (&locale::text(title), &locale::text(body));
    let width = px(420);
    let left = px(PAD + 46);
    let room = width - left - px(PAD);
    let top = measure(head, title, room);
    let rest = if body.is_empty() {
        0
    } else {
        measure(font, body, room) + px(8)
    };
    // One line sits level with the icon.
    let y = if body.is_empty() {
        px(36) - top / 2
    } else {
        px(20)
    };
    let height = (y + top + rest).max(px(52)) + px(20 + FOOTER);
    run(
        owner,
        Plan {
            title,
            size: (width, height),
            tone: Some(tone),
            logo: false,
            buttons,
            focus,
        },
        |h| {
            words(h, title, head, TITLE, (left, y, room, top));
            if !body.is_empty() {
                let at = (left, y + top + px(8), room, rest - px(8));
                words(h, body, font, BODY, at);
            }
        },
        &|_, _, _, _| None,
    )
}
/// Say something that needs no decision.
pub unsafe fn tell(owner: HWND, tone: Tone, title: &str, body: &str) {
    choose(owner, tone, title, body, &[(IDOK, "OK")], IDOK);
}
/// Ask before doing something. Risky actions start on the button that stops.
pub unsafe fn confirm(
    owner: HWND,
    tone: Tone,
    title: &str,
    body: &str,
    yes: &str,
    no: &str,
) -> bool {
    let first = if tone == Tone::Warn { IDNO } else { IDYES };
    let buttons = [(IDYES, yes), (IDNO, no)];
    choose(owner, tone, title, body, &buttons, first) == IDYES
}
/// A headline over a small table.
pub unsafe fn facts(owner: HWND, title: &str, note: &str, rows: &[(&str, String)]) {
    let (font, head) = UI.with(|u| {
        let u = u.borrow();
        (u.font, u.skin.head)
    });
    let width = px(380);
    let room = width - px(PAD * 2);
    let top = measure(head, title, room);
    let sub = if note.is_empty() { 0 } else { px(22) };
    let start = px(20) + top + sub + px(12);
    let row = px(26);
    let height = start + row * rows.len() as i32 + px(14 + FOOTER);
    run(
        owner,
        Plan {
            title,
            size: (width, height),
            tone: None,
            logo: false,
            buttons: &[(IDOK, "Close")],
            focus: IDOK,
        },
        |h| {
            words(h, title, head, TITLE, (px(PAD), px(20), room, top));
            if !note.is_empty() {
                let at = (px(PAD), px(24) + top, room, sub - px(4));
                shorten(words(h, note, font, BODY, at));
            }
            for (i, (name, v)) in rows.iter().enumerate() {
                let y = start + row * i as i32 + px(5);
                let half = room / 2;
                words(h, name, font, LABEL, (px(PAD), y, half, px(17)));
                let c = words(h, v, font, VALUE, (px(PAD) + half, y, half, px(17)));
                let style = GetWindowLongPtrW(c, GWL_STYLE);
                SetWindowLongPtrW(c, GWL_STYLE, style | 2);
            }
        },
        &|h, m, a, _| {
            if m == WM_PRINTCLIENT {
                let line = look().line;
                for i in 0..rows.len() as i32 {
                    let y = start + row * i;
                    rect(a as _, px(PAD), y, size(h).0 - px(PAD), y + 1, line);
                }
            }
            None
        },
    );
}
pub unsafe fn about(owner: HWND) {
    let (font, hero) = UI.with(|u| {
        let u = u.borrow();
        (u.font, u.skin.hero)
    });
    let body = &locale::text("A fast, compact text and code editor for Windows.\n\nText editing by Scintilla and Lexilla. MIT License.");
    let (width, left) = (px(380), px(PAD + 54));
    let room = width - left - px(PAD);
    let rest = measure(font, body, room);
    let site = 10;
    let pick = run(
        owner,
        Plan {
            title: "About SwiftPad",
            size: (width, px(70) + rest + px(20 + FOOTER)),
            tone: None,
            logo: true,
            buttons: &[(site, "Website"), (IDCANCEL, "Close")],
            focus: IDCANCEL,
        },
        |h| {
            words(h, "SwiftPad", hero, TITLE, (left, px(17), room, px(24)));
            let version = if cfg!(feature = "offline") {
                concat!("Version ", env!("CARGO_PKG_VERSION"), ", offline")
            } else {
                concat!("Version ", env!("CARGO_PKG_VERSION"))
            };
            words(h, version, font, LABEL, (left, px(42), room, px(18)));
            words(h, body, font, BODY, (left, px(70), room, rest));
        },
        &|_, _, _, _| None,
    );
    if pick == site {
        let page = w("https://github.com/888slln/SwiftPad");
        late::ShellExecuteW(
            owner,
            w("open").as_ptr(),
            page.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

/// A rounded frame around a text field or list.
unsafe fn frame(dc: HDC, r: (i32, i32, i32, i32)) {
    let c = look();
    chrome::round(dc, r.0, r.1, r.0 + r.2, r.1 + r.3, px(4), c.rail, c.line);
}
unsafe fn list_box(h: HWND, at: (i32, i32, i32, i32), row: i32) -> HWND {
    let style = WS_TABSTOP
        | WS_VSCROLL
        | LBS_NOTIFY as u32
        | LBS_HASSTRINGS as u32
        | LBS_OWNERDRAWFIXED as u32
        | LBS_NOINTEGRALHEIGHT as u32;
    let n = px(3);
    let list = put(
        h,
        "LISTBOX",
        "",
        style,
        LIST,
        (at.0 + n, at.1 + n, at.2 - n * 2, at.3 - n * 2),
    );
    send(list, LB_SETITEMHEIGHT, 0, row as _);
    chrome::theme(list, UI.with(|u| u.borrow().dark));
    list
}
unsafe fn picked(list: HWND) -> String {
    let i = send(list, LB_GETCURSEL, 0, 0);
    if i < 0 {
        return String::new();
    }
    let mut b = vec![0u16; send(list, LB_GETTEXTLEN, i as _, 0).max(0) as usize + 1];
    send(list, LB_GETTEXT, i as _, b.as_mut_ptr() as _);
    String::from_utf16_lossy(&b[..b.len() - 1])
}
unsafe fn fill_list(list: HWND, names: &[&str], current: &str) {
    send(list, WM_SETREDRAW, 0, 0);
    send(list, LB_RESETCONTENT, 0, 0);
    for n in names {
        send(list, LB_ADDSTRING, 0, w(n).as_ptr() as _);
    }
    let i = names
        .iter()
        .position(|n| n.eq_ignore_ascii_case(current))
        .unwrap_or(0);
    send(list, LB_SETCURSEL, i, 0);
    // Keep a few rows visible above the current one.
    send(list, LB_SETTOPINDEX, i.saturating_sub(3), 0);
    send(list, WM_SETREDRAW, 1, 0);
    InvalidateRect(list, null(), 1);
}
/// Draw a list row. `face` shows each font name in its own font.
unsafe fn draw_row(item: &DRAWITEMSTRUCT, icon: u32, face: bool) {
    let c = look();
    let (dc, r) = (item.hDC, item.rcItem);
    rect(dc, r.left, r.top, r.right, r.bottom, c.rail);
    if item.itemID == u32::MAX {
        return;
    }
    let on = item.itemState & 1 != 0;
    if on {
        let n = px(4);
        chrome::round(dc, r.left, r.top, r.right, r.bottom, n, c.active, c.active);
    }
    let mut b =
        vec![0u16; send(item.hwndItem, LB_GETTEXTLEN, item.itemID as _, 0).max(0) as usize + 1];
    send(
        item.hwndItem,
        LB_GETTEXT,
        item.itemID as _,
        b.as_mut_ptr() as _,
    );
    let name = String::from_utf16_lossy(&b[..b.len() - 1]);
    let (font, glyph) = UI.with(|u| (u.borrow().font, u.borrow().skin.glyph));
    SetBkMode(dc, TRANSPARENT as _);
    let ink = if on { c.accent } else { c.ink };
    let mut left = r.left + px(10);
    if icon != 0 {
        let y = (r.top + r.bottom) / 2;
        chrome::glyph(
            dc,
            glyph,
            icon,
            left + px(7),
            y,
            if on { c.accent } else { c.sub },
        );
        left += px(24);
    }
    let own = if face {
        chrome::font(&name, 14, 400)
    } else {
        font
    };
    chrome::text(
        dc,
        own,
        &name,
        left,
        r.top,
        r.right - px(6),
        r.bottom,
        ink,
        false,
    );
    if face {
        DeleteObject(own);
    }
}
/// A number between two buttons.
unsafe fn stepper(h: HWND, x: i32, y: i32, n: i32) {
    let b = px(28);
    press(h, "\u{2212}", 0, LESS, (x, y, b, b));
    let c = put(
        h,
        "EDIT",
        &n.to_string(),
        WS_TABSTOP | (ES_NUMBER | ES_CENTER) as u32,
        NUMBER,
        (x + b + px(8), y + px(6), px(32), px(17)),
    );
    send(c, 0xc5, 2, 0);
    menus::field(c);
    press(h, "+", 0, MORE, (x + b + px(48), y, b, b));
}
unsafe fn number(h: HWND, range: (i32, i32)) -> i32 {
    let n = value(GetDlgItem(h, NUMBER as _)).parse().unwrap_or(range.0);
    n.clamp(range.0, range.1)
}
unsafe fn step(h: HWND, id: usize, range: (i32, i32)) {
    let n = number(h, range) + if id == MORE { 1 } else { -1 };
    title(
        GetDlgItem(h, NUMBER as _),
        &n.clamp(range.0, range.1).to_string(),
    );
}
unsafe fn toggle(h: HWND, id: usize, on: bool) {
    let c = GetDlgItem(h, id as _);
    SetWindowLongPtrW(c, GWLP_USERDATA, TOGGLE | if on { ON } else { 0 });
    InvalidateRect(c, null(), 0);
}
unsafe fn is_on(h: HWND, id: usize) -> bool {
    GetWindowLongPtrW(GetDlgItem(h, id as _), GWLP_USERDATA) & ON != 0
}

/// Installed font families, and whether each has equal letter widths.
pub unsafe fn fonts() -> Vec<(String, bool)> {
    unsafe extern "system" fn each(
        f: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        out: LPARAM,
    ) -> i32 {
        let out = &mut *(out as *mut Vec<(String, bool)>);
        let name = frombuf(&(*f).lfFaceName).to_string_lossy().into_owned();
        // Names with @ are turned sideways for vertical text.
        if !name.is_empty() && !name.starts_with('@') {
            out.push((name, (*f).lfPitchAndFamily & 3 == 1));
        }
        1
    }
    let mut v: Vec<(String, bool)> = vec![];
    let mut f: LOGFONTW = zeroed();
    f.lfCharSet = 1;
    let dc = GetDC(null_mut());
    EnumFontFamiliesExW(dc, &f, Some(each), &raw mut v as isize, 0);
    ReleaseDC(null_mut(), dc);
    v.sort_by_key(|a| a.0.to_lowercase());
    v.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
    v
}
const SIZES: (i32, i32) = (6, 40);
/// Pick the editor font. Returns its name and size.
pub unsafe fn font(owner: HWND, name: &str, points: i32) -> Option<(String, i32)> {
    let all = fonts();
    let even = |only: bool| -> Vec<&str> {
        all.iter()
            .filter(|f| !only || f.1)
            .map(|f| f.0.as_str())
            .collect()
    };
    // Show every font at first if the current one has uneven widths.
    let only = all
        .iter()
        .find(|f| f.0.eq_ignore_ascii_case(name))
        .is_none_or(|f| f.1);
    let p = px;
    let (width, height) = (p(440), p(430));
    let room = width - p(PAD * 2);
    let list_at = (p(PAD), p(54), room, p(180));
    let size_at = p(PAD) + (broad("Size") + p(8)).max(p(36));
    let show = (p(PAD), p(284), room, p(80));
    let head = UI.with(|u| u.borrow().skin.head);
    let chosen = RefCell::new((name.to_string(), points));
    let answer = run(
        owner,
        Plan {
            title: "Editor font",
            size: (width, height),
            tone: None,
            logo: false,
            buttons: &[(IDOK, "Use font"), (IDCANCEL, "Cancel")],
            focus: LIST as _,
        },
        |h| {
            let at = (p(PAD), p(18), room, p(20));
            words(h, "Editor font", head, TITLE, at);
            let list = list_box(h, list_at, p(28));
            fill_list(list, &even(only), name);
            let f = UI.with(|u| u.borrow().font);
            words(
                h,
                "Size",
                f,
                LABEL,
                (p(PAD), p(250), size_at - p(PAD + 2), p(18)),
            );
            stepper(h, size_at, p(245), points);
            let at = (width - p(PAD + 150), p(245), p(150), p(28));
            let kind = TOGGLE | if only { ON } else { 0 };
            press(h, "Code fonts only", kind, FIRST, at);
        },
        &|h, m, a, l| {
            match m {
                WM_PRINTCLIENT => {
                    let dc = a as HDC;
                    frame(dc, list_at);
                    frame(dc, (size_at + p(32), p(245), p(40), p(28)));
                    frame(dc, show);
                    let (name, n) = chosen.borrow().clone();
                    let f = chrome::font(&name, n * 96 / 72, 400);
                    let c = look();
                    let clip = CreateRectRgn(show.0, show.1, show.0 + show.2, show.1 + show.3);
                    SelectClipRgn(dc, clip);
                    let (x, r) = (show.0 + p(14), show.0 + show.2);
                    let mid = show.1 + show.3 / 2;
                    let gap = p(n * 96 / 72) * 13 / 10;
                    for (i, s) in ["let total = 0O + 1lI;", "if (a != b) { return \"ok\" }"]
                        .iter()
                        .enumerate()
                    {
                        let y = mid + gap * (i as i32 - 1);
                        chrome::text(dc, f, s, x, y, r, y + gap, c.ink, false);
                    }
                    SelectClipRgn(dc, null_mut());
                    DeleteObject(clip);
                    DeleteObject(f);
                }
                WM_DRAWITEM => {
                    let item = &*(l as *const DRAWITEMSTRUCT);
                    if item.CtlID as usize == LIST {
                        draw_row(item, 0, true);
                        return Some(1);
                    }
                }
                WM_COMMAND => {
                    let (id, event) = (a & 65535, a >> 16);
                    let list = GetDlgItem(h, LIST as _);
                    match (id, event) {
                        (LIST, 2) => {
                            PostMessageW(h, WM_COMMAND, IDOK as _, 0);
                        }
                        (LIST, 1) | (NUMBER, 0x300) => {}
                        (LESS | MORE, 0) => step(h, id, SIZES),
                        (FIRST, 0) => {
                            let on = !is_on(h, FIRST);
                            toggle(h, FIRST, on);
                            fill_list(list, &even(on), &chosen.borrow().0);
                        }
                        _ => return None,
                    }
                    let name = picked(list);
                    if !name.is_empty() {
                        *chosen.borrow_mut() = (name, number(h, SIZES));
                    }
                    let r = RECT {
                        left: show.0,
                        top: show.1,
                        right: show.0 + show.2,
                        bottom: show.1 + show.3,
                    };
                    InvalidateRect(h, &r, 0);
                    return Some(0);
                }
                _ => {}
            }
            None
        },
    );
    (answer == IDOK).then(|| chosen.into_inner())
}

/// Show every shortcut, and change them.
pub unsafe fn shortcuts(owner: HWND) {
    const ALL: usize = SETUP + 1;
    let p = px;
    let (width, height) = (p(600), p(540));
    let room = width - p(PAD * 2);
    let search = (p(PAD), p(48), room, p(30));
    let list_at = (p(PAD), p(88), room, p(318));
    let row = p(26);
    let (head, font) = UI.with(|u| (u.borrow().skin.head, u.borrow().font));
    let rows = RefCell::new(keys::all());
    // The places in `rows` of what is in the list.
    let seen = RefCell::new(vec![]);
    let current = |h: HWND| -> Option<keys::Row> {
        let i = send(GetDlgItem(h, LIST as _), LB_GETCURSEL, 0, 0);
        let i = *seen.borrow().get(usize::try_from(i).ok()?)?;
        rows.borrow().get::<usize>(i).cloned()
    };
    let words_of = |r: &keys::Row| r.keys.map(keys::shown).unwrap_or_default();
    // Say what is special about the chosen row.
    let describe = |h: HWND| {
        let now = current(h);
        let text = match &now {
            None => "Nothing found".into(),
            Some(r) if r.keys == r.usual => String::new(),
            Some(r) => match r.usual {
                Some(k) => format!("Changed. Usually {}.", keys::shown(k)),
                None => "Changed. Usually without a shortcut.".into(),
            },
        };
        title(GetDlgItem(h, BODY as _), &locale::text(&text));
        let on = |id: usize, on: bool| {
            EnableWindow(GetDlgItem(h, id as _), on as _);
        };
        on(FIRST, now.is_some());
        on(SECOND, now.as_ref().is_some_and(|r| r.keys.is_some()));
        on(SETUP, now.as_ref().is_some_and(|r| r.keys != r.usual));
        on(ALL, rows.borrow().iter().any(|r| r.keys != r.usual));
    };
    // Fill the list, and choose the row with this mark again.
    let fill = |h: HWND, mark: &str, keep: bool| {
        let list = GetDlgItem(h, LIST as _);
        let typed = value(GetDlgItem(h, NUMBER as _)).to_lowercase();
        let hit = |r: &keys::Row| {
            let all =
                format!("{} {} {}", locale::text(&r.group), r.name, words_of(r)).to_lowercase();
            typed.split_whitespace().all(|t| all.contains(t))
        };
        let top = send(list, LB_GETTOPINDEX, 0, 0);
        send(list, WM_SETREDRAW, 0, 0);
        send(list, LB_RESETCONTENT, 0, 0);
        let mut at = None;
        seen.borrow_mut().clear();
        for (i, r) in rows.borrow().iter().enumerate() {
            // A row that was just changed stays, also if it no longer fits the search.
            if !hit(r) && !(keep && r.mark == mark) {
                continue;
            }

            if r.mark == mark {
                at = Some(seen.borrow().len())
            }
            seen.borrow_mut().push(i);
            // Screen readers read this.
            let text = format!("{} > {}  {}", locale::text(&r.group), r.name, words_of(r));
            send(list, LB_ADDSTRING, 0, w(&text).as_ptr() as _);
        }
        send(
            list,
            LB_SETTOPINDEX,
            if at.is_some() { top as _ } else { 0 },
            0,
        );
        send(list, LB_SETCURSEL, at.unwrap_or(0), 0);
        send(list, WM_SETREDRAW, 1, 0);
        InvalidateRect(list, null(), 1);
        describe(h)
    };
    let again = |h: HWND, mark: &str| {
        let new = keys::all();
        *rows.borrow_mut() = new;
        fill(h, mark, true)
    };
    run(
        owner,
        Plan {
            title: "Shortcut mapper",
            size: (width, height),
            tone: None,
            logo: false,
            buttons: &[(IDOK, "Done")],
            focus: NUMBER as _,
        },
        |h| {
            words(
                h,
                "Shortcut mapper",
                head,
                TITLE,
                (p(PAD), p(16), room, p(20)),
            );
            let at = (search.0 + p(10), search.1 + p(7), search.2 - p(20), p(17));
            let field = put(
                h,
                "EDIT",
                "",
                WS_TABSTOP | ES_AUTOHSCROLL as u32,
                NUMBER,
                at,
            );
            send(field, WM_SETFONT, font as _, 0);
            let cue = w("Search for a command or a shortcut");
            send(field, 0x1501, 1, cue.as_ptr() as _);
            menus::field(field);
            list_box(h, list_at, row);
            words(h, "", font, BODY, (p(PAD), p(414), room, p(18)));
            let top = p(442);
            let mut x = p(PAD);
            for (id, label, n) in [
                (FIRST, "Change…", 96),
                (SECOND, "Clear", 84),
                (SETUP, "Reset", 84),
            ] {
                press(h, label, 0, id, (x, top, p(n), p(28)));
                x += p(n + 8);
            }
            let n = p(96);
            press(h, "Reset all", 0, ALL, (width - p(PAD) - n, top, n, p(28)));
            fill(h, "", false);
        },
        &|h, m, a, l| {
            match m {
                WM_PRINTCLIENT => {
                    frame(a as HDC, search);
                    frame(a as HDC, list_at);
                }
                WM_DRAWITEM => {
                    let item = &*(l as *const DRAWITEMSTRUCT);
                    if item.CtlID as usize != LIST {
                        return None;
                    }
                    let c = look();
                    let (dc, r) = (item.hDC, item.rcItem);
                    rect(dc, r.left, r.top, r.right, r.bottom, c.rail);
                    let at = seen.borrow().get(item.itemID as usize).copied();
                    let all = rows.borrow();
                    let Some(row) = at.and_then(|i: usize| all.get(i)) else {
                        return Some(1);
                    };
                    let on = item.itemState & 1 != 0;
                    if on {
                        let n = p(4);
                        chrome::round(dc, r.left, r.top, r.right, r.bottom, n, c.active, c.active);
                    }
                    SetBkMode(dc, TRANSPARENT as _);
                    let keys = words_of(row);
                    let edge = r.right - p(10);
                    let left = edge - chrome::extent(dc, font, &keys);
                    let (x, y) = (r.left + p(10), r.top);
                    let name = x + p(78);
                    let group = locale::text(&row.group);
                    chrome::text(dc, font, &group, x, y, name, r.bottom, c.sub, false);
                    let ink = if on { c.accent } else { c.ink };
                    let end = left - p(12);
                    chrome::text(dc, font, &row.name, name, y, end, r.bottom, ink, false);
                    let ink = if row.keys == row.usual {
                        c.sub
                    } else {
                        c.accent
                    };
                    chrome::text(dc, font, &keys, left, y, edge, r.bottom, ink, false);
                    return Some(1);
                }
                KEY => {
                    let list = GetDlgItem(h, LIST as _);
                    let focus = GetFocus();
                    let typing = focus == GetDlgItem(h, NUMBER as _);
                    match a as u16 {
                        VK_RETURN if typing || focus == list => {
                            PostMessageW(h, WM_COMMAND, FIRST, 0);
                        }
                        VK_DELETE if focus == list => {
                            PostMessageW(h, WM_COMMAND, SECOND, 0);
                        }
                        VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT if typing => {
                            send(list, WM_KEYDOWN, a, 0);
                            describe(h)
                        }
                        _ => return None,
                    }
                    return Some(0);
                }
                WM_COMMAND => {
                    let (id, event) = (a & 65535, a >> 16);
                    match (id, event) {
                        (NUMBER, 0x300) => {
                            let mark = current(h).map_or(String::new(), |r| r.mark);
                            fill(h, &mark, false)
                        }
                        (LIST, 1) => describe(h),
                        (FIRST, 0) | (LIST, 2) => {
                            if let Some(r) = current(h) {
                                if let Some(k) = press_keys(h, &r) {
                                    keys::assign(&r, Some(k));
                                    again(h, &r.mark)
                                }
                            }
                        }
                        (SECOND, 0) => {
                            if let Some(r) = current(h).filter(|r| r.keys.is_some()) {
                                keys::assign(&r, None);
                                again(h, &r.mark)
                            }
                        }
                        (SETUP, 0) => {
                            if let Some(r) = current(h) {
                                let used = r.usual.map_or(vec![], |k| keys::others(&r, k));
                                if used.is_empty() || take(h, &r, &used) {
                                    keys::assign(&r, r.usual);
                                    again(h, &r.mark)
                                }
                            }
                        }
                        (ALL, 0) => {
                            let sure = confirm(
                                h,
                                Tone::Ask,
                                "Reset all shortcuts?",
                                "Every shortcut goes back to what it was when you installed SwiftPad.",
                                "Reset all",
                                "Cancel",
                            );
                            if sure {
                                let mark = current(h).map_or(String::new(), |r| r.mark);
                                keys::reset();
                                again(h, &mark)
                            }
                        }
                        _ => return None,
                    }
                    return Some(0);
                }
                _ => {}
            }
            None
        },
    );
}
fn names(rows: &[keys::Row]) -> String {
    let all: Vec<_> = rows.iter().map(|r| r.name.as_str()).collect();
    all.join(", ")
}
unsafe fn take(h: HWND, row: &keys::Row, used: &[keys::Row]) -> bool {
    let keys = row.usual.map(keys::shown).unwrap_or_default();
    let body = format!("{} loses this shortcut.", names(used));
    let title = format!("{keys} is in use");
    confirm(h, Tone::Ask, &title, &body, "Reset anyway", "Cancel")
}
/// Wait for someone to press the new keys for a command.
unsafe fn press_keys(owner: HWND, row: &keys::Row) -> Option<keys::Keys> {
    let p = px;
    let (width, height) = (p(440), p(224));
    let room = width - p(PAD * 2);
    let field = (p(PAD), p(50), room, p(38));
    let (head, font) = UI.with(|u| (u.borrow().skin.head, u.borrow().font));
    let chosen: Cell<Option<keys::Keys>> = Cell::new(None);
    let name = locale::fill("Shortcut for {}", &[&row.name]);
    let answer = run(
        owner,
        Plan {
            title: &name,
            size: (width, height),
            tone: None,
            logo: false,
            buttons: &[(IDOK, "Save"), (IDCANCEL, "Cancel")],
            focus: NUMBER as _,
        },
        |h| {
            words(h, &name, head, TITLE, (p(PAD), p(16), room, p(20)));
            let now = row.keys.map(keys::shown).unwrap_or_default();
            let style = WS_TABSTOP | (ES_CENTER | ES_READONLY) as u32;
            let at = (field.0 + p(10), field.1 + p(11), field.2 - p(20), p(17));
            let c = put(h, "EDIT", &now, style, NUMBER, at);
            send(c, WM_SETFONT, font as _, 0);
            let body =
                "Press the keys you want. Esc counts as well, so use the Cancel button to leave.";
            words(h, body, font, BODY, (p(PAD), p(100), room, p(56)));
        },
        &|h, m, a, l| {
            match m {
                WM_PRINTCLIENT => frame(a as HDC, field),
                WM_CTLCOLORSTATIC if GetDlgCtrlID(l as HWND) as usize == NUMBER => {
                    let c = look();
                    SetTextColor(a as _, rgb(c.ink));
                    SetBkColor(a as _, rgb(c.rail));
                    SetDCBrushColor(a as _, rgb(c.rail));
                    return Some(GetStockObject(DC_BRUSH) as _);
                }
                KEY if GetFocus() == GetDlgItem(h, NUMBER as _) => {
                    let down = |k: i32| (GetKeyState(k) < 0) as u8;
                    let keys = keys::plain([down(17), down(18), down(16), a as u8]);
                    // Enter saves, and Tab goes to the buttons.
                    let plain = keys[0] == 0 && keys[1] == 0 && matches!(a, 9 | 13);
                    // AltGr types characters. The others do nothing until another key follows.
                    let alt_gr = keys[0] != 0 && down(0xa5) != 0;
                    if plain || alt_gr || matches!(a, 16..=18 | 20 | 91 | 92 | 144 | 229) {
                        return None;
                    }
                    let no = keys::refuse(keys);
                    chosen.set(no.is_empty().then_some(keys));
                    let text = if no.is_empty() {
                        let used = keys::others(row, keys);
                        if !used.is_empty() {
                            let (has, loses) = if used.len() == 1 {
                                ("has", "loses")
                            } else {
                                ("have", "lose")
                            };
                            let all = names(&used);
                            format!("{all} {has} this shortcut now, and {loses} it when you save.")
                        } else if keys::menu_of(keys) {
                            "This opens a menu now, and no longer does when you save.".into()
                        } else {
                            "Nothing else uses this shortcut.".into()
                        }
                    } else {
                        no.into()
                    };
                    title(GetDlgItem(h, NUMBER as _), &keys::shown(keys));
                    title(GetDlgItem(h, BODY as _), &locale::text(&text));
                    return Some(0);
                }
                _ => {}
            }
            None
        },
    );
    chosen.get().filter(|_| answer == IDOK)
}

pub struct Job {
    pub dc: HDC,
    pub selection: bool,
    /// How often to send the text, for printers that can't repeat it.
    pub repeat: i32,
}
unsafe fn printers() -> Vec<String> {
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut need, mut count) = (0, 0);
    late::EnumPrintersW(flags, null(), 4, null_mut(), 0, &mut need, &mut count);
    // u64 keeps the records aligned.
    let mut b = vec![0u64; need as usize / 8 + 1];
    let to = b.as_mut_ptr().cast();
    if need == 0 || late::EnumPrintersW(flags, null(), 4, to, need, &mut need, &mut count) == 0 {
        return vec![];
    }
    let rows = std::slice::from_raw_parts(b.as_ptr().cast::<PRINTER_INFO_4W>(), count as usize);
    let mut v: Vec<_> = rows
        .iter()
        .map(|r| {
            let n = (0..).take_while(|&i| *r.pPrinterName.add(i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(r.pPrinterName, n))
        })
        .collect();
    v.sort_by_key(|n| n.to_lowercase());
    v
}
unsafe fn usual() -> String {
    let mut b = [0u16; 512];
    let mut n = b.len() as u32;
    if late::GetDefaultPrinterW(b.as_mut_ptr(), &mut n) == 0 {
        return String::new();
    }
    frombuf(&b).to_string_lossy().into_owned()
}
/// The printer's settings, changed in its own window when `ask` is set.
unsafe fn settings(h: HWND, name: &str, now: Option<&[u64]>, ask: bool) -> Option<Vec<u64>> {
    let name = w(name);
    let mut p = zeroed();
    if late::OpenPrinterW(name.as_ptr(), &mut p, null()) == 0 {
        return None;
    }
    let n = late::DocumentPropertiesW(h, p, name.as_ptr(), null_mut(), null(), 0);
    let mut out = None;
    if n > 0 {
        let mut b = vec![0u64; n as usize / 8 + 1];
        let from = now.map_or(null(), |v| v.as_ptr().cast());
        let mut mode = DM_OUT_BUFFER;
        if now.is_some() {
            mode |= DM_IN_BUFFER
        }
        if ask {
            mode |= DM_IN_PROMPT
        }
        let done =
            late::DocumentPropertiesW(h, p, name.as_ptr(), b.as_mut_ptr().cast(), from, mode as _);
        if done == IDOK {
            out = Some(b)
        }
    }
    late::ClosePrinter(p);
    out
}
const COPIES: (i32, i32) = (1, 99);
/// Pick a printer and what to print.
pub unsafe fn print(owner: HWND, name: &str, selected: bool) -> Option<Job> {
    let all = printers();
    if all.is_empty() {
        tell(
            owner,
            Tone::Info,
            "No printer found",
            "Add one in Windows Settings under Bluetooth & devices > Printers & scanners.",
        );
        return None;
    }
    let names: Vec<&str> = all.iter().map(String::as_str).collect();
    let p = px;
    let (width, height) = (p(440), p(344));
    let room = width - p(PAD * 2);
    let list_at = (p(PAD), p(72), room, p(124));
    let (font, head) = UI.with(|u| (u.borrow().font, u.borrow().skin.head));
    // The chosen printer, its settings, what to print and how often.
    let set: RefCell<(String, Option<Vec<u64>>)> = RefCell::new((usual(), None));
    let what = Cell::new((selected, 1));
    let answer = run(
        owner,
        Plan {
            title: "Print",
            size: (width, height),
            tone: None,
            logo: false,
            buttons: &[(IDOK, "Print"), (IDCANCEL, "Cancel")],
            focus: IDOK,
        },
        |h| {
            words(h, "Print", head, TITLE, (p(PAD), p(18), room, p(20)));
            let c = words(h, name, font, BODY, (p(PAD), p(42), room, p(18)));
            shorten(c);
            let list = list_box(h, list_at, p(28));
            fill_list(list, &names, &set.borrow().0);
            let at = |i: i32| (p(PAD + i * 98), p(208), p(92), p(28));
            press(h, "Whole file", TOGGLE, FIRST, at(0));
            press(h, "Selection", TOGGLE, SECOND, at(1));
            toggle(h, FIRST, !selected);
            toggle(h, SECOND, selected);
            EnableWindow(GetDlgItem(h, SECOND as _), selected as _);
            let x = width - p(PAD + 104);
            let n = broad("Copies").max(p(46));
            words(h, "Copies", font, LABEL, (x - n - p(4), p(213), n, p(18)));
            stepper(h, x, p(208), 1);
            let n = (broad("Printer settings") + p(24)).max(p(124));
            let at = (p(PAD), p(248), n, p(28));
            press(h, "Printer settings", 0, SETUP, at);
        },
        &|h, m, a, l| {
            match m {
                WM_PRINTCLIENT => {
                    frame(a as _, list_at);
                    let x = width - p(PAD + 104);
                    frame(a as _, (x + p(32), p(208), p(40), p(28)));
                }
                WM_DRAWITEM => {
                    let item = &*(l as *const DRAWITEMSTRUCT);
                    if item.CtlID as usize == LIST {
                        draw_row(item, 0xe749, false);
                        return Some(1);
                    }
                }
                WM_COMMAND => {
                    let (id, event) = (a & 65535, a >> 16);
                    match (id, event) {
                        (LIST, 1) => {
                            let name = picked(GetDlgItem(h, LIST as _));
                            if set.borrow().0 != name {
                                *set.borrow_mut() = (name, None);
                            }
                        }
                        (FIRST | SECOND, 0) => {
                            toggle(h, FIRST, id == FIRST);
                            toggle(h, SECOND, id == SECOND);
                        }
                        (LESS | MORE, 0) => step(h, id, COPIES),
                        (NUMBER, 0x300) => {}
                        (SETUP, 0) => {
                            let (name, now) = set.borrow().clone();
                            let now = now.or_else(|| settings(h, &name, None, false));
                            if let Some(v) = settings(h, &name, now.as_deref(), true) {
                                set.borrow_mut().1 = Some(v)
                            }
                        }
                        _ => return None,
                    }
                    what.set((is_on(h, SECOND), number(h, COPIES)));
                    return Some(0);
                }
                _ => {}
            }
            None
        },
    );
    if answer != IDOK {
        return None;
    }
    let (name, mode) = set.into_inner();
    let (selection, copies) = what.get();
    let mut mode = mode.or_else(|| settings(owner, &name, None, false));
    let mut repeat = copies;
    let wname = w(&name);
    if let Some(b) = &mut mode {
        let d = &mut *b.as_mut_ptr().cast::<DEVMODEW>();
        let most = late::DeviceCapabilitiesW(wname.as_ptr(), null(), DC_COPIES as _, null_mut(), d);
        if most >= copies {
            d.dmFields |= DM_COPIES;
            d.Anonymous1.Anonymous1.dmCopies = copies as _;
            repeat = 1;
        }
    }
    let dc = CreateDCW(
        w("WINSPOOL").as_ptr(),
        wname.as_ptr(),
        null(),
        mode.as_ref().map_or(null(), |b| b.as_ptr().cast()),
    );
    if dc.is_null() {
        tell(
            owner,
            Tone::Fail,
            "Couldn't open the printer",
            &format!("{name} isn't available right now."),
        );
        return None;
    }
    Some(Job {
        dc,
        selection,
        repeat,
    })
}

/// Windows' current folder picker. Its interface is called by position because
/// windows-sys leaves out COM interfaces.
pub unsafe fn folder(h: HWND) -> Option<PathBuf> {
    type Object = *mut *const [*const std::ffi::c_void; 21];
    const CLASS: windows_sys::core::GUID =
        windows_sys::core::GUID::from_u128(0xdc1c5a9c_e88a_4dde_a5a1_60f82a20aef7);
    const DIALOG: windows_sys::core::GUID =
        windows_sys::core::GUID::from_u128(0xd57c7288_d4ad_4768_be02_9d969532d960);
    type Plain = unsafe extern "system" fn(Object) -> u32;
    type Show = unsafe extern "system" fn(Object, HWND) -> i32;
    type Set = unsafe extern "system" fn(Object, u32) -> i32;
    type Text = unsafe extern "system" fn(Object, *const u16) -> i32;
    type Item = unsafe extern "system" fn(Object, *mut Object) -> i32;
    type Name = unsafe extern "system" fn(Object, u32, *mut *mut u16) -> i32;
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        late::CoInitializeEx(null(), COINIT_APARTMENTTHREADED as _);
    });
    let sorry = |code: i32| {
        // Choosing Cancel counts as an error too.
        if code as u32 != 0x800704c7 {
            let e = std::io::Error::from_raw_os_error(code);
            let head = "Couldn't open the folder picker";
            tell(h, Tone::Fail, head, &e.to_string());
        }
    };
    let mut d: Object = null_mut();
    let made = late::CoCreateInstance(
        &CLASS,
        null_mut(),
        CLSCTX_INPROC_SERVER,
        &DIALOG,
        (&raw mut d).cast(),
    );
    if made < 0 {
        sorry(made);
        return None;
    }
    let call = |i: usize| (**d)[i];
    // Folders only, and only real ones on disk.
    transmute::<_, Set>(call(9))(d, 0x20 | 0x40);
    transmute::<_, Text>(call(17))(d, w("Open a folder in SwiftPad").as_ptr());
    transmute::<_, Text>(call(18))(d, w("Open folder").as_ptr());
    let mut path = None;
    let mut item: Object = null_mut();
    let shown = transmute::<_, Show>(call(3))(d, h);
    if shown < 0 {
        sorry(shown);
    } else if transmute::<_, Item>(call(20))(d, &mut item) >= 0 {
        let mut s = null_mut();
        if transmute::<_, Name>((**item)[5])(item, 0x80058000, &mut s) >= 0 {
            let n = (0..).take_while(|&i| *s.add(i) != 0).count();
            path = Some(OsString::from_wide(std::slice::from_raw_parts(s, n)).into());
            late::CoTaskMemFree(s.cast());
        }
        transmute::<_, Plain>((**item)[2])(item);
    }
    transmute::<_, Plain>(call(2))(d);
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "needs the Microsoft Print to PDF printer"]
    fn printer() {
        unsafe {
            let name = "Microsoft Print to PDF";
            assert!(printers().iter().any(|p| p == name));
            let mode = settings(null_mut(), name, None, false).unwrap();
            let d = &*mode.as_ptr().cast::<DEVMODEW>();
            assert!(
                d.dmSize > 0 && size_of_val(&mode[..]) >= (d.dmSize + d.dmDriverExtra) as usize
            );
            assert!(settings(null_mut(), name, Some(&mode), false).is_some());
            let dc = CreateDCW(
                w("WINSPOOL").as_ptr(),
                w(name).as_ptr(),
                null(),
                mode.as_ptr().cast(),
            );
            assert!(!dc.is_null());
            DeleteDC(dc);
        }
    }
    #[test]
    fn font_list() {
        let all = unsafe { fonts() };
        assert!(all.iter().any(|f| f.0 == "Consolas" && f.1));
        assert!(all.iter().any(|f| f.0 == "Segoe UI" && !f.1));
        assert!(all.iter().all(|f| !f.0.starts_with('@')));
    }
}
