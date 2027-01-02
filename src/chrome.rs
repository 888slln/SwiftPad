use super::*;
use std::{borrow::Cow, cell::Cell};
use windows_sys::Win32::UI::Controls::SetWindowTheme;
// Rows, in 96-dpi pixels: menu bar, toolbar, tab strip, editor, status bar.
pub const BAR: i32 = 30;
pub const STRIP: i32 = 61;
pub const TOP: i32 = 89;
pub const FOOT: i32 = 23;
/// Width of the function list.
pub const OUTLINE: i32 = 196;
pub const MENUS: [&str; 12] = [
    "File", "Edit", "Search", "View", "Encoding", "Language", "Settings", "Tools", "Macro",
    "Plugins", "Themes", "Help",
];
const WCLOSE: usize = 911;
const WMAX: usize = 912;
const WMIN: usize = 913;
pub const MENU: usize = 914;
const TABS: usize = 915;
const PATH: usize = 916;
const GRIP: usize = 917;
/// The box that offers a new version.
const OFFER: usize = 113;
const LARGE: usize = 830;
const EOL: usize = 831;
const ENCODING: usize = 834;
const LANGUAGE: usize = 835;
const SELECT: usize = 100_000;
const CLOSE: usize = 200_000;
#[derive(Default)]
pub struct Skin {
    pub panel: i32,
    pub redraw: bool,
    pub small: HFONT,
    pub strong: HFONT,
    pub hero: HFONT,
    /// Popup headlines and their icon.
    pub head: HFONT,
    pub sign: HFONT,
    pub glyph: HFONT,
    pub mini: HFONT,
    pub menu: HMENU,
    /// The menus in it that belong to SwiftPad.
    pub own: [HMENU; MENUS.len()],
    pub large: HMENU,
    pub eol: HMENU,
    pub recent: HMENU,
    pub logo: HICON,
    pub big: HICON,
    pub path: String,
    pub split: bool,
    /// The bar above two compared files, and the width of their overview.
    pub compare: Option<compare::Caption>,
    pub strip: i32,
    pub map: i32,
    /// Width of the function list, its entries, and what to say when empty.
    pub outline: i32,
    pub symbols: Vec<outline::Symbol>,
    pub about: &'static str,
    /// Status bar text. See `Stat`.
    pub stats: Vec<String>,
    pub current: String,
    pub widths: Vec<i32>,
    pub paths: Vec<String>,
    pub recents: Vec<PathBuf>,
    /// Commands drawn as pressed and ticked in menus.
    pub on: Vec<usize>,
    /// Commands that currently have no effect.
    pub off: Vec<usize>,
    pub note: String,
    /// The box for a new version, and its tooltip.
    pub offer: (String, String),
    /// What plugins put in the status bar, until another tab shows.
    pub said: Vec<(usize, String)>,
    /// Buttons of plugins.
    pub extra: Vec<Extra>,
    /// Room that plugins' panels take: left, right, above and below the text.
    pub dock: [i32; 4],
}
/// A toolbar button of a plugin.
pub struct Extra {
    pub id: usize,
    pub icon: HICON,
    pub dark: HICON,
    pub bitmap: HBITMAP,
}
/// Indexes into `Skin::stats`.
pub enum Stat {
    Language,
    Encoding,
    Eol,
    Size,
    Caret,
    Zoom,
    Page,
    Insert,
}
#[derive(Clone, Copy)]
pub struct Colors {
    pub bg: u32,
    pub pane: u32,
    pub sheet: u32,
    pub ink: u32,
    pub sub: u32,
    pub line: u32,
    pub hover: u32,
    pub active: u32,
    pub accent: u32,
    pub purple: u32,
    pub rail: u32,
    pub dark: bool,
}
pub use themes::colors;
pub unsafe fn font(f: &str, n: i32, weight: i32) -> HFONT {
    CreateFontW(
        -px(n),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        w(f).as_ptr(),
    )
}
/// Whether Windows has this font. It quietly picks another one otherwise.
unsafe fn has_font(name: &str) -> bool {
    let f = font(name, 12, 400);
    let dc = GetDC(null_mut());
    let old = SelectObject(dc, f);
    let mut face = [0u16; 64];
    GetTextFaceW(dc, face.len() as i32, face.as_mut_ptr());
    SelectObject(dc, old);
    ReleaseDC(null_mut(), dc);
    DeleteObject(f);
    frombuf(&face).to_string_lossy().eq_ignore_ascii_case(name)
}
/// The font with the icons. Windows 10 only has the older one, which draws the same
/// icons under the same numbers.
unsafe fn icon_font() -> &'static str {
    let new = "Segoe Fluent Icons";
    if has_font(new) {
        new
    } else {
        "Segoe MDL2 Assets"
    }
}
/// Fonts and icons for one display scale.
#[derive(Clone, Copy)]
struct Faces {
    font: HFONT,
    small: HFONT,
    strong: HFONT,
    hero: HFONT,
    head: HFONT,
    sign: HFONT,
    glyph: HFONT,
    mini: HFONT,
    logo: HICON,
    big: HICON,
}
/// The faces for the current scale. Earlier ones are kept, because an open popup may
/// still show them and the window often goes back to the same monitor.
unsafe fn faces() -> Faces {
    let kind = (DPI.get(), locale::chinese());
    if let Some(f) = FACES.with(|v| v.borrow().iter().find(|f| f.0 == kind).map(|f| f.1)) {
        return f;
    }
    let icons = icon_font();
    // Segoe UI has no Chinese characters, and borrows less suitable ones.
    let chinese = "Microsoft YaHei UI";
    let face = if kind.1 && has_font(chinese) {
        chinese
    } else {
        "Segoe UI"
    };
    let f = Faces {
        font: font(face, 12, 400),
        small: font(face, 11, 400),
        strong: font(face, 12, 600),
        hero: font(face, 16, 600),
        head: font(face, 14, 600),
        sign: font(icons, 17, 400),
        glyph: font(icons, 14, 400),
        mini: font(icons, 10, 400),
        logo: icon(16),
        big: icon(40),
    };
    FACES.with(|v| v.borrow_mut().push((kind, f)));
    f
}
/// Draw at another scale from now on. Editors and lists follow in `App::rescaled`.
pub unsafe fn rescale(dpi: i32) {
    let old = DPI.replace(dpi);
    let f = faces();
    if old == dpi && UI.with(|u| u.borrow().font == f.font) {
        return;
    }
    UI.with(|v| {
        let u = &mut *v.borrow_mut();
        u.font = f.font;
        u.side = u.side * dpi / old;
        let s = &mut u.skin;
        (s.small, s.strong, s.hero, s.head) = (f.small, f.strong, f.hero, f.head);
        (s.sign, s.glyph, s.mini) = (f.sign, f.glyph, f.mini);
        (s.logo, s.big) = (f.logo, f.big);
        s.panel = s.panel * dpi / old;
        // The tabs are measured again.
        s.widths.clear();
        s.redraw = true;
        u.status.clear();
    });
}
pub unsafe fn init(scale: i32) {
    DPI.set(scale);
    let panel = px(208);
    let dark = themes::load();
    UI.with(|v| {
        let mut u = v.borrow_mut();
        u.skin.panel = panel;
        u.dark = dark;
    });
    rescale(scale);
    menu_theme(dark);
}
pub unsafe fn icon(n: i32) -> HICON {
    LoadImageW(
        GetModuleHandleW(null()),
        1usize as _,
        IMAGE_ICON,
        px(n),
        px(n),
        LR_DEFAULTCOLOR,
    ) as _
}
/// The menus are made when one is first needed.
pub unsafe fn menu_handle() -> HMENU {
    let made = UI.with(|u| u.borrow().skin.menu);
    if !made.is_null() {
        return made;
    }
    menu();
    prefs::fill_recent();
    UI.with(|u| u.borrow().skin.menu)
}
/// The menu with this place in `MENUS`.
pub unsafe fn own_menu(i: usize) -> HMENU {
    menu_handle();
    UI.with(|u| u.borrow().skin.own[i])
}
/// The menu bar from left to right: id, name and menu. Plugins can add their own.
unsafe fn bar(u: &Ui) -> Vec<(usize, Cow<'static, str>, HMENU)> {
    let s = &u.skin;
    let own = |i: usize| (800 + i, locale::word(MENUS[i]).into(), s.own[i]);
    if !plugin::on() {
        return (0..MENUS.len()).map(own).collect();
    }
    let mut ids = 800 + MENUS.len()..LARGE;
    let menu = |i| {
        let m = GetSubMenu(s.menu, i);
        if m.is_null() {
            return None;
        }
        if let Some(i) = s.own.iter().position(|o| *o == m) {
            return Some(own(i));
        }
        let mut b = [0; 64];
        let n = GetMenuStringW(s.menu, i as _, b.as_mut_ptr(), 64, MF_BYPOSITION);
        let name = String::from_utf16_lossy(&b[..n.max(0) as usize]).replace('&', "");
        Some((ids.next()?, name.into(), m))
    };
    (0..GetMenuItemCount(s.menu)).filter_map(menu).collect()
}
pub unsafe fn theme(h: HWND, d: bool) {
    SetWindowTheme(
        h,
        w(if d { "DarkMode_Explorer" } else { "Explorer" }).as_ptr(),
        null(),
    );
}
/// Make Windows draw popup menus in the matching theme. These uxtheme entry
/// points have ordinals only; without them the menus just stay light.
pub unsafe fn menu_theme(dark: bool) {
    let dll = LoadLibraryExW(
        w("uxtheme.dll").as_ptr(),
        null_mut(),
        LOAD_LIBRARY_SEARCH_SYSTEM32,
    );
    if dll.is_null() {
        return;
    }
    if let Some(f) = GetProcAddress(dll, 135 as *const u8) {
        let mode: unsafe extern "system" fn(i32) -> i32 = transmute(f);
        mode(if dark { 2 } else { 3 });
    }
    if let Some(f) = GetProcAddress(dll, 136 as *const u8) {
        let flush: unsafe extern "system" fn() = transmute(f);
        flush();
    }
}
#[derive(Clone, Copy, Default)]
struct Hit {
    r: RECT,
    id: usize,
}
impl Hit {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.r.left && x < self.r.right && y >= self.r.top && y < self.r.bottom
    }
}
thread_local! {
 pub static DPI:Cell<i32>=const{Cell::new(96)};
 static FACES:RefCell<Vec<((i32,bool),Faces)>>=const{RefCell::new(Vec::new())};
 static HITS:RefCell<Vec<Hit>>=const{RefCell::new(Vec::new())};
 static HOT:Cell<usize>=const{Cell::new(0)};
 static PRESS:Cell<usize>=const{Cell::new(0)};
 static INTRO_HOT:Cell<usize>=const{Cell::new(0)};
 static TIP:Cell<HWND>=const{Cell::new(null_mut())};
 // The menu being tracked: command id, handle, and where the pointer started.
 static OPEN:Cell<usize>=const{Cell::new(0)};
 static OPEN_MENU:Cell<HMENU>=const{Cell::new(null_mut())};
 static OPEN_AT:Cell<(i32,i32)>=const{Cell::new((0,0))};
 static OWNER:Cell<HWND>=const{Cell::new(null_mut())};
 static NEXT:Cell<usize>=const{Cell::new(0)};
 static CHOSEN:Cell<(HMENU,bool)>=const{Cell::new((null_mut(),false))};
 static CLOSED:Cell<(usize,u32)>=const{Cell::new((0,0))};
 static MOVING:Cell<bool>=const{Cell::new(false)};
}
fn area(id: usize, x: i32, y: i32, r: i32, b: i32) {
    HITS.with(|h| {
        h.borrow_mut().push(Hit {
            id,
            r: RECT {
                left: x,
                top: y,
                right: r,
                bottom: b,
            },
        })
    })
}
fn hit(x: i32, y: i32) -> usize {
    HITS.with(|h| {
        h.borrow()
            .iter()
            .rev()
            .find(|item| item.contains(x, y))
            .map_or(0, |a| a.id)
    })
}
fn bounds(id: usize) -> Option<RECT> {
    HITS.with(|v| v.borrow().iter().find(|a| a.id == id).map(|a| a.r))
}
pub unsafe fn round(dc: HDC, x: i32, y: i32, r: i32, b: i32, radius: i32, fill: u32, stroke: u32) {
    if r <= x || b <= y {
        return;
    }
    let a = SelectObject(dc, GetStockObject(DC_BRUSH));
    let p = SelectObject(dc, GetStockObject(DC_PEN));
    SetDCBrushColor(dc, rgb(fill));
    SetDCPenColor(dc, rgb(stroke));
    RoundRect(dc, x, y, r, b, radius * 2, radius * 2);
    SelectObject(dc, p);
    SelectObject(dc, a);
}
pub unsafe fn text(
    dc: HDC,
    f: HFONT,
    s: &str,
    x: i32,
    y: i32,
    r: i32,
    b: i32,
    color: u32,
    center: bool,
) {
    if r <= x || s.is_empty() {
        return;
    }
    let old = SelectObject(dc, f);
    SetTextColor(dc, rgb(color));
    // DrawText could do this too, but its first use takes 4 ms.
    let mut t: Vec<u16> = s.encode_utf16().collect();
    let wide = |t: &[u16]| {
        let mut sz: SIZE = zeroed();
        GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32, &mut sz);
        sz
    };
    let mut sz = wide(&t);
    if sz.cx > r - x {
        let dots = [b'.' as u16; 3];
        let room = (r - x - wide(&dots).cx).max(0);
        let mut n = 0;
        GetTextExtentExPointW(
            dc,
            t.as_ptr(),
            t.len() as i32,
            room,
            &mut n,
            null_mut(),
            &mut sz,
        );
        let mut n = (n as usize).max(1);
        // Never keep half of a character.
        if n > 1 && (0xd800..0xdc00).contains(&t[n - 1]) {
            n -= 1;
        }
        t.truncate(n);
        t.extend(dots);
        sz = wide(&t);
    }
    let left = if center { x + (r - x - sz.cx) / 2 } else { x };
    let top = y + (b - y - sz.cy) / 2;
    let clip = RECT {
        left: x,
        top: y,
        right: r,
        bottom: b,
    };
    ExtTextOutW(
        dc,
        left,
        top,
        ETO_CLIPPED,
        &clip,
        t.as_ptr(),
        t.len() as u32,
        null(),
    );
    SelectObject(dc, old);
}
pub unsafe fn extent(dc: HDC, f: HFONT, s: &str) -> i32 {
    let old = SelectObject(dc, f);
    let mut sz: SIZE = zeroed();
    let t = w(s);
    GetTextExtentPoint32W(dc, t.as_ptr(), (t.len() - 1) as i32, &mut sz);
    SelectObject(dc, old);
    sz.cx
}
/// Tab widths that follow the file names.
pub unsafe fn tab_widths(f: HFONT, tabs: &[String]) -> Vec<i32> {
    let dc = GetDC(null_mut());
    let v = tabs
        .iter()
        .map(|t| (extent(dc, f, t.trim_start_matches("● ")) + px(54)).clamp(px(88), px(210)))
        .collect();
    ReleaseDC(null_mut(), dc);
    v
}
// Three toolbar symbols are missing from the icon font.
const WHITESPACE: u32 = 1;
const GUIDES: u32 = 2;
const MAP: u32 = 3;
const SPLIT: u32 = 4;
const TABLE: u32 = 5;
const FORMAT: u32 = 6;
pub unsafe fn glyph(dc: HDC, f: HFONT, ch: u32, x: i32, y: i32, c: u32) {
    if ch < 32 {
        if ch == WHITESPACE {
            let f = UI.with(|u| u.try_borrow().map_or(null_mut(), |u| u.skin.strong));
            text(
                dc,
                f,
                "¶",
                x - px(9),
                y - px(10),
                x + px(9),
                y + px(9),
                c,
                true,
            );
            return;
        }
        let pen = CreatePen(PS_SOLID, px(1), rgb(c));
        let prev = SelectObject(dc, pen);
        let brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
        let line = |x1: i32, y1: i32, x2: i32, y2: i32| {
            MoveToEx(dc, x + px(x1), y + px(y1), null_mut());
            LineTo(dc, x + px(x2), y + px(y2));
        };
        if ch == GUIDES {
            line(-6, -6, 7, -6);
            line(-1, -2, 7, -2);
            line(-1, 2, 7, 2);
            line(-6, 6, 7, 6);
            for i in [-3, -1, 1, 3] {
                line(-5, i, -4, i);
            }
        } else {
            RoundRect(dc, x - px(7), y - px(6), x + px(7), y + px(6), px(3), px(3));
            if ch == SPLIT {
                line(0, -5, 0, 5);
            } else if ch == TABLE {
                line(-2, -5, -2, 5);
                line(3, -5, 3, 5);
                line(-6, -2, 6, -2);
            } else if ch == FORMAT {
                // A large and a small row of text.
                line(-4, -2, 4, -2);
                line(-4, -1, 4, -1);
                line(-4, 2, 2, 2);
            } else {
                line(2, -5, 2, 5);
                line(-5, -3, 0, -3);
                line(-5, 0, -1, 0);
                line(-5, 3, 0, 3);
            }
        }
        SelectObject(dc, prev);
        SelectObject(dc, brush);
        DeleteObject(pen);
        return;
    }
    let old = SelectObject(dc, f);
    SetTextColor(dc, rgb(c));
    // By glyph number, which needs no text layout.
    let mut n = 0u16;
    GetGlyphIndicesW(dc, &(ch as u16), 1, &mut n, 0);
    let mut sz = zeroed();
    GetTextExtentPointI(dc, &n, 1, &mut sz);
    let (x, y) = (x - px(15), y - px(13));
    let left = x + (px(15) * 2 - sz.cx) / 2;
    let top = y + (px(13) * 2 - sz.cy) / 2;
    ExtTextOutW(dc, left, top, ETO_GLYPH_INDEX, null(), &n, 1, null());
    SelectObject(dc, old);
}
fn file_icon(name: &str, c: Colors) -> (u32, u32) {
    let pick = |dark, light| if c.dark { dark } else { light };
    match name.rsplit('.').next().unwrap_or("") {
        "rs" | "java" | "html" | "htm" | "xml" => (0xe943, pick(0xe9a27a, 0xb64d18)),
        "py" | "toml" | "json" | "yml" | "yaml" | "js" | "ini" => {
            (0xe943, pick(0xdcc078, 0x8a6000))
        }
        "ts" | "css" | "cpp" | "c" | "h" | "cs" | "go" | "ps1" | "sql" => {
            (0xe943, pick(0x82b4f0, 0x2568ae))
        }
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" => (0xeb9f, c.accent),
        "md" | "txt" | "log" | "csv" => (0xe8a5, pick(0x74cbb6, 0x137b6a)),
        _ => (0xe8a5, c.sub),
    }
}
/// Toolbar groups, most useful first: later groups drop out in narrow windows.
const TOOLS: &[&[(usize, u32)]] = &[
    &[(1, 0xe8a5), (2, 0xe838), (4, 0xe74e), (6, 0xea35)],
    &[(2176, 0xe7a7), (2011, 0xe7a6)],
    &[(10, 0xe721), (11, 0xe8ab)],
    &[(2177, 0xe8c6), (2178, 0xe8c8), (2179, 0xe77f)],
    &[(14, 0xe8b7), (374, MAP), (49, SPLIT), (500, 0xe8fd)],
    &[(13, 0xe751), (24, WHITESPACE), (372, GUIDES)],
    &[(2333, 0xe8a3), (2334, 0xe71f)],
    &[(51, 0xe7c8), (52, 0xe768)],
];
fn hint(u: &Ui, id: usize) -> String {
    let s = match id {
        MENU => "Menu  (F10)",
        OFFER => &u.skin.offer.1,
        TABS => "All open tabs",
        1 | 1001 => "New  (Ctrl+N)",
        2 => "Open  (Ctrl+O)",
        4 => "Save  (Ctrl+S)",
        6 => "Save all",
        14 => "Folder panel",
        1014 => "Close folder panel",
        2176 => "Undo  (Ctrl+Z)",
        2011 => "Redo  (Ctrl+Y)",
        2177 => "Cut  (Ctrl+X)",
        2178 => "Copy  (Ctrl+C)",
        2179 => "Paste  (Ctrl+V)",
        10 => "Find  (Ctrl+F)",
        11 => "Replace  (Ctrl+H)",
        13 => "Word wrap",
        24 => "Show whitespace",
        372 => "Indent guides",
        378 => "CSV columns  (F9)",
        395 => "Formatted Markdown  (F9)",
        374 => "Document map",
        500 => "Function list",
        1500 => "Close function list",
        49 => "Split view  (F6)",
        514 => "Stop comparing  (F8)",
        516 => "Next difference  (F7)",
        517 => "Previous difference  (Shift+F7)",
        2333 => "Zoom in  (Ctrl+Plus)",
        2334 => "Zoom out  (Ctrl+Minus)",
        51 if features::recording() => "Stop recording  (Ctrl+Shift+R)",
        51 => "Record macro  (Ctrl+Shift+R)",
        52 => "Play macro  (Ctrl+Shift+P)",
        15 if u.dark => "Light theme",
        15 => "Dark theme",
        1003 => "Open folder  (Ctrl+Shift+O)",
        1043 => "Refresh  (F5)",
        1048 => "Find in files  (Ctrl+Shift+F)",
        PATH => "Filter files  (Ctrl+P)",
        120..=122 => "Show this folder",
        16 => "Previous page  (Alt+Left)",
        17 => "Next page  (Alt+Right)",
        46 => "Jump to page  (Ctrl+J)",
        12 => "Go to line  (Ctrl+G)",
        28 => "Reset zoom",
        393 => "Insert or overwrite  (Insert)",
        ENCODING => "Encoding",
        EOL => "Line endings",
        LANGUAGE => "Language",
        LARGE => "Large file options",
        _ if plugin::owns(id) => return plugin::label(id),
        _ if id >= CLOSE => "Close  (Ctrl+W)",
        _ if id >= SELECT => return u.skin.paths.get(id - SELECT).cloned().unwrap_or_default(),
        _ => "",
    };
    // Some buttons do the same as a menu item.
    let same = match id {
        1001 => 1,
        1003 => 3,
        1043 => 43,
        1048 => 48,
        PATH => 42,
        _ if id >= CLOSE => 7,
        _ => id,
    };
    keys::tip(same, s)
}
/// The background and colour of a toolbar button.
unsafe fn button(dc: HDC, u: &Ui, id: usize, x: i32) -> u32 {
    let c = colors(u.dark);
    let r = x + px(26);
    area(id, x, px(BAR), r, px(STRIP - 1));
    let off = u.skin.off.contains(&id);
    let on = u.skin.on.contains(&id);
    let hot = HOT.get() == id && !off;
    if on || hot {
        let fill = if on || PRESS.get() == id {
            c.active
        } else {
            c.hover
        };
        round(dc, x, px(BAR + 3), r, px(BAR + 27), px(4), fill, fill);
    }
    if off {
        blend(c.bg, c.sub, 95)
    } else if id == 51 && on {
        0xf26074
    } else if on {
        c.accent
    } else if hot {
        c.ink
    } else {
        blend(c.sub, c.ink, 90)
    }
}
unsafe fn tool(dc: HDC, u: &Ui, id: usize, icon: u32, x: i32) {
    let color = button(dc, u, id, x);
    glyph(dc, u.skin.glyph, icon, x + px(13), px(BAR + 15), color);
}
/// A button with a picture that a plugin brought.
unsafe fn picture(dc: HDC, u: &Ui, e: &Extra, x: i32) {
    button(dc, u, e.id, x);
    let (x, y, n) = (x + px(5), px(BAR + 7), px(16));
    let icon = match (e.icon.is_null(), e.dark.is_null()) {
        (_, false) if u.dark => e.dark,
        (true, _) => e.dark,
        _ => e.icon,
    };
    if !icon.is_null() {
        DrawIconEx(dc, x, y, icon, n, n, 0, null_mut(), DI_NORMAL);
        return;
    }
    let mut info: BITMAP = zeroed();
    let size = size_of_val(&info) as i32;
    if GetObjectW(e.bitmap, size, (&raw mut info).cast()) == 0 {
        return;
    }
    let from = CreateCompatibleDC(dc);
    let old = SelectObject(from, e.bitmap);
    // The corner has the colour that stands for nothing.
    let (width, height) = (info.bmWidth, info.bmHeight.abs());
    let clear = GetPixel(from, 0, 0);
    late::TransparentBlt(dc, x, y, n, n, from, 0, 0, width, height, clear);
    SelectObject(from, old);
    DeleteDC(from);
}
pub unsafe fn add_tool(e: Extra) {
    UI.with(|u| {
        let mut u = u.borrow_mut();
        u.skin.extra.retain(|v| v.id != e.id);
        u.skin.extra.push(e);
        u.skin.redraw = true;
        u.status.clear();
    })
}
/// Show a text of a plugin in this part of the status bar.
pub unsafe fn say(h: HWND, part: Stat, text: String) {
    UI.with(|u| {
        let s = &mut u.borrow_mut().skin;
        let part = part as usize;
        if part < s.stats.len() {
            s.stats[part] = text.clone();
        }
        // SwiftPad keeps the caret and the size up to date.
        if !matches!(part, 3 | 4) {
            s.said.retain(|v| v.0 != part);
            s.said.push((part, text));
        }
    });
    let (right, bottom) = size(h);
    let r = RECT {
        left: 0,
        top: bottom - px(FOOT),
        right,
        bottom,
    };
    InvalidateRect(h, &r, 0);
}
pub fn blend(a: u32, b: u32, t: u32) -> u32 {
    let mut c = 0;
    for s in [0, 8, 16] {
        c |= ((((a >> s) & 255) * (255 - t) + ((b >> s) & 255) * t) / 255) << s
    }
    c
}
pub fn panel_open() -> bool {
    UI.with(|v| v.borrow().side > 0)
}
pub fn panel_width() -> i32 {
    UI.with(|v| v.borrow().skin.panel)
}
fn tab_room(u: &Ui, width: i32) -> i32 {
    (width - visible_side(u, width) - px(64)).max(px(60))
}
/// Index of the first tab to draw so that the active tab stays visible.
pub fn first_tab(u: &Ui, widths: &[i32], active: usize, width: i32) -> usize {
    let room = tab_room(u, width);
    let mut first = u.first.min(active);
    while first < active && widths[first..=active].iter().sum::<i32>() > room {
        first += 1;
    }
    while first > 0 && widths[first - 1..].iter().sum::<i32>() <= room {
        first -= 1;
    }
    first
}
unsafe fn header(hwnd: HWND, dc: HDC, u: &Ui, width: i32, h: i32) {
    let c = colors(u.dark);
    let s = &u.skin;
    let p = px;
    HITS.with(|v| v.borrow_mut().clear());
    MOVING.set(false);
    rect(dc, 0, 0, width, h, c.bg);
    // Menu bar and window buttons share the title row.
    let bar = bar(u);
    let sizes = bar.iter().map(|m| extent(dc, u.font, &m.1) + p(14));
    let sizes: Vec<_> = sizes.collect();
    let buttons = width - p(3 * 44);
    let wanted = match &*s.offer.0 {
        "" => 0,
        label => extent(dc, u.font, label) + p(30),
    };
    if wanted > 0 {
        let (x, r) = (buttons - wanted, buttons - p(8));
        let fill = blend(c.bg, c.accent, if HOT.get() == OFFER { 90 } else { 45 });
        round(dc, x, p(4), r, p(BAR - 4), p(4), fill, c.accent);
        text(dc, u.font, &s.offer.0, x, 0, r, p(BAR - 1), c.ink, true);
        area(OFFER, x, 0, r, p(BAR));
    }
    let room = buttons - wanted - p(40);
    if p(32) + sizes.iter().sum::<i32>() <= room {
        DrawIconEx(
            dc,
            p(9),
            p(7),
            s.logo,
            p(16),
            p(16),
            0,
            null_mut(),
            DI_NORMAL,
        );
        let mut x = p(32);
        for ((id, name, _), size) in bar.iter().zip(sizes) {
            let (id, r) = (*id, x + size);
            let hot = OPEN.get() == id || OPEN.get() == 0 && HOT.get() == id;
            if hot {
                round(dc, x, p(4), r, p(BAR - 4), p(4), c.hover, c.hover);
            }
            text(dc, u.font, name, x, 0, r, p(BAR - 1), c.ink, true);
            area(id, x, 0, r, p(BAR));
            x = r;
        }
    } else {
        if HOT.get() == MENU || OPEN.get() == MENU {
            round(dc, p(5), p(4), p(93), p(BAR - 4), p(4), c.hover, c.hover);
        }
        glyph(dc, s.glyph, 0xe700, p(18), p(15), c.ink);
        text(
            dc,
            s.strong,
            "SwiftPad",
            p(33),
            0,
            p(92),
            p(BAR - 1),
            c.ink,
            false,
        );
        area(MENU, p(5), 0, p(93), p(BAR));
    }
    for (i, (id, ic)) in [
        (WCLOSE, 0xe8bb),
        (WMAX, if IsZoomed(hwnd) != 0 { 0xe923 } else { 0xe922 }),
        (WMIN, 0xe921),
    ]
    .into_iter()
    .enumerate()
    {
        let right = width - p(44 * i as i32);
        let hot = HOT.get() == id;
        if hot {
            let fill = if id == WCLOSE { 0xd43952 } else { c.hover };
            rect(dc, right - p(44), 0, right, p(BAR), fill)
        }
        let ink = if hot && id == WCLOSE { 0xffffff } else { c.ink };
        glyph(dc, s.mini, ic, right - p(22), p(15), ink);
        area(id, right - p(44), 0, right, p(BAR))
    }
    // Toolbar.
    let theme = width - p(33);
    tool(dc, u, 15, if u.dark { 0xe706 } else { 0xe708 }, theme);
    let limit = theme - if u.paged { p(250) } else { p(8) };
    let mut x = p(6);
    for (i, group) in TOOLS.iter().enumerate() {
        if x + p(26 * group.len() as i32 + 9) > limit {
            break;
        }
        if i > 0 {
            rect(dc, x + p(4), p(BAR + 7), x + p(5), p(BAR + 23), c.line);
            x += p(9);
        }
        for &(id, ic) in *group {
            tool(dc, u, id, ic, x);
            x += p(26);
        }
    }
    // Only for files that have columns or formatted text.
    for (id, icon) in [(378, TABLE), (395, FORMAT)] {
        if !s.off.contains(&id) && x + p(26 + 9) <= limit {
            rect(dc, x + p(4), p(BAR + 7), x + p(5), p(BAR + 23), c.line);
            tool(dc, u, id, icon, x + p(9));
            x += p(26 + 9);
        }
    }
    for (i, e) in s.extra.iter().enumerate() {
        if x + p(26 + 9) > limit {
            break;
        }
        if i == 0 {
            rect(dc, x + p(4), p(BAR + 7), x + p(5), p(BAR + 23), c.line);
            x += p(9);
        }
        picture(dc, u, e, x);
        x += p(26);
    }
    let (y, b) = (p(BAR), p(STRIP - 1));
    if u.paged {
        let left = theme - p(242);
        let right = theme - p(8);
        tool(dc, u, 16, 0xe76b, left);
        tool(dc, u, 17, 0xe76c, left + p(134));
        let page = &s.stats[Stat::Page as usize];
        text(
            dc,
            u.font,
            page,
            left + p(26),
            y,
            left + p(134),
            b,
            c.ink,
            true,
        );
        area(46, left + p(26), y, left + p(134), b);
        let ink = if HOT.get() == LARGE { c.accent } else { c.sub };
        text(
            dc,
            u.font,
            locale::word("Large file"),
            left + p(164),
            y,
            right,
            b,
            ink,
            true,
        );
        area(LARGE, left + p(164), y, right, b);
    } else if !s.path.is_empty() {
        breadcrumb(dc, u, x + p(24), theme - p(10));
    }
    rect(dc, 0, p(STRIP - 1), width, p(STRIP), c.line);
    tabs(dc, u, width);
}
unsafe fn breadcrumb(dc: HDC, u: &Ui, left: i32, right: i32) {
    let p = px;
    let c = colors(u.dark);
    let s = &u.skin;
    // Nearest folder first. Outer folders are dropped when space runs out.
    let mut parts = vec![];
    let mut room = right - left;
    for (i, name) in s.path.rsplit('\n').enumerate() {
        let n = extent(dc, u.font, name) + p(10);
        let need = n + if i > 0 { p(12) } else { 0 };
        if need > room {
            break;
        }
        room -= need;
        parts.push((i, name, n));
    }
    let mut x = left + room;
    if parts.is_empty() {
        return;
    }
    area(PATH, x, p(BAR), right, p(STRIP - 1));
    for &(i, name, n) in parts.iter().rev() {
        let id = 120 + i;
        area(id, x, p(BAR), x + n, p(STRIP - 1));
        let color = if HOT.get() == id {
            c.accent
        } else if i == 0 {
            c.ink
        } else {
            c.sub
        };
        text(
            dc,
            u.font,
            name,
            x,
            p(BAR),
            x + n,
            p(STRIP - 2),
            color,
            true,
        );
        x += n;
        if i > 0 {
            glyph(dc, s.mini, 0xe76c, x + p(5), p(BAR + 15), c.sub);
            x += p(12);
        }
    }
}
unsafe fn tabs(dc: HDC, u: &Ui, width: i32) {
    let p = px;
    let c = colors(u.dark);
    let s = &u.skin;
    let (top, bottom) = (p(STRIP), p(TOP));
    let start = visible_side(u, width);
    let end = start + tab_room(u, width);
    let mut x = start;
    let mut hidden = u.first > 0;
    rect(dc, start, bottom - p(1), width, bottom, c.line);
    for (i, t) in u.tabs.iter().enumerate().skip(u.first) {
        let n = s.widths.get(i).copied().unwrap_or(p(120));
        if x + n > end && x > start {
            hidden = true;
            break;
        }
        let r = (x + n).min(end);
        let id = SELECT + i;
        let active = i == u.active;
        let hot = HOT.get() == id || HOT.get() == CLOSE + i;
        if active {
            rect(dc, x, top, r, bottom, c.sheet);
            rect(dc, x, top, r, top + p(2), c.accent);
        } else if hot {
            rect(dc, x, top, r, bottom - p(1), c.hover);
        }
        rect(dc, r - p(1), top, r, bottom - p(1), c.line);
        area(id, x, top, r, bottom);
        let (ic, color) = file_icon(t, c);
        let mid = (top + bottom) / 2;
        glyph(dc, s.mini, ic, x + p(14), mid, color);
        text(
            dc,
            u.font,
            t.trim_start_matches("● "),
            x + p(25),
            top,
            r - p(24),
            bottom - p(1),
            if active { c.ink } else { c.sub },
            false,
        );
        let cx = r - p(14);
        let over = HOT.get() == CLOSE + i;
        if over {
            round(
                dc,
                cx - p(8),
                mid - p(8),
                cx + p(8),
                mid + p(8),
                p(3),
                c.line,
                c.line,
            )
        }
        if t.starts_with("● ") && !over {
            round(
                dc,
                cx - p(3),
                mid - p(3),
                cx + p(4),
                mid + p(4),
                p(3),
                c.accent,
                c.accent,
            )
        } else if active || hot {
            glyph(
                dc,
                s.mini,
                0xe711,
                cx,
                mid,
                if over { c.ink } else { c.sub },
            );
        }
        area(CLOSE + i, cx - p(9), top + p(3), cx + p(10), bottom - p(3));
        x = r;
    }
    for (id, ic, show) in [(1001, 0xe710, true), (TABS, 0xe70d, hidden)] {
        if !show {
            continue;
        }
        if HOT.get() == id {
            round(
                dc,
                x + p(3),
                top + p(3),
                x + p(25),
                bottom - p(4),
                p(4),
                c.hover,
                c.hover,
            )
        }
        glyph(dc, s.mini, ic, x + p(14), (top + bottom) / 2, c.sub);
        area(id, x + p(2), top, x + p(27), bottom);
        x += p(28);
    }
}
unsafe fn surface(dc: HDC, u: &Ui, width: i32, h: i32) {
    let p = px;
    let c = colors(u.dark);
    let s = &u.skin;
    let bottom = h - p(FOOT);
    let side = visible_side(u, width);
    if side > 0 {
        rect(dc, 0, p(STRIP), side, bottom, c.pane);
        let grip = HOT.get() == GRIP || PRESS.get() == GRIP;
        rect(
            dc,
            side - if grip { p(2) } else { p(1) },
            p(STRIP),
            side,
            bottom,
            if grip { c.accent } else { c.line },
        );
        let (name, count) = u.folder.split_once("   ·   ").unwrap_or((&u.folder, ""));
        // A narrow panel keeps room for the name instead of the last button.
        let buttons = [
            (1014, 0xe711),
            (1043, 0xe72c),
            (1048, 0xe721),
            (1003, 0xe838),
        ];
        let shown = if side < p(180) { 3 } else { 4 };
        let end = side - p(11 + 23 * shown);
        let x = (p(20) + extent(dc, s.strong, name)).min(end);
        text(
            dc,
            s.strong,
            name,
            p(12),
            p(STRIP),
            end,
            p(TOP),
            c.ink,
            false,
        );
        text(dc, s.small, count, x, p(STRIP), end, p(TOP), c.sub, false);
        for ((id, ic), i) in buttons.into_iter().zip(0..shown) {
            let x = side - p(18 + 23 * i);
            let mid = p(STRIP + TOP) / 2;
            let hot = HOT.get() == id;
            if hot {
                round(
                    dc,
                    x - p(11),
                    mid - p(11),
                    x + p(11),
                    mid + p(11),
                    p(4),
                    c.hover,
                    c.hover,
                )
            }
            glyph(dc, s.mini, ic, x, mid, if hot { c.ink } else { c.sub });
            area(id, x - p(11), p(STRIP), x + p(11), p(TOP))
        }
        area(GRIP, side - p(5), p(STRIP), side, bottom);
    }
    let y = p(TOP);
    let edge = width;
    let width = width - s.outline;
    if s.outline > 0 {
        rect(dc, width, y, edge, bottom, c.pane);
        rect(dc, width, y, width + p(1), bottom, c.line);
        let (x, end) = (width + p(12), y + p(28));
        text(
            dc,
            s.strong,
            locale::word("Functions"),
            x,
            y,
            edge,
            end,
            c.ink,
            false,
        );
        let hot = HOT.get() == 1500;
        let ink = if hot { c.ink } else { c.sub };
        glyph(dc, s.mini, 0xe711, edge - p(16), y + p(14), ink);
        area(1500, edge - p(28), y, edge, end);
        if s.about.is_empty() {
            let x = x + extent(dc, s.strong, locale::word("Functions")) + p(8);
            let n = group(s.symbols.len());
            text(dc, s.small, &n, x, y, edge - p(28), end, c.sub, false);
        } else {
            text(
                dc,
                s.small,
                locale::word(s.about),
                x,
                end,
                edge - p(4),
                end + p(20),
                c.sub,
                false,
            );
        }
    }
    footer(dc, u, width, h);
    // The panels of plugins draw themselves.
    let (side, width) = (side + s.dock[0], width - s.dock[1]);
    let (y, bottom) = (y + s.dock[2], bottom - s.dock[3]);
    rect(dc, side, y, width, bottom, c.sheet);
    if s.split {
        let mid = side + ((width - s.strip - side) / 2).max(1);
        rect(dc, mid - 1, y, mid + 1, bottom, c.line);
        for r in compare::gaps() {
            rect(
                dc,
                r.left,
                r.top,
                r.right,
                r.bottom,
                compare::filler(u.dark),
            );
        }
        if let Some(v) = &s.compare {
            caption(dc, u, v, (side, y, mid, width));
        }
    }
    if s.map > 0 {
        rect(dc, width - s.map - p(1), y, width - s.map, bottom, c.line);
    }
}
/// Both file names, the number of differences and the buttons to go through them.
unsafe fn caption(dc: HDC, u: &Ui, v: &compare::Caption, at: (i32, i32, i32, i32)) {
    let p = px;
    let c = colors(u.dark);
    let s = &u.skin;
    let (left, y, mid, right) = at;
    let end = y + p(compare::HEAD);
    rect(dc, left, y, right, end, c.pane);
    rect(dc, left, end - p(1), right, end, c.line);
    let mut x = right - p(4);
    for (id, icon) in [(514, 0xe711), (516, 0xe70d), (517, 0xe70e)] {
        let (from, m) = (x - p(24), (y + end) / 2);
        let hot = HOT.get() == id;
        if hot {
            round(dc, from, m - p(12), x, m + p(12), p(4), c.hover, c.hover)
        }
        let ink = if hot { c.ink } else { c.sub };
        glyph(dc, s.mini, icon, x - p(12), m, ink);
        area(id, from, y, x, end);
        x = from - p(2);
    }
    let count = x - p(6) - extent(dc, s.small, &v.count);
    text(dc, s.small, &v.count, count, y, x, end, c.sub, false);
    for ((name, folder), (x, to)) in v
        .names
        .iter()
        .zip([(left + p(12), mid - p(8)), (mid + p(12), count - p(10))])
    {
        text(dc, s.strong, name, x, y, to, end, c.ink, false);
        let x = x + extent(dc, s.strong, name) + p(8);
        text(dc, s.small, folder, x, y, to, end, c.sub, false);
    }
}
unsafe fn footer(dc: HDC, u: &Ui, width: i32, h: i32) {
    let p = px;
    let c = colors(u.dark);
    let s = &u.skin;
    let y = h - p(FOOT);
    rect(dc, 0, y, width, h, c.bg);
    rect(dc, 0, y, width, y + p(1), c.line);
    if s.stats.len() <= Stat::Insert as usize {
        return;
    }
    let stat = |i: Stat| s.stats[i as usize].as_str();
    let cell = |id: usize, l: i32, r: i32, label: &str, color: u32| {
        let hot = HOT.get() == id || OPEN.get() == id;
        if hot {
            rect(dc, l, y + p(1), r, h, c.hover);
        }
        let ink = if hot { c.ink } else { color };
        text(dc, s.small, label, l, y + p(1), r, h, ink, true);
        area(id, l, y, r, h);
    };
    let recording = features::recording();
    let language = if recording {
        locale::word("● Recording")
    } else {
        stat(Stat::Language)
    };
    let mut x = p(4);
    let n = extent(dc, s.small, language) + p(16);
    let ink = if recording { 0xf26074 } else { c.accent };
    cell(
        if recording { 51 } else { LANGUAGE },
        x,
        x + n,
        language,
        ink,
    );
    x += n + p(6);
    let mut r = width - p(4);
    for (label, id) in [
        (stat(Stat::Zoom), 28),
        (stat(Stat::Insert), 393),
        (stat(Stat::Encoding), ENCODING),
        (stat(Stat::Eol), EOL),
        (stat(Stat::Caret), 12),
    ] {
        let n = extent(dc, s.small, label) + p(18);
        if r - n < x {
            break;
        }
        cell(id, r - n, r, label, c.sub);
        r -= n;
    }
    let (note, ink) = if s.note.is_empty() {
        (stat(Stat::Size), c.sub)
    } else {
        (s.note.as_str(), c.ink)
    };
    text(dc, s.small, note, x, y + p(1), r - p(6), h, ink, false);
}
pub fn visible_side(u: &Ui, width: i32) -> i32 {
    u.side.min((width - px(320)).max(px(150)))
}
pub unsafe fn paint(h: HWND) {
    let mut ps = zeroed();
    let target = BeginPaint(h, &mut ps);
    let (width, height) = size(h);
    if width > 0 && height > 0 {
        let dc = CreateCompatibleDC(target);
        let a = ps.rcPaint;
        let bmp =
            CreateCompatibleBitmap(target, (a.right - a.left).max(1), (a.bottom - a.top).max(1));
        let old = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as _);
        SetViewportOrgEx(dc, -a.left, -a.top, null_mut());
        UI.with(|v| {
            let u = v.borrow();
            header(h, dc, &u, width, height);
            surface(dc, &u, width, height);
        });
        BitBlt(
            target,
            a.left,
            a.top,
            a.right - a.left,
            a.bottom - a.top,
            dc,
            a.left,
            a.top,
            SRCCOPY,
        );
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
    }
    EndPaint(h, &ps);
}
pub unsafe fn row(item: &DRAWITEMSTRUCT) {
    UI.with(|v| {
        let u = v.borrow();
        let c = colors(u.dark);
        let dc = item.hDC;
        let r = item.rcItem;
        rect(dc, r.left, r.top, r.right, r.bottom, c.pane);
        if let Some(e) = u
            .rows
            .get(item.itemID as usize)
            .and_then(|&i| u.entries.get(i))
        {
            SetBkMode(dc, TRANSPARENT as _);
            let active = !e.dir
                && !e.line
                && e.name.rsplit('\\').next() == u.skin.current.rsplit('\\').next()
                && u.skin
                    .paths
                    .get(u.active)
                    .is_some_and(|p| *tree::path(&u.root, e) == **p);
            let chosen = item.itemState & 1 != 0;
            let mid = (r.top + r.bottom) / 2;
            if chosen || active {
                let bg = if active { c.active } else { c.hover };
                round(dc, r.left, r.top, r.right, r.bottom, px(4), bg, bg);
            }
            if e.line {
                // The line number, then the text with the match marked.
                let small = u.skin.small;
                let n = e.hit().map_or(0, |h| h.line + 1).to_string();
                let x = px(27);
                text(dc, small, &n, x, r.top, r.right, r.bottom, c.sub, false);
                let x = x + extent(dc, small, &n).max(px(20)) + px(7);
                let end = r.right - px(6);
                let (from, to) = e.found.as_ref().map_or((0, 0), |f| f.1);
                let left = x + extent(dc, u.font, &e.name[..from]);
                let right = (left + extent(dc, u.font, &e.name[from..to])).min(end);
                if left < right {
                    let (y, z) = (r.top + px(3), r.bottom - px(3));
                    let bg = if chosen { c.pane } else { c.active };
                    round(dc, left - px(1), y, right + px(1), z, px(3), bg, bg);
                }
                let b = r.bottom - px(1);
                text(dc, u.font, &e.name, x, r.top, end, b, c.ink, false);
                return;
            }
            let parent = e.name == PARENT;
            let (ic, color) = if parent {
                (0xe74a, c.sub)
            } else if e.dir {
                (0xe8b7, if u.dark { 0xd9b676 } else { 0xa06c1e })
            } else {
                file_icon(&e.name, c)
            };
            // Folders have an arrow, and every row leaves room for it.
            let x = match u.tree {
                true => tree::indent(e) + px(tree::ARROW),
                false => 0,
            };
            if u.tree && tree::has_arrow(e) {
                let arrow = if e.open { 0xe70d } else { 0xe76c };
                glyph(dc, u.skin.mini, arrow, x - px(3), mid, c.sub);
            }
            glyph(dc, u.skin.mini, ic, x + px(14), mid, color);
            let mut end = r.right - px(4);
            if e.count > 0 {
                let n = group(e.count);
                let x = end - px(4) - extent(dc, u.skin.small, &n);
                text(dc, u.skin.small, &n, x, r.top, end, r.bottom, c.sub, false);
                end = x - px(4);
            }
            text(
                dc,
                u.font,
                if parent { ".." } else { &e.name },
                x + px(27),
                r.top,
                end,
                r.bottom - px(1),
                if active {
                    c.accent
                } else if parent {
                    c.sub
                } else {
                    c.ink
                },
                false,
            );
        }
    })
}
/// One entry of the function list.
pub unsafe fn symbol(item: &DRAWITEMSTRUCT) {
    UI.with(|v| {
        let u = v.borrow();
        let c = colors(u.dark);
        let (dc, r) = (item.hDC, item.rcItem);
        rect(dc, r.left, r.top, r.right, r.bottom, c.pane);
        let Some(s) = u.skin.symbols.get(item.itemID as usize) else {
            return;
        };
        SetBkMode(dc, TRANSPARENT as _);
        let here = item.itemState & 1 != 0;
        if here {
            round(
                dc,
                r.left,
                r.top,
                r.right,
                r.bottom,
                px(4),
                c.active,
                c.active,
            );
        }
        let role = if s.group {
            lang::Role::Type
        } else {
            lang::Role::Func
        };
        let x = px(7 + 12 * s.depth.min(6) as i32);
        let ink = if here { c.accent } else { role.color(u.dark) };
        // A larger dot for types and headings than for functions.
        let mid = (r.top + r.bottom) / 2;
        let n = px(3);
        let round_by = if s.group { px(1) } else { px(6) };
        round(dc, x, mid - n, x + 2 * n, mid + n, round_by, ink, ink);
        let f = if s.group { u.skin.strong } else { u.font };
        let ink = if here { c.accent } else { c.ink };
        text(
            dc,
            f,
            &s.name,
            x + px(12),
            r.top,
            r.right - px(3),
            r.bottom - px(1),
            ink,
            false,
        );
    })
}
pub unsafe fn track(h: HWND) {
    let mut m = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as _,
        dwFlags: TME_LEAVE,
        hwndTrack: h,
        dwHoverTime: 0,
    };
    TrackMouseEvent(&mut m);
}
pub unsafe fn move_to(h: HWND, id: usize) {
    if HOT.replace(id) != id {
        hide_tip();
        if id != 0 && id != GRIP {
            SetTimer(h, 6, 500, None);
        }
        InvalidateRect(h, null(), 0);
    }
}
pub unsafe fn hide_tip() {
    if !TIP.get().is_null() {
        ShowWindow(TIP.get(), SW_HIDE);
    }
}
pub unsafe fn tip(h: HWND) {
    KillTimer(h, 6);
    let id = HOT.get();
    let (Some(r), 0, 0) = (bounds(id), PRESS.get(), OPEN.get()) else {
        return;
    };
    let label = UI.with(|u| hint(&u.borrow(), id));
    show_tip(h, &label, r)
}
/// Show a tooltip for this part of a window.
pub unsafe fn show_tip(h: HWND, label: &str, r: RECT) {
    if label.is_empty() {
        return;
    }
    let f = UI.with(|u| u.borrow().skin.small);
    if TIP.get().is_null() {
        let class = w("SwiftPadTip");
        let mut wc: WNDCLASSW = zeroed();
        wc.lpszClassName = class.as_ptr();
        wc.hInstance = GetModuleHandleW(null());
        wc.lpfnWndProc = Some(tip_proc);
        RegisterClassW(&wc);
        TIP.set(CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            h,
            null_mut(),
            wc.hInstance,
            null(),
        ));
    }
    let dc = GetDC(null_mut());
    let width = extent(dc, f, label) + px(16);
    ReleaseDC(null_mut(), dc);
    let height = px(22);
    let (_, bottom) = size(h);
    let below = r.bottom + px(4);
    let mut pt = POINT {
        x: r.left,
        y: if below + height > bottom {
            r.top - height - px(4)
        } else {
            below
        },
    };
    let mut frame: RECT = zeroed();
    GetClientRect(h, &mut frame);
    pt.x = pt.x.min(frame.right - width - px(4)).max(px(4));
    ClientToScreen(h, &mut pt);
    title(TIP.get(), label);
    sheet::soften(TIP.get(), true);
    SetWindowPos(
        TIP.get(),
        HWND_TOPMOST,
        pt.x,
        pt.y,
        width,
        height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    InvalidateRect(TIP.get(), null(), 0);
}
unsafe extern "system" fn tip_proc(h: HWND, m: u32, a: usize, l: isize) -> isize {
    match m {
        WM_NCHITTEST => return HTTRANSPARENT as _,
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            let (width, height) = size(h);
            let label = value(h);
            UI.with(|v| {
                let u = v.borrow();
                let c = colors(u.dark);
                rect(dc, 0, 0, width, height, blend(c.line, c.sub, 60));
                rect(dc, 1, 1, width - 1, height - 1, c.rail);
                SetBkMode(dc, TRANSPARENT as _);
                text(dc, u.skin.small, &label, 0, 0, width, height, c.ink, true);
            });
            EndPaint(h, &ps);
        }
        _ => return DefWindowProcW(h, m, a, l),
    }
    0
}
fn coords(l: isize) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}
pub unsafe fn test(h: HWND, l: isize) -> isize {
    let (x, y) = coords(l);
    let mut pt = POINT { x, y };
    ScreenToClient(h, &mut pt);
    if let Some(code) = edge(h, pt) {
        return code as _;
    }
    if pt.y < px(BAR) && hit(pt.x, pt.y) == 0 {
        HTCAPTION as _
    } else {
        HTCLIENT as _
    }
}
unsafe fn edge(h: HWND, pt: POINT) -> Option<u32> {
    if IsZoomed(h) != 0 || GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME == 0 {
        return None;
    }
    let (w, hgt) = size(h);
    let b = px(5);
    let l = pt.x < b;
    let r = pt.x >= w - b;
    let t = pt.y < b;
    let bottom = pt.y >= hgt - b;
    Some(match (t, bottom, l, r) {
        (true, _, true, _) => HTTOPLEFT,
        (true, _, _, true) => HTTOPRIGHT,
        (_, true, true, _) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (_, _, true, _) => HTLEFT,
        (_, _, _, true) => HTRIGHT,
        (true, ..) => HTTOP,
        (_, true, ..) => HTBOTTOM,
        _ => return None,
    })
}
/// Editors reach the window edge, so they pass resize hits through to the frame.
pub unsafe fn see_through(h: HWND, parent: HWND) {
    hook::add(h, frame_proc, parent as usize, 0);
}
unsafe extern "system" fn frame_proc(
    h: HWND,
    m: u32,
    a: usize,
    l: isize,
    parent: usize,
    _: usize,
) -> isize {
    if m == WM_NCHITTEST {
        let (x, y) = coords(l);
        let mut pt = POINT { x, y };
        ScreenToClient(parent as HWND, &mut pt);
        if edge(parent as HWND, pt).is_some() {
            return HTTRANSPARENT as _;
        }
    }
    hook::next(h, m, a, l)
}
pub fn menu_select(a: usize, l: isize) {
    CHOSEN.set((l as HMENU, (a >> 16) as u32 & MF_POPUP != 0));
}
/// While a menu is open, sliding the pointer or pressing Left and Right moves
/// along the menu bar, as in a standard Windows menu.
unsafe extern "system" fn menu_filter(code: i32, a: usize, l: isize) -> isize {
    let open = OPEN.get();
    if code == MSGF_MENU as i32 && (800..LARGE).contains(&open) {
        let m = &*(l as *const MSG);
        let bar: Vec<_> = UI.with(|u| bar(&u.borrow()).iter().map(|m| m.0).collect());
        let at = bar.iter().position(|id| *id == open).unwrap_or(0);
        let count = bar.len();
        let (menu, popup) = CHOSEN.get();
        let next = match m.message {
            WM_MOUSEMOVE if (m.pt.x, m.pt.y) != OPEN_AT.get() => {
                let mut pt = m.pt;
                ScreenToClient(OWNER.get(), &mut pt);
                let id = hit(pt.x, pt.y);
                if bar.contains(&id) && id != open {
                    id
                } else {
                    0
                }
            }
            WM_KEYDOWN if m.wParam == 0x25 && (menu.is_null() || menu == OPEN_MENU.get()) => {
                bar[(at + count - 1) % count]
            }
            WM_KEYDOWN if m.wParam == 0x27 && !popup => bar[(at + 1) % count],
            _ => 0,
        };
        if next != 0 {
            NEXT.set(next);
            EndMenu();
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, a, l)
}
unsafe fn sync_menu() {
    let language = locale::chosen();
    UI.with(|v| {
        let u = v.borrow();
        let main = u.skin.menu;
        for id in (13..=52)
            .chain(300..=399)
            .chain(514..=518)
            .chain(400..400 + lang::count())
        {
            let on = u.skin.on.contains(&id);
            CheckMenuItem(main, id as _, if on { MF_CHECKED } else { MF_UNCHECKED });
        }
        let early = if shell::early() {
            MF_CHECKED
        } else {
            MF_UNCHECKED
        };
        CheckMenuItem(main, 389, early);
        let last = themes::FIRST + themes::count() - 1;
        let now = themes::FIRST + themes::now();
        CheckMenuRadioItem(main, themes::FIRST as _, last as _, now as _, MF_BYCOMMAND);
        let (first, last) = (locale::FIRST as u32, locale::LAST as u32);
        CheckMenuRadioItem(main, first, last, language as u32, MF_BYCOMMAND);
        for id in [
            4, 6, 16, 17, 18, 39, 40, 45, 46, 52, 53, 2011, 2176, 2177, 2178, 301, 307, 308, 328,
            329, 330, 375, 515, 516, 517,
        ] {
            let off = u.skin.off.contains(&id);
            EnableMenuItem(main, id as _, if off { MF_GRAYED } else { MF_ENABLED });
        }
    });
}
pub unsafe fn popup(h: HWND, id: usize) {
    let mut id = id;
    if CLOSED.get().0 == id && GetTickCount().wrapping_sub(CLOSED.get().1) < 120 {
        CLOSED.set((0, 0));
        return;
    }
    menu_handle();
    themes::renew();
    sync_menu();
    hide_tip();
    let hook = SetWindowsHookExW(
        WH_MSGFILTER,
        Some(menu_filter),
        null_mut(),
        GetCurrentThreadId(),
    );
    let mut action;
    loop {
        // The menu bar collapses into one button in narrow windows.
        let r = bounds(id).or_else(|| bounds(MENU)).unwrap_or_default();
        let above = r.top > px(TOP);
        let mut pt = POINT {
            x: r.left,
            y: if above { r.top } else { r.bottom - px(2) },
        };
        ClientToScreen(h, &mut pt);
        let m = match id {
            MENU => UI.with(|u| {
                let all = CreatePopupMenu();
                for (_, name, m) in bar(&u.borrow()) {
                    AppendMenuW(all, MF_POPUP, m as usize, w(&name).as_ptr());
                }
                all
            }),
            TABS => tab_menu(),
            LARGE => UI.with(|u| u.borrow().skin.large),
            EOL => UI.with(|u| u.borrow().skin.eol),
            ENCODING => own_menu(4),
            LANGUAGE => own_menu(5),
            _ => UI.with(|u| {
                let bar = bar(&u.borrow());
                bar.iter().find(|m| m.0 == id).map_or(null_mut(), |m| m.2)
            }),
        };
        let mut at: POINT = zeroed();
        GetCursorPos(&mut at);
        OPEN.set(id);
        OPEN_MENU.set(m);
        OPEN_AT.set((at.x, at.y));
        OWNER.set(h);
        NEXT.set(0);
        CHOSEN.set((null_mut(), false));
        InvalidateRect(h, null(), 0);
        UpdateWindow(h);
        let flags = if above { TPM_BOTTOMALIGN } else { 0 };
        action = menus::track(h, m, flags, pt.x, pt.y);
        if id == MENU {
            // The menus in it stay.
            while RemoveMenu(m, 0, MF_BYPOSITION) != 0 {}
        }
        if matches!(id, MENU | TABS) {
            DestroyMenu(m);
        }
        if NEXT.get() == 0 {
            break;
        }
        id = NEXT.get();
    }
    UnhookWindowsHookEx(hook);
    OPEN.set(0);
    // A click on the open menu's own title closes it instead of reopening it.
    let mut at: POINT = zeroed();
    GetCursorPos(&mut at);
    ScreenToClient(h, &mut at);
    if action == 0 && hit(at.x, at.y) == id {
        CLOSED.set((id, GetTickCount()));
    }
    HOT.set(0);
    InvalidateRect(h, null(), 0);
    if action != 0 {
        activate(h, action)
    }
}
unsafe fn tab_menu() -> HMENU {
    let m = CreatePopupMenu();
    UI.with(|v| {
        let u = v.borrow();
        for (i, t) in u.tabs.iter().enumerate() {
            AppendMenuW(
                m,
                MF_STRING | if u.active == i { MF_CHECKED } else { 0 },
                SELECT + i,
                w(&t.replace('&', "&&")).as_ptr(),
            );
        }
    });
    m
}
/// Shortcut menu at the pointer. An id of 0 adds a separator.
pub unsafe fn context(h: HWND, items: &[(usize, &str)], at: Option<POINT>) {
    let m = CreatePopupMenu();
    UI.with(|v| {
        let u = v.borrow();
        for &(id, label) in items {
            if id == 0 {
                AppendMenuW(m, MF_SEPARATOR, 0, null());
                continue;
            }
            let mut flags = MF_STRING;
            if u.skin.off.contains(&id) {
                flags |= MF_GRAYED
            }
            if u.skin.on.contains(&id) {
                flags |= MF_CHECKED
            }
            // Texts that someone searched for, and tabs, stay as they are.
            let label = match id {
                prompt::PICK..=199 | 520..=539 => label.into(),
                _ => locale::text(label),
            };
            AppendMenuW(m, flags, id, w(&label).as_ptr());
        }
    });
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let pt = at.unwrap_or(pt);
    hide_tip();
    let action = menus::track(h, m, 0, pt.x, pt.y);
    DestroyMenu(m);
    if action != 0 {
        activate(h, action);
    }
    move_to(h, 0);
}
unsafe fn activate(h: HWND, id: usize) {
    match id {
        0 | GRIP => {}
        WCLOSE => {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        WMAX => {
            ShowWindow(
                h,
                if IsZoomed(h) == 0 {
                    SW_MAXIMIZE
                } else {
                    SW_RESTORE
                },
            );
        }
        WMIN => {
            ShowWindow(h, SW_MINIMIZE);
        }
        MENU | TABS | 800..=840 => popup(h, id),
        _ if id >= CLOSE => {
            PostMessageW(h, CMD, 108, (id - CLOSE) as _);
        }
        _ if id >= SELECT => {
            PostMessageW(h, CMD, 100, (id - SELECT + 1) as _);
        }
        _ => {
            if UI.with(|u| u.borrow().skin.off.contains(&id)) {
                return;
            }
            PostMessageW(
                h,
                CMD,
                match id {
                    PATH => 42,
                    1000..=1100 | 1500 => id - 1000,
                    _ => id,
                },
                0,
            );
        }
    }
}
pub fn cancel_press() {
    PRESS.set(0);
}
fn is_menu(id: usize) -> bool {
    matches!(id, MENU | TABS | 800..=840)
}
pub unsafe fn pointer(h: HWND, m: u32, l: isize) {
    let (x, y) = coords(l);
    let id = hit(x, y);
    match m {
        WM_MOUSEMOVE => {
            track(h);
            let press = PRESS.get();
            if press == GRIP {
                let width = size(h).0;
                let desired = x.clamp(px(150), (width - px(320)).clamp(px(150), px(560)));
                UI.with(|v| {
                    let mut u = v.borrow_mut();
                    if u.side != desired {
                        u.side = desired;
                        u.skin.panel = desired;
                        PostMessageW(h, CMD, 101, 0);
                    }
                });
                SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE));
                return;
            }
            if (SELECT..CLOSE).contains(&press) {
                drag_tab(h, press - SELECT, x);
                return;
            }
            move_to(h, id);
            SetCursor(LoadCursorW(
                null_mut(),
                if id == GRIP { IDC_SIZEWE } else { IDC_ARROW },
            ));
        }
        WM_MBUTTONDOWN if id >= SELECT => activate(h, CLOSE + id % SELECT),
        WM_LBUTTONDOWN if is_menu(id) => popup(h, id),
        WM_LBUTTONDOWN if id != 0 => {
            hide_tip();
            PRESS.set(id);
            // Tabs react on press, which also makes them ready to drag.
            if (SELECT..CLOSE).contains(&id) {
                activate(h, id);
            }
            SetCapture(h);
            InvalidateRect(h, null(), 0);
        }
        WM_LBUTTONUP => {
            let was = PRESS.replace(0);
            ReleaseCapture();
            InvalidateRect(h, null(), 0);
            if was == id && !(SELECT..CLOSE).contains(&id) {
                activate(h, id)
            }
        }
        WM_LBUTTONDBLCLK => {
            if id == 0 && (px(STRIP)..px(TOP)).contains(&y) {
                activate(h, 1)
            } else if id != 0 {
                pointer(h, WM_LBUTTONDOWN, l)
            }
        }
        WM_RBUTTONUP if id >= SELECT => {
            PostMessageW(h, CMD, 105, (id % SELECT) as _);
        }
        _ => {}
    }
}
/// Swap a dragged tab with its neighbour once the pointer would stay inside it.
unsafe fn drag_tab(h: HWND, from: usize, x: i32) {
    if MOVING.get() {
        return;
    }
    let Some(own) = bounds(SELECT + from) else {
        return;
    };
    let size = own.right - own.left;
    let to = if x < own.left {
        from.checked_sub(1)
            .filter(|&i| bounds(SELECT + i).is_some_and(|r| x < r.left + size))
    } else if x >= own.right {
        Some(from + 1).filter(|&i| bounds(SELECT + i).is_some_and(|r| x >= r.right - size))
    } else {
        None
    };
    if let Some(to) = to {
        MOVING.set(true);
        PRESS.set(SELECT + to);
        PostMessageW(h, CMD, 102, (from | to << 16) as _);
    }
}
pub unsafe fn intro(parent: HWND) -> HWND {
    let class = w("SwiftPadWelcome");
    let mut wc: WNDCLASSW = zeroed();
    wc.lpszClassName = class.as_ptr();
    wc.hInstance = GetModuleHandleW(null());
    wc.lpfnWndProc = Some(DefWindowProcW);
    RegisterClassW(&wc);
    let h = child(parent, "SwiftPadWelcome", "", 0, 77);
    hook::add(h, landing, parent as usize, 0);
    h
}
const ROW: i32 = 28;
const ROWS: i32 = 88;
fn choices(u: &Ui) -> Vec<(usize, u32, String, String)> {
    let mut v = vec![
        (2, 0xe838, locale::text("Open file"), keys::now(2, "Ctrl+O")),
        (
            3,
            0xe8b7,
            locale::text("Open folder"),
            keys::now(3, "Ctrl+Shift+O"),
        ),
    ];
    for (i, p) in u.skin.recents.iter().take(5).enumerate() {
        let name = p.file_name().unwrap_or(p.as_os_str());
        v.push((
            350 + i,
            0xe8a5,
            name.to_string_lossy().into_owned(),
            String::new(),
        ));
    }
    v
}
/// Welcome panel size, including recent files.
pub fn intro_size() -> (i32, i32) {
    let rows = UI.with(|u| choices(&u.borrow()).len()) as i32;
    let gap = if rows > 2 { 26 } else { 0 };
    (px(280), px(ROWS + rows * ROW + gap + 4))
}
unsafe extern "system" fn landing(
    h: HWND,
    m: u32,
    a: usize,
    l: isize,
    id: usize,
    _: usize,
) -> isize {
    let width = size(h).0;
    let p = px;
    let (x, y) = coords(l);
    let top = |i: usize| p(ROWS + i as i32 * ROW + if i >= 2 { 26 } else { 0 });
    let choice = || {
        let n = UI.with(|u| choices(&u.borrow()).len());
        (0..n)
            .find(|&i| x >= 0 && x < width && y >= top(i) && y < top(i) + p(ROW))
            .map_or(0, |i| i + 1)
    };
    match m {
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE | 0x02a3 => {
            let c = if m == WM_MOUSEMOVE {
                track(h);
                choice()
            } else {
                0
            };
            if INTRO_HOT.replace(c) != c {
                InvalidateRect(h, null(), 0);
            }
            SetCursor(LoadCursorW(
                null_mut(),
                if c == 0 { IDC_ARROW } else { IDC_HAND },
            ));
        }
        WM_LBUTTONUP => {
            if let Some(i) = choice().checked_sub(1) {
                let cmd = UI.with(|u| choices(&u.borrow())[i].0);
                PostMessageW(id as HWND, CMD, cmd, 0);
            }
        }
        WM_PAINT | WM_PRINTCLIENT => {
            let mut ps = zeroed();
            let dc = if m == WM_PRINTCLIENT {
                a as HDC
            } else {
                BeginPaint(h, &mut ps)
            };
            UI.with(|v| {
                let u = v.borrow();
                let c = colors(u.dark);
                let s = &u.skin;
                SetBkMode(dc, TRANSPARENT as _);
                rect(dc, 0, 0, width, size(h).1, c.sheet);
                DrawIconEx(
                    dc,
                    p(10),
                    p(12),
                    s.big,
                    p(40),
                    p(40),
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
                text(
                    dc,
                    s.hero,
                    "SwiftPad",
                    p(62),
                    p(11),
                    width,
                    p(34),
                    c.ink,
                    false,
                );
                let line = locale::word("Start typing, or drop files here");
                text(dc, u.font, line, p(62), p(33), width, p(53), c.sub, false);
                for (i, (_, ic, name, key)) in choices(&u).iter().enumerate() {
                    let y = top(i);
                    if i == 2 {
                        text(
                            dc,
                            s.small,
                            locale::word("Recent"),
                            p(10),
                            y - p(22),
                            width,
                            y,
                            c.sub,
                            false,
                        );
                    }
                    let hot = INTRO_HOT.get() == i + 1;
                    if hot {
                        round(dc, 0, y, width, y + p(ROW), p(4), c.hover, c.hover);
                    }
                    let b = y + p(ROW - 1);
                    glyph(dc, s.glyph, *ic, p(18), y + p(ROW / 2), c.accent);
                    text(dc, u.font, name, p(36), y, width - p(8), b, c.ink, false);
                    if !key.is_empty() {
                        let n = extent(dc, s.small, key);
                        let x = width - n - p(10);
                        text(dc, s.small, key, x, y, width, b, c.sub, false);
                    }
                }
            });
            if m == WM_PAINT {
                EndPaint(h, &ps);
            }
        }
        _ => return hook::next(h, m, a, l),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_fonts_are_noticed() {
        unsafe {
            assert!(has_font("Segoe UI"));
            assert!(!has_font("No Such Icons"));
            assert!(has_font(icon_font()));
        }
    }
}
