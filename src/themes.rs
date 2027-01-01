//! The themes, and which one is in use. SwiftPad's own two have every colour picked by
//! hand. The others give a few, and the rest is mixed from those.
use super::*;
use chrome::{blend, Colors};
use std::cell::Cell;

/// The command of the first theme. The others follow.
pub const FIRST: usize = 600;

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
pub static THEMES: &[Theme] = &[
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
    static NOW: Cell<usize> = const { Cell::new(0) };
    /// The last dark and the last light one, which the sun and moon button goes between.
    static PAIR: Cell<(usize, usize)> = const { Cell::new((0, 1)) };
}
pub fn now() -> usize {
    NOW.get()
}
/// The theme in use. Some parts of plugins are always dark or light, so ask for that.
fn pick(dark: bool) -> (usize, &'static Theme) {
    let i = NOW.get();
    let i = match THEMES[i].dark == dark {
        true => i,
        false if dark => PAIR.get().0,
        false => PAIR.get().1,
    };
    (i, &THEMES[i])
}
/// Use this theme. Says whether it is dark.
fn take(i: usize) -> bool {
    let dark = THEMES[i].dark;
    let (a, b) = PAIR.get();
    PAIR.set(if dark { (i, b) } else { (a, i) });
    NOW.set(i);
    dark
}
/// The one that the sun and moon button shows next.
pub fn other() -> usize {
    let (dark, light) = PAIR.get();
    if THEMES[NOW.get()].dark {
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
        name => THEMES.iter().position(|t| t.name == name),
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
    read(&std::fs::read_to_string(prefs::folder().join("appearance")).unwrap_or_default())
}
/// Use this theme from now on.
pub fn choose(i: usize) -> bool {
    let dark = take(i);
    let text = format!("{}\n{}\n", THEMES[i].name, THEMES[other()].name);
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
    let t = THEMES.get(id.checked_sub(FIRST)?)?;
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
}
