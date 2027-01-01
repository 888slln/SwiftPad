//! Draws popup menus in SwiftPad's style. They stay real Windows menus, so the
//! keyboard and screen readers work as usual.
use super::*;
use windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable;

const GUTTER: i32 = 30;
const ROW: i32 = 25;
const GAP: i32 = 9;
/// The sample of a theme, at the right of its row. It is lower than the row, so the rows
/// keep their height.
const SAMPLE: (i32, i32) = (46, 15);
/// Asks a menu window to paint its frame again.
const FRAME: u32 = WM_APP + 40;
/// One menu row. Screen readers expect the first three fields.
#[repr(C)]
struct Row {
    sign: u32,
    len: u32,
    text: *const u16,
    wide: Vec<u16>,
    kind: u32,
    sub: bool,
}
impl Row {
    /// The label without its shortcut, and the shortcut.
    fn parts(&self) -> (String, String) {
        let s = String::from_utf16_lossy(&self.wide[..self.len as usize]);
        let (a, b) = s.split_once('\t').unwrap_or((&s, ""));
        (a.replace("&&", "&"), b.into())
    }
    fn line(&self) -> bool {
        self.kind & MFT_SEPARATOR != 0
    }
}
// Boxed because Windows keeps a pointer to each row while the menu is open.
#[allow(clippy::vec_box)]
type Rows = Vec<Box<Row>>;
thread_local! {
    static ROWS: RefCell<Rows> = const { RefCell::new(Vec::new()) };
    /// A menu window that was just made and still has the standard frame.
    static FRESH: std::cell::Cell<HWND> = const { std::cell::Cell::new(null_mut()) };
}

