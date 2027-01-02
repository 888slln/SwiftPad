//! The themes, and which one is in use. SwiftPad's own two have every colour picked by
//! hand. The others give a few, and the rest is mixed from those.
use super::*;
use chrome::{blend, Colors};
use std::cell::Cell;
use std::path::PathBuf;

/// The command of the first theme. The others follow.
pub const FIRST: usize = 600;
/// Its place among the menus, and the two commands at the end of it.
pub const MENU: usize = 10;
pub const MAKE: usize = 730;
pub const FOLDER: usize = 731;
/// So many of their own can people have.
const MOST: usize = 100;

pub struct Theme {
    pub name: &'static str,
    pub dark: bool,
    /// Behind the text, and the text.
    sheet: u32,
    ink: u32,
    accent: u32,
    /// The main button, which has white text on it.
    button: u32,
    select: u32,
    /// In the order of `lang::Role`.
    roles: [u32; 8],
}
/// Colours that only the editor uses.
pub struct Look {
    pub text: u32,
    pub numbers: u32,
    pub select: u32,
    pub row: u32,
    pub guides: u32,
    pub folds: u32,
    pub found: u32,
    pub warn: u32,
    /// Lines between the columns of a table.
    pub cells: u32,
    /// Compared lines: changed, left, right, and empty rows.
    pub tints: [u32; 4],
    pub marks: [u32; 3],
}
#[rustfmt::skip]
const fn theme(name: &'static str, dark: bool, sheet: u32, ink: u32, accent: u32, button: u32, select: u32, roles: [u32; 8]) -> Theme {
    Theme { name, dark, sheet, ink, accent, button, select, roles }
}
// Comment, number, text, keyword, type, function, mark and error.
#[rustfmt::skip]
static THEMES: &[Theme] = &[
    theme("SwiftPad Dark", true, 0x1e2029, 0xd6daea, 0xb9acff, 0x6f55dc, 0x443f68,
        [0x74829a, 0xf0b27c, 0x86dcca, 0xc4a9ff, 0x7fcbe6, 0x8ab6ff, 0xa4adc4, 0xff7d8f]),
    theme("SwiftPad Light", false, 0xffffff, 0x2b3147, 0x5840c4, 0x6950da, 0xd9d3ff,
        [0x66758a, 0x945219, 0x007566, 0x6e43be, 0x0c6f8c, 0x2560b4, 0x5b6479, 0xc02a45]),
    theme("Ayu Dark", true, 0x0d1017, 0xbfbdb6, 0xe6b450, 0x8a6414, 0x1f3a5c,
        [0x6c7380, 0xd2a6ff, 0xaad94c, 0xff8f40, 0x59c2ff, 0xffb454, 0x95e6cb, 0xf26d78]),
    theme("Black", true, 0x000000, 0xe6e6e6, 0x6cb6ff, 0x1f6feb, 0x264f78,
        [0x7d8590, 0xffb86b, 0x8ddb8c, 0xff8ab4, 0x6cd4e8, 0x82b4ff, 0xb0b7c3, 0xff6b6b]),
    theme("Catppuccin Mocha", true, 0x1e1e2e, 0xcdd6f4, 0xcba6f7, 0x7c4fc4, 0x45475a,
        [0x7f849c, 0xfab387, 0xa6e3a1, 0xcba6f7, 0xf9e2af, 0x89b4fa, 0x94e2d5, 0xf38ba8]),
    theme("Dracula", true, 0x282a36, 0xf8f8f2, 0xbd93f9, 0x7b4fc9, 0x44475a,
        [0x7f8cbd, 0xbd93f9, 0xf1fa8c, 0xff79c6, 0x8be9fd, 0x50fa7b, 0xffb86c, 0xff6e6e]),
    theme("Everforest Dark", true, 0x2d353b, 0xd3c6aa, 0xa7c080, 0x55722f, 0x4c5a61,
        [0x8c988f, 0xd699b6, 0xa7c080, 0xe67e80, 0xdbbc7f, 0x7fbbb3, 0xe69875, 0xf0787a]),
    theme("GitHub Dark", true, 0x0d1117, 0xe6edf3, 0x58a6ff, 0x1f6feb, 0x1f4471,
        [0x8b949e, 0x79c0ff, 0xa5d6ff, 0xff7b72, 0xffa657, 0xd2a8ff, 0x7ee787, 0xff7b72]),
    theme("Gruvbox Dark", true, 0x282828, 0xebdbb2, 0xfabd2f, 0x8f5f0c, 0x504945,
        [0xa08e7d, 0xd3869b, 0xb8bb26, 0xfb6a58, 0xfabd2f, 0x8ec07c, 0xfe8019, 0xfb6a58]),
    theme("Mono", true, 0x181818, 0xd6d6d6, 0xe8e8e8, 0x5e5e5e, 0x454545,
        [0x7f7f7f, 0xbdbdbd, 0xa3a3a3, 0xffffff, 0xcccccc, 0xe6e6e6, 0x9a9a9a, 0xff8a8a]),
    theme("Monokai", true, 0x272822, 0xf8f8f2, 0xa6e22e, 0x50740d, 0x49483e,
        [0x928d73, 0xae81ff, 0xe6db74, 0xff5c93, 0x66d9ef, 0xa6e22e, 0xfd971f, 0xff5c93]),
    theme("Night Owl", true, 0x011627, 0xd6deeb, 0x82aaff, 0x3a66c9, 0x1d3b53,
        [0x6f8694, 0xf78c6c, 0xecc48d, 0xc792ea, 0xffcb8b, 0x82aaff, 0x7fdbca, 0xef5350]),
    theme("Nord", true, 0x2e3440, 0xd8dee9, 0x88c0d0, 0x4a6a94, 0x4b5a73,
        [0x8490a8, 0xb48ead, 0xa3be8c, 0x81a1c1, 0x8fbcbb, 0x88c0d0, 0xebcb8b, 0xe0808a]),
    theme("One Dark", true, 0x282c34, 0xc8cdd6, 0x61afef, 0x2f6fb0, 0x3e4451,
        [0x828a99, 0xd19a66, 0x98c379, 0xc678dd, 0xe5c07b, 0x61afef, 0x56b6c2, 0xe8757f]),
    theme("Rosé Pine", true, 0x191724, 0xe0def4, 0xc4a7e7, 0x7a57a8, 0x403d52,
        [0x7f7a98, 0xebbcba, 0xf6c177, 0x56a0bd, 0x9ccfd8, 0xebbcba, 0xc4a7e7, 0xeb6f92]),
    theme("Solarized Dark", true, 0x002b36, 0xa3b1b2, 0x2aa198, 0x1b6f9f, 0x0f4b5a,
        [0x6f858c, 0xe0609a, 0x2aa198, 0x93a810, 0xc99a10, 0x3d9ae0, 0xe0703a, 0xf0605c]),
    theme("Tokyo Night", true, 0x1a1b26, 0xc0caf5, 0x7aa2f7, 0x3d5fbd, 0x33467c,
        [0x737aa2, 0xff9e64, 0x9ece6a, 0xbb9af7, 0x2ac3de, 0x7aa2f7, 0x89ddff, 0xf7768e]),
    theme("Catppuccin Latte", false, 0xeff1f5, 0x4c4f69, 0x7c32d8, 0x8839ef, 0xccd0e6,
        [0x6c6f85, 0xb84a04, 0x2f7d20, 0x8839ef, 0x9a5d0c, 0x1e5fe0, 0x11767c, 0xd20f39]),
    theme("GitHub Light", false, 0xffffff, 0x1f2328, 0x0969da, 0x0969da, 0xb6dcff,
        [0x59636e, 0x0550ae, 0x0a3069, 0xcf222e, 0x953800, 0x8250df, 0x116329, 0xb31d28]),
    theme("Gruvbox Light", false, 0xfbf1c7, 0x3c3836, 0x9d4a03, 0xa84b03, 0xe5d3a0,
        [0x766a5f, 0x8f3f71, 0x6b670e, 0x9d0006, 0x8f5a0c, 0x3a6b4a, 0xaf3a03, 0x9d0006]),
    // The usual colours of Notepad++, with the lightest ones a bit darker.
    theme("Notepad++", false, 0xffffff, 0x000000, 0x0a5fb4, 0x0067c0, 0xc0c0c0,
        [0x008000, 0xc25a00, 0x757575, 0x0000ff, 0x8000ff, 0x202020, 0x000080, 0xd00000]),
    theme("One Light", false, 0xfafafa, 0x383a42, 0x2f62d9, 0x3a6ae0, 0xcfd8f3,
        [0x6f717a, 0x8f5f00, 0x3a7d39, 0xa626a4, 0x986801, 0x2f62d9, 0x0a6f9a, 0xca1243]),
    theme("Paper", false, 0xf6efdf, 0x3b342b, 0x8a4b20, 0x8f4f22, 0xe3d3b4,
        [0x776b5b, 0x8a4a10, 0x3f6b35, 0x7d3a6a, 0x2f6570, 0x2f5a94, 0x6b5f50, 0xad2c2c]),
    theme("Rosé Pine Dawn", false, 0xfaf4ed, 0x4f4a6e, 0x7f659a, 0x7f659a, 0xdfd9e6,
        [0x757086, 0x9c5f5c, 0x94600f, 0x286983, 0x3b7480, 0xa0524f, 0x7f659a, 0xa84f68]),
    theme("Solarized Light", false, 0xfdf6e3, 0x4f646c, 0x1d6fa8, 0x1d6fa8, 0xe0dcc4,
        [0x6b7a7a, 0xc02c76, 0x1c7a73, 0x667400, 0x8d6800, 0x1d6fa8, 0xb54413, 0xc92b28]),
];
thread_local! {
    /// The themes in the folder, and the text of their files.
    static ADDED: RefCell<Vec<(&'static Theme, String)>> = const { RefCell::new(vec![]) };
    static NOW: Cell<usize> = const { Cell::new(0) };
    /// The last dark and the last light one, which the sun and moon button goes between.
    static PAIR: Cell<(usize, usize)> = const { Cell::new((0, 1)) };
}
/// SwiftPad's themes, then those of the person who uses it.
pub fn all() -> Vec<&'static Theme> {
    let added: Vec<_> = ADDED.with(|v| v.borrow().iter().map(|t| t.0).collect());
    THEMES.iter().chain(added).collect()
}
pub fn count() -> usize {
    THEMES.len() + ADDED.with(|v| v.borrow().len())
}
fn get(i: usize) -> Option<&'static Theme> {
    let added = || ADDED.with(|v| v.borrow().get(i - THEMES.len()).map(|t| t.0));
    THEMES.get(i).or_else(added)
}
fn at(i: usize) -> &'static Theme {
    get(i).unwrap_or(&THEMES[0])
}
pub fn folder() -> PathBuf {
    prefs::folder().join("themes")
}
/// Whether a file is one of them.
pub fn holds(file: &Path) -> bool {
    file.parent() == Some(&folder())
}
/// What the parts are called in a file, with the roles last.
const PARTS: [&str; 13] = [
    "background",
    "text",
    "accent",
    "button",
    "selection",
    "comment",
    "number",
    "string",
    "keyword",
    "type",
    "function",
    "operator",
    "error",
];
fn color(text: &str) -> Option<u32> {
    let text = text.trim();
    let text = text.strip_prefix('#').unwrap_or(text);
    let all = text.len() == 6 && text.bytes().all(|b| b.is_ascii_hexdigit());
    all.then(|| u32::from_str_radix(text, 16).ok()).flatten()
}
/// A file with lines such as `text = #000000`.
fn own(text: &str) -> [Option<u32>; 13] {
    let mut all = [None; 13];
    for line in text.lines() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if let Some(i) = PARTS.iter().position(|p| name.eq_ignore_ascii_case(p)) {
            all[i] = color(value).or(all[i])
        }
    }
    all
}
/// The same from a theme of Notepad++, or its `stylers.xml`.
fn styler(xml: &str) -> [Option<u32>; 13] {
    let mut all = [None; 13];
    let mut code = false;
    for tag in lang::tags(xml) {
        let name = tag.find("name").unwrap_or("");
        let take = |key| tag.find(key).and_then(color);
        let (ink, back) = (take("fgColor"), take("bgColor"));
        match tag.name {
            "LexerType" => code = name == "cpp",
            "WidgetStyle" if name == "Default Style" => (all[0], all[1]) = (back, ink),
            "WidgetStyle" if name == "Selected text colour" => all[4] = back,
            "WordsStyle" if code => {
                let i = match name {
                    "COMMENT" => 5,
                    "NUMBER" => 6,
                    "STRING" => 7,
                    "INSTRUCTION WORD" => 8,
                    "TYPE WORD" => 9,
                    "OPERATOR" => 11,
                    _ => continue,
                };
                all[i] = ink
            }
            _ => {}
        }
    }
    all
}
/// Fill in what the file doesn't say.
fn complete(name: &'static str, all: [Option<u32>; 13]) -> Option<Theme> {
    if all.iter().all(Option::is_none) {
        return None;
    }
    let light = |c: u32| (c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114;
    let dark = match (all[0], all[1]) {
        (Some(back), _) => light(back) < 128_000,
        (None, Some(ink)) => light(ink) > 128_000,
        _ => true,
    };
    let base = &THEMES[!dark as usize];
    let sheet = all[0].unwrap_or(base.sheet);
    let accent = all[2].unwrap_or(base.accent);
    let mut roles = base.roles;
    for (role, own) in roles.iter_mut().zip(&all[5..]) {
        *role = own.unwrap_or(*role)
    }
    Some(Theme {
        name,
        dark,
        sheet,
        ink: all[1].unwrap_or(base.ink),
        accent,
        button: all[3].unwrap_or(base.button),
        select: all[4].unwrap_or(mix(sheet, accent, 30)),
        roles,
    })
}
/// Look at the files in the folder. Says whether anything changed.
pub fn scan() -> bool {
    let mut files = vec![];
    for e in std::fs::read_dir(folder()).into_iter().flatten().flatten() {
        let path = e.path();
        let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let xml = kind.eq_ignore_ascii_case("xml");
        let small = e.metadata().is_ok_and(|m| m.is_file() && m.len() < 2 << 20);
        let Some(name) = path.file_stem().and_then(|n| n.to_str()) else {
            continue;
        };
        if small && (xml || kind.eq_ignore_ascii_case("txt")) {
            files.push((name.to_owned(), xml, path.clone()))
        }
    }
    files.sort();
    files.truncate(MOST);
    let old = ADDED.take();
    let mut new: Vec<(&'static Theme, String)> = vec![];
    for (mut name, xml, path) in files {
        let Ok(text) = std::fs::read(path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&text).into_owned();
        while THEMES
            .iter()
            .chain(new.iter().map(|t| t.0))
            .any(|t| t.name == name)
        {
            name += " 2"
        }
        // The same file as before keeps its place in memory.
        let same = |t: &&(&'static Theme, String)| t.0.name == name && t.1 == text;
        if let Some(t) = old.iter().find(same) {
            new.push(t.clone());
            continue;
        }
        let all = if xml { styler(&text) } else { own(&text) };
        if let Some(t) = complete(name.leak(), all) {
            new.push((Box::leak(Box::new(t)), text))
        }
    }
    let same = |(a, b): (&(&Theme, String), &(&Theme, String))| std::ptr::eq(a.0, b.0);
    let changed = old.len() != new.len() || !old.iter().zip(&new).all(same);
    // The numbers can be others now.
    let names = [NOW.get(), PAIR.get().0, PAIR.get().1].map(|i| {
        let old = i.checked_sub(THEMES.len()).and_then(|i| old.get(i));
        old.map(|t| t.0.name)
    });
    ADDED.set(new);
    if changed {
        let place = |name: Option<&str>, i| name.map_or(Some(i), find);
        let (a, b) = PAIR.get();
        let is = |i: &usize, dark| at(*i).dark == dark;
        PAIR.set((
            place(names[1], a).filter(|i| is(i, true)).unwrap_or(0),
            place(names[2], b).filter(|i| is(i, false)).unwrap_or(1),
        ));
        take(place(names[0], NOW.get()).unwrap_or(0));
    }
    changed
}
/// Fill the menu.
pub unsafe fn fill(m: HMENU) {
    while RemoveMenu(m, 0, MF_BYPOSITION) != 0 {}
    let line = || AppendMenuW(m, MF_SEPARATOR, 0, null());
    let add = |id, name: &str| AppendMenuW(m, MF_STRING, id, w(name).as_ptr());
    add(15, &locale::text("Switch between light and dark"));
    let all = all();
    let (built, own) = all.split_at(THEMES.len());
    for dark in [true, false] {
        line();
        for (i, t) in built.iter().enumerate().filter(|t| t.1.dark == dark) {
            add(FIRST + i, t.name);
        }
    }
    line();
    for (i, t) in own.iter().enumerate() {
        add(FIRST + THEMES.len() + i, &t.name.replace('&', "&&"));
    }
    add(MAKE, &locale::text("Make your own theme…"));
    add(FOLDER, &locale::text("Open themes folder"));
}
/// Before the menu opens, as there may be other files by now.
pub unsafe fn renew() {
    if scan() {
        fill(chrome::own_menu(MENU))
    }
}
/// Write the theme in use to a new file, as a start.
fn make() -> std::io::Result<PathBuf> {
    let t = at(NOW.get());
    std::fs::create_dir_all(folder())?;
    let names = (1..).map(|n| match n {
        1 => "My theme.txt".to_owned(),
        n => format!("My theme {n}.txt"),
    });
    let file = names.map(|n| folder().join(n)).find(|f| !f.exists());
    let file = file.unwrap_or_default();
    let values = [t.sheet, t.ink, t.accent, t.button, t.select];
    let first = locale::word("Change a color and save this file to see it. The name of the file is the name of the theme.");
    let second = locale::word(
        "You can delete lines. Those colors then come from SwiftPad Dark or SwiftPad Light.",
    );
    let mut text = format!("{first}\r\n{second}\r\n\r\n");
    for (name, value) in PARTS.iter().zip(values.iter().chain(&t.roles)) {
        text += &format!("{name} = #{value:06X}\r\n")
    }
    std::fs::write(&file, text)?;
    Ok(file)
}
impl App {
    /// The commands at the end of the menu.
    pub unsafe fn own_theme(&mut self, id: usize) {
        if id == FOLDER {
            let _ = std::fs::create_dir_all(folder());
            let path = wide(&folder());
            late::ShellExecuteW(
                self.h,
                w("open").as_ptr(),
                path.as_ptr(),
                null(),
                null(),
                SW_SHOW,
            );
            return;
        }
        match make() {
            Ok(file) => {
                let name = file.file_stem().and_then(|n| n.to_str()).map(str::to_owned);
                renew();
                if let Some(i) = name.and_then(|n| find(&n)) {
                    choose(i);
                }
                self.recolor();
                self.open(Some(file), false)
            }
            Err(e) => sheet::tell(
                self.h,
                Tone::Fail,
                "Couldn't make the theme",
                &e.to_string(),
            ),
        }
    }
    /// One of the files was saved, so show that.
    pub unsafe fn theme_saved(&mut self) {
        renew();
        self.recolor()
    }
    /// Show everything in the theme that is in use now.
    pub unsafe fn recolor(&mut self) {
        let dark = at(NOW.get()).dark;
        UI.with(|u| u.borrow_mut().dark = dark);
        chrome::menu_theme(dark);
        for list in [self.file_list(), self.symbol_list()] {
            if !list.is_null() {
                chrome::theme(list, dark);
            }
        }
        redraw(self.symbol_list());
        redraw(self.landing.get().copied().unwrap_or(null_mut()));
        for d in &self.docs {
            d.theme()
        }
        InvalidateRect(self.h, null(), 1);
        redraw(self.file_list());
        prompt::frame();
        redraw(prompt::window());
        if plugin::on() {
            dock::recolor();
            plugin::note(plugin::DARK, 0);
            plugin::note(plugin::STYLES, self.d().h as usize);
        }
    }
}
pub fn now() -> usize {
    NOW.get()
}
/// The theme in use. Some parts of plugins are always dark or light, so ask for that.
fn pick(dark: bool) -> (usize, &'static Theme) {
    let i = NOW.get();
    let i = match at(i).dark == dark {
        true => i,
        false if dark => PAIR.get().0,
        false => PAIR.get().1,
    };
    (i, at(i))
}
/// Use this theme. Says whether it is dark.
fn take(i: usize) -> bool {
    let dark = at(i).dark;
    let (a, b) = PAIR.get();
    PAIR.set(if dark { (i, b) } else { (a, i) });
    NOW.set(i);
    dark
}
/// The one that the sun and moon button shows next.
pub fn other() -> usize {
    let (dark, light) = PAIR.get();
    if at(NOW.get()).dark {
        light
    } else {
        dark
    }
}
fn find(name: &str) -> Option<usize> {
    match name {
        // What earlier versions wrote.
        "dark" => Some(0),
        "light" => Some(1),
        name => all().iter().position(|t| t.name == name),
    }
}
/// The file has the theme in use, and then the one to switch to.
fn read(text: &str) -> bool {
    let mut names = text.lines().map(|l| find(l.trim()));
    let first = names.next().flatten().unwrap_or(0);
    if let Some(i) = names.next().flatten() {
        take(i);
    }
    take(first)
}
pub fn load() -> bool {
    scan();
    read(&std::fs::read_to_string(prefs::folder().join("appearance")).unwrap_or_default())
}
/// Use this theme from now on.
pub fn choose(i: usize) -> bool {
    let dark = take(i);
    let text = format!("{}\n{}\n", at(i).name, at(other()).name);
    prefs::write("appearance", &text);
    dark
}
/// Mix in this many percent of another colour.
fn mix(a: u32, b: u32, percent: u32) -> u32 {
    blend(a, b, percent * 255 / 100)
}
pub fn colors(dark: bool) -> Colors {
    let (i, t) = pick(dark);
    let own = |v: [u32; 11]| {
        let [bg, pane, sheet, ink, sub, line, hover, active, accent, purple, rail] = v;
        Colors {
            bg,
            pane,
            sheet,
            ink,
            sub,
            line,
            hover,
            active,
            accent,
            purple,
            rail,
            dark,
        }
    };
    let (s, ink) = (t.sheet, t.ink);
    own(match i {
        0 => [
            0x15171e, 0x191b23, 0x1e2029, 0xe3e6f0, 0x979eb2, 0x2c2f3c, 0x2a2d3a, 0x353150,
            0xb9acff, 0x6f55dc, 0x262935,
        ],
        1 => [
            0xeef0f5, 0xf6f7fa, 0xffffff, 0x20263a, 0x5e677d, 0xd9dde7, 0xe0e3ec, 0xe3deff,
            0x5840c4, 0x6950da, 0xffffff,
        ],
        _ if dark => [
            mix(s, 0, 28),
            mix(s, 0, 15),
            s,
            mix(ink, 0xffffff, 12),
            mix(s, ink, 73),
            mix(s, ink, 13),
            mix(s, ink, 11),
            mix(s, t.accent, 22),
            t.accent,
            t.button,
            mix(s, ink, 6),
        ],
        _ => [
            mix(s, ink, 7),
            mix(s, ink, 3),
            s,
            mix(ink, 0, 15),
            mix(s, ink, 80),
            mix(s, ink, 15),
            mix(s, ink, 12),
            mix(s, t.accent, 15),
            t.accent,
            t.button,
            mix(s, 0xffffff, 55),
        ],
    })
}
/// The colours in the sample that the menu shows for a theme: behind the text, the text,
/// and some of the code.
pub fn sample(id: usize) -> Option<[u32; 5]> {
    let t = get(id.checked_sub(FIRST)?)?;
    Some([t.sheet, t.ink, t.roles[3], t.roles[2], t.roles[1]])
}
pub fn role(role: lang::Role, dark: bool) -> u32 {
    pick(dark).1.roles[role as usize]
}
pub fn look(dark: bool) -> Look {
    let (i, t) = pick(dark);
    let (s, ink) = (t.sheet, t.ink);
    let marks = if dark {
        [0x8f80e8, 0xd8606f, 0x48b083]
    } else {
        [0x7a66e0, 0xe0525f, 0x35a56a]
    };
    let mut look = Look {
        text: ink,
        numbers: mix(s, ink, if dark { 42 } else { 55 }),
        select: t.select,
        row: mix(s, ink, if dark { 5 } else { 4 }),
        guides: mix(s, ink, 25),
        folds: mix(s, ink, if dark { 36 } else { 42 }),
        found: mix(s, t.accent, if dark { 48 } else { 35 }),
        warn: mix(s, t.roles[7], if dark { 12 } else { 8 }),
        cells: mix(s, ink, if dark { 24 } else { 26 }),
        tints: [
            mix(s, marks[0], if dark { 18 } else { 14 }),
            mix(s, marks[1], if dark { 22 } else { 17 }),
            mix(s, marks[2], if dark { 20 } else { 17 }),
            mix(s, if dark { 0 } else { ink }, if dark { 20 } else { 6 }),
        ],
        marks,
    };
    match i {
        0 => {
            (look.numbers, look.row, look.guides) = (0x5f6780, 0x242733, 0x4a5068);
            (look.folds, look.found, look.warn) = (0x5c647c, 0x5d50a8, 0x33232c);
            look.cells = 0x454a5e;
            look.tints = [0x2f2c47, 0x43262f, 0x1f3a31, 0x181a21];
        }
        1 => {
            (look.numbers, look.row, look.guides) = (0x9aa1b3, 0xf5f6fb, 0xb4bacb);
            (look.folds, look.found, look.warn) = (0xa3aabc, 0xbfb2ff, 0xfdeef0);
            look.cells = 0xc3c9d8;
            look.tints = [0xeeebff, 0xffe4e7, 0xdff5e6, 0xf1f2f6];
        }
        _ => {}
    }
    look
}
#[cfg(test)]
mod tests {
    use super::*;
    /// How well two colours stand apart, from 1 to 21.
    fn contrast(a: u32, b: u32) -> f64 {
        let light = |c: u32| {
            let part = |s: u32| {
                let v = f64::from(c >> s & 255) / 255.0;
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }
    #[test]
    fn every_theme_is_easy_to_read() {
        let mut bad = vec![];
        for (i, t) in THEMES.iter().enumerate() {
            let c = colors(take(i));
            let l = look(t.dark);
            let mut check = |what: &str, a, b, least| {
                let v = contrast(a, b);
                if v < least {
                    bad.push(format!("{}: {what} {v:.2}, needs {least}", t.name))
                }
            };
            for (n, back) in [c.bg, c.pane, c.sheet, c.rail, c.hover, c.active]
                .into_iter()
                .enumerate()
            {
                check(&format!("text on {n}"), c.ink, back, 4.5);
                check(&format!("accent on {n}"), c.accent, back, 3.0);
                check(&format!("softer text on {n}"), c.sub, back, 3.0);
            }
            check("button", 0xffffff, c.purple, 4.5);
            check("editor", l.text, c.sheet, 4.5);
            check("selected text", l.text, l.select, 4.0);
            check("selection", l.select, c.sheet, 1.15);
            for (n, v) in t.roles.into_iter().enumerate() {
                check(
                    &format!("role {n}"),
                    v,
                    c.sheet,
                    if n == 0 { 3.5 } else { 4.0 },
                );
            }
        }
        take(0);
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
    #[test]
    fn remembers_the_theme_and_the_one_before() {
        let name = |i: usize| THEMES[i].name;
        for (text, now, next) in [
            ("dark", "SwiftPad Dark", "SwiftPad Light"),
            ("light", "SwiftPad Light", "SwiftPad Dark"),
            ("", "SwiftPad Dark", "SwiftPad Light"),
            ("Nord\nPaper\n", "Nord", "Paper"),
            ("Paper\nNord\n", "Paper", "Nord"),
            ("Gone\nAlso gone", "SwiftPad Dark", "SwiftPad Light"),
        ] {
            PAIR.set((0, 1));
            read(text);
            assert_eq!((name(super::now()), name(other())), (now, next), "{text}");
        }
        PAIR.set((0, 1));
        take(0);
    }
    #[test]
    fn reads_own_themes() {
        // The one from the request: an eye-care background with black text.
        let t = complete(
            "a",
            own("note\nBackground = #C7EDCC\ntext=000000\ntext = oops\n"),
        )
        .unwrap();
        assert_eq!((t.sheet, t.ink, t.dark), (0xc7edcc, 0, false));
        assert_eq!(t.roles, THEMES[1].roles);
        let t = complete("a", own("background = #101010")).unwrap();
        assert!(t.dark && t.ink == THEMES[0].ink);
        for bad in [
            "",
            "hello",
            "text = red",
            "text = #12345",
            "text = #12345é",
            "= #123456",
        ] {
            assert!(complete("a", own(bad)).is_none(), "{bad}");
        }
        let xml = r#"<NotepadPlus><LexerStyles><LexerType name="cpp" desc="C++" ext="">
            <WordsStyle name="COMMENT" styleID="1" fgColor="008000" bgColor="C7EDCC" />
            <WordsStyle name="STRING" styleID="6" fgColor="808080" bgColor="C7EDCC" /></LexerType>
            <LexerType name="java"><WordsStyle name="STRING" fgColor="FF0000" /></LexerType></LexerStyles>
            <GlobalStyles><WidgetStyle name="Default Style" styleID="32" fgColor="000000" bgColor="C7EDCC" />
            <WidgetStyle name="Selected text colour" styleID="0" bgColor="C0C0C0" /></GlobalStyles></NotepadPlus>"#;
        let t = complete("a", styler(xml)).unwrap();
        assert_eq!((t.sheet, t.ink, t.select), (0xc7edcc, 0, 0xc0c0c0));
        assert_eq!((t.roles[0], t.roles[2]), (0x008000, 0x808080));
    }
}