unsafe fn dress(m: HMENU, rows: &mut Rows) {
    for i in 0..GetMenuItemCount(m).max(0) as u32 {
        let mut wide = vec![0u16; 1024];
        let mut d: MENUITEMINFOW = zeroed();
        d.cbSize = size_of::<MENUITEMINFOW>() as _;
        d.fMask = MIIM_FTYPE | MIIM_STRING | MIIM_SUBMENU;
        d.dwTypeData = wide.as_mut_ptr();
        d.cch = wide.len() as _;
        if GetMenuItemInfoW(m, i, 1, &mut d) == 0 || d.fType & MFT_OWNERDRAW != 0 {
            continue;
        }
        let kind = d.fType;
        let len = if kind & MFT_SEPARATOR != 0 { 0 } else { d.cch };
        wide.truncate(len as usize);
        wide.push(0);
        let row = Box::new(Row {
            sign: 0xaa0df00d,
            len,
            text: wide.as_ptr(),
            wide,
            kind,
            sub: !d.hSubMenu.is_null(),
        });
        d.fMask = MIIM_FTYPE | MIIM_DATA;
        d.fType = kind | MFT_OWNERDRAW;
        d.dwItemData = &raw const *row as usize;
        SetMenuItemInfoW(m, i, 1, &d);
        rows.push(row);
        if !d.hSubMenu.is_null() {
            dress(d.hSubMenu, rows);
        }
    }
}
/// Turn the rows back into plain text, which the rest of the code expects.
unsafe fn strip(m: HMENU) {
    for i in 0..GetMenuItemCount(m).max(0) as u32 {
        let mut d: MENUITEMINFOW = zeroed();
        d.cbSize = size_of::<MENUITEMINFOW>() as _;
        d.fMask = MIIM_FTYPE | MIIM_DATA | MIIM_SUBMENU;
        if GetMenuItemInfoW(m, i, 1, &mut d) == 0 || d.fType & MFT_OWNERDRAW == 0 {
            continue;
        }
        let row = &*(d.dwItemData as *const Row);
        d.fType = row.kind;
        d.dwItemData = 0;
        d.fMask = MIIM_FTYPE | MIIM_DATA;
        SetMenuItemInfoW(m, i, 1, &d);
        if !row.line() {
            d.fMask = MIIM_STRING;
            d.dwTypeData = row.text as _;
            SetMenuItemInfoW(m, i, 1, &d);
        }
        if !d.hSubMenu.is_null() {
            strip(d.hSubMenu);
        }
    }
}
/// Take over the frame of a menu window.
unsafe fn adopt(popup: HWND) {
    let mark = w("SwiftPadMenu");
    if !popup.is_null() && GetPropW(popup, mark.as_ptr()).is_null() {
        SetPropW(popup, mark.as_ptr(), popup);
        hook::add(popup, edge, 1, 0);
        sheet::soften(popup, false);
        // The menu gets this once it is on the screen.
        PostMessageW(popup, FRAME, 0, 0);
        RedrawWindow(popup, null(), null_mut(), RDW_FRAME | RDW_INVALIDATE);
    }
}
/// Menus that fade in are drawn on a bitmap first, so their rows don't tell which
/// window they are in. This notes each menu window, and `measure` takes it over. That
/// happens before it shows, but after Windows has finished making it.
unsafe extern "system" fn made(code: i32, a: usize, l: isize) -> isize {
    if code == HCBT_CREATEWND as i32 {
        let mut name = [0u16; 16];
        let n = GetClassNameW(a as HWND, name.as_mut_ptr(), 16).max(0) as usize;
        if String::from_utf16_lossy(&name[..n]) == "#32768" {
            FRESH.set(a as HWND)
        }
    }
    CallNextHookEx(null_mut(), code, a, l)
}
/// Show a menu and return the chosen command, or 0.
pub unsafe fn track(h: HWND, m: HMENU, flags: u32, x: i32, y: i32) -> usize {
    let mut rows = vec![];
    dress(m, &mut rows);
    let c = UI.with(|u| chrome::colors(u.borrow().dark));
    let brush = CreateSolidBrush(rgb(c.rail));
    let mut info: MENUINFO = zeroed();
    info.cbSize = size_of::<MENUINFO>() as _;
    info.fMask = MIM_BACKGROUND | MIM_APPLYTOSUBMENUS;
    info.hbrBack = brush;
    SetMenuInfo(m, &info);
    let outer = ROWS.replace(rows);
    let watch = SetWindowsHookExW(WH_CBT, Some(made), null_mut(), GetCurrentThreadId());
    let id = TrackPopupMenu(
        m,
        // A menu that fades in shows the standard frame until the pointer moves over it.
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NOANIMATION | flags,
        x,
        y,
        0,
        h,
        null(),
    ) as usize;
    UnhookWindowsHookEx(watch);
    FRESH.set(null_mut());
    strip(m);
    ROWS.set(outer);
    info.hbrBack = null_mut();
    SetMenuInfo(m, &info);
    DeleteObject(brush);
    id
}
pub unsafe fn measure(item: &mut MEASUREITEMSTRUCT) {
    adopt(FRESH.replace(null_mut()));
    let row = &*(item.itemData as *const Row);
    if row.line() {
        item.itemHeight = px(GAP) as _;
        return;
    }
    let (label, key) = row.parts();
    let f = UI.with(|u| u.borrow().font);
    let dc = GetDC(null_mut());
    let mut n = chrome::extent(dc, f, &label) + px(GUTTER + 26);
    if !key.is_empty() {
        n += chrome::extent(dc, f, &key) + px(24)
    }
    if themes::sample(item.itemID as _).is_some() {
        n += px(SAMPLE.0 + 6)
    }
    ReleaseDC(null_mut(), dc);
    item.itemWidth = n.clamp(px(150), px(560)) as _;
    item.itemHeight = px(ROW) as _;
}
pub unsafe fn draw(item: &DRAWITEMSTRUCT) {
    let row = &*(item.itemData as *const Row);
    let (dc, r) = (item.hDC, item.rcItem);
    adopt(FRESH.replace(null_mut()));
    adopt(WindowFromDC(dc));
    let p = px;
    UI.with(|v| {
        let u = v.borrow();
        let c = chrome::colors(u.dark);
        rect(dc, r.left, r.top, r.right, r.bottom, c.rail);
        let mid = (r.top + r.bottom) / 2;
        if row.line() {
            rect(dc, r.left + p(8), mid, r.right - p(8), mid + 1, c.line);
            return;
        }
        let off = item.itemState & 6 != 0;
        let on = item.itemState & 8 != 0;
        if item.itemState & 1 != 0 && !off {
            let (a, b) = (r.left + p(3), r.right - p(3));
            chrome::round(dc, a, r.top, b, r.bottom, p(4), c.active, c.active);
        }
        let ink = if off {
            chrome::blend(c.rail, c.sub, 130)
        } else {
            c.ink
        };
        let soft = if off { ink } else { c.sub };
        SetBkMode(dc, TRANSPARENT as _);
        if on {
            let tick = if off { ink } else { c.accent };
            chrome::glyph(dc, u.skin.mini, 0xe73e, r.left + p(17), mid, tick);
        }
        let (label, key) = row.parts();
        let mut right = r.right - p(12);
        if row.sub {
            chrome::glyph(dc, u.skin.mini, 0xe76c, r.right - p(14), mid, soft);
            right -= p(12);
        }
        if !key.is_empty() {
            let left = right - chrome::extent(dc, u.font, &key);
            chrome::text(dc, u.font, &key, left, r.top, right, r.bottom, soft, false);
            right = left - p(12);
        }
        if let Some([back, colors @ ..]) = themes::sample(item.itemID as _) {
            let (left, top) = (right - p(SAMPLE.0), mid - p(SAMPLE.1) / 2);
            let bottom = top + p(SAMPLE.1);
            let frame = chrome::blend(c.rail, c.ink, 90);
            chrome::round(dc, left, top, right, bottom, p(3), back, frame);
            // Four bars with the same space around each of them.
            let (bar, gap) = (p(7), p(3));
            let used = bar * 4 + gap * 3;
            let mut x = left + (right - left - used) / 2;
            for color in colors {
                rect(dc, x, top + p(4), x + bar, bottom - p(4), color);
                x += bar + gap;
            }
            right = left - p(12);
        }
        let old = SelectObject(dc, u.font);
        SetTextColor(dc, rgb(ink));
        let mut a = RECT {
            left: r.left + p(GUTTER),
            right,
            ..r
        };
        // Long paths lose their middle, so the file name stays readable.
        let cut = if label.contains(":\\") {
            DT_PATH_ELLIPSIS
        } else {
            DT_END_ELLIPSIS
        };
        let flags = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | cut;
        DrawTextW(dc, w(&label).as_ptr(), -1, &mut a, flags);
        SelectObject(dc, old);
    });
    // Windows adds its own arrow afterwards unless the row is clipped out.
    if row.sub {
        ExcludeClipRect(dc, r.left, r.top, r.right, r.bottom);
    }
}
/// Paint the menu's frame, which Windows would draw in its own colours.
unsafe extern "system" fn edge(h: HWND, m: u32, a: usize, l: isize, _: usize, _: usize) -> isize {
    let dc = match m {
        WM_NCPAINT => GetWindowDC(h),
        WM_PRINT => a as HDC,
        FRAME => {
            let now = RDW_FRAME | RDW_INVALIDATE | RDW_UPDATENOW;
            RedrawWindow(h, null(), null_mut(), now);
            return 0;
        }
        WM_NCDESTROY => {
            RemovePropW(h, w("SwiftPadMenu").as_ptr());
            return hook::next(h, m, a, l);
        }
        _ => return hook::next(h, m, a, l),
    };
    let done = if m == WM_PRINT {
        hook::next(h, m, a, l)
    } else {
        0
    };
    let c = UI.with(|u| chrome::colors(u.borrow().dark));
    let (mut outer, mut inner): (RECT, RECT) = zeroed();
    GetWindowRect(h, &mut outer);
    GetClientRect(h, &mut inner);
    let mut at = POINT { x: 0, y: 0 };
    ClientToScreen(h, &mut at);
    let (x, y) = (at.x - outer.left, at.y - outer.top);
    let (width, height) = (outer.right - outer.left, outer.bottom - outer.top);
    let (r, b) = (x + inner.right, y + inner.bottom);
    for s in [
        (0, 0, width, y),
        (0, b, width, height),
        (0, y, x, b),
        (r, y, width, b),
    ] {
        rect(dc, s.0, s.1, s.2, s.3, c.rail);
    }
    let brush = CreateSolidBrush(rgb(c.line));
    let all = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    FrameRect(dc, &all, brush);
    DeleteObject(brush);
    if m == WM_NCPAINT {
        ReleaseDC(h, dc);
    }
    done
}
/// Typing a letter picks the row that starts with it, or moves between several.
pub unsafe fn letter(code: u32, m: HMENU) -> isize {
    let Some(want) = char::from_u32(code).map(|c| c.to_ascii_lowercase()) else {
        return 0;
    };
    let mut hits = vec![];
    let mut now = -1;
    for i in 0..GetMenuItemCount(m) {
        let mut d: MENUITEMINFOW = zeroed();
        d.cbSize = size_of::<MENUITEMINFOW>() as _;
        d.fMask = MIIM_DATA | MIIM_STATE | MIIM_FTYPE;
        if GetMenuItemInfoW(m, i as _, 1, &mut d) == 0 || d.fType & MFT_OWNERDRAW == 0 {
            continue;
        }
        if d.fState & MFS_HILITE != 0 {
            now = i
        }
        let row = &*(d.dwItemData as *const Row);
        let first = row.parts().0.chars().next();
        if d.fState & MFS_DISABLED == 0 && first.map(|c| c.to_ascii_lowercase()) == Some(want) {
            hits.push(i)
        }
    }
    match hits[..] {
        [] => 0,
        // MNC_EXECUTE and MNC_SELECT.
        [i] => (2 << 16 | i) as _,
        _ => {
            let i = hits.iter().find(|&&i| i > now).unwrap_or(&hits[0]);
            (3 << 16 | i) as _
        }
    }
}
/// The window menu, for a right-click on the title row or Alt+Space.
pub unsafe fn window(h: HWND, at: Option<(i32, i32)>) {
    let full = IsZoomed(h) != 0;
    let m = build(
        &[
            (SC_RESTORE as _, "Restore"),
            (SC_MOVE as _, "Move"),
            (SC_SIZE as _, "Size"),
            (SC_MINIMIZE as _, "Minimize"),
            (SC_MAXIMIZE as _, "Maximize"),
            (0, ""),
            (SC_CLOSE as _, "Close\tAlt+F4"),
        ],
        &[],
    );
    for (id, on) in [
        (SC_RESTORE, full),
        (SC_MOVE, !full),
        (SC_SIZE, !full),
        (SC_MAXIMIZE, !full),
    ] {
        EnableMenuItem(m, id, if on { MF_ENABLED } else { MF_GRAYED });
    }
    let (x, y) = at.unwrap_or_else(|| {
        let mut p = POINT {
            x: px(6),
            y: px(chrome::BAR),
        };
        ClientToScreen(h, &mut p);
        (p.x, p.y)
    });
    let id = track(h, m, 0, x, y);
    DestroyMenu(m);
    if id != 0 {
        PostMessageW(h, WM_SYSCOMMAND, id, 0);
    }
}
/// Give a text field SwiftPad's right-click menu.
pub unsafe fn field(h: HWND) {
    hook::add(h, field_proc, 2, 0);
}
unsafe extern "system" fn field_proc(
    h: HWND,
    m: u32,
    a: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if m != WM_CONTEXTMENU {
        return hook::next(h, m, a, l);
    }
    SetFocus(h);
    let (mut from, mut to) = (0u32, 0u32);
    send(h, 0xb0, &raw mut from as _, &raw mut to as _);
    let some = GetWindowTextLengthW(h) > 0;
    let menu = build(
        &[
            (0x304, "Undo\tCtrl+Z"),
            (0, ""),
            (0x300, "Cut\tCtrl+X"),
            (0x301, "Copy\tCtrl+C"),
            (0x302, "Paste\tCtrl+V"),
            (0x303, "Delete\tDel"),
            (0, ""),
            (0xb1, "Select all\tCtrl+A"),
        ],
        &[],
    );
    for (id, on) in [
        (0x304, send(h, 0xc6, 0, 0) != 0),
        (0x300, from != to),
        (0x301, from != to),
        (0x302, IsClipboardFormatAvailable(13) != 0),
        (0x303, from != to),
        (0xb1, some),
    ] {
        EnableMenuItem(menu, id, if on { MF_ENABLED } else { MF_GRAYED });
    }
    // The menu key has no pointer position, so open under the field.
    let (mut x, mut y) = (l as i16 as i32, (l >> 16) as i16 as i32);
    if l == -1 {
        let mut p = POINT { x: 0, y: size(h).1 };
        ClientToScreen(h, &mut p);
        (x, y) = (p.x, p.y);
    }
    let id = track(GetAncestor(h, GA_ROOT), menu, 0, x, y);
    DestroyMenu(menu);
    match id {
        0 => {}
        0xb1 => {
            send(h, 0xb1, 0, -1);
        }
        _ => {
            send(h, id as _, 0, 0);
        }
    }
    0
}
