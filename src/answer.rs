//! Answers the questions that Notepad++ plugins ask the main window, and does what
//! they ask for. A plugin knows a tab by its number, which is the editor's handle.
use super::*;
use plugin::{look, with};
use std::{fs, mem::replace};

/// The first message, and the first of those about the current file.
pub const FIRST: u32 = 2024;
pub const FILE: u32 = 4024;
/// Plugins look at the version to see what they can use: 8.9.9.1.
const VERSION: isize = 8 << 16 | 991;

/// Languages by the number that plugins use. 15 stands for one without a number.
const LANGUAGES: [(i32, &str); 34] = [
    (0, "Plain text"),
    (1, "PHP"),
    (2, "C"),
    (3, "C++"),
    (4, "C#"),
    (6, "Java"),
    (8, "HTML"),
    (9, "XML"),
    (10, "Makefile"),
    (11, "Pascal"),
    (12, "Batch"),
    (13, "INI"),
    (15, "Kotlin"),
    (15, "Markdown"),
    (17, "SQL"),
    (18, "Visual Basic"),
    (20, "CSS"),
    (21, "Perl"),
    (22, "Python"),
    (23, "Lua"),
    (26, "Shell"),
    (33, "Diff"),
    (36, "Ruby"),
    (48, "CMake"),
    (49, "YAML"),
    (53, "PowerShell"),
    (54, "R"),
    (57, "JSON"),
    (58, "JavaScript"),
    (64, "Swift"),
    (81, "Rust"),
    (85, "TypeScript"),
    (90, "Go"),
    (92, "TOML"),
];
/// The other languages of Notepad++, which plugins may ask for by number.
#[rustfmt::skip]
const UNKNOWN: [(i32, &str); 62] = [
    (5, "Objective-C"), (7, "RC"), (14, "NFO"), (16, "ASP"), (19, "Embedded JS"), (24, "TeX"),
    (25, "Fortran free form"), (27, "ActionScript"), (28, "NSIS"), (29, "TCL"), (30, "Lisp"),
    (31, "Scheme"), (32, "Assembly"), (34, "Properties file"), (35, "PostScript"),
    (37, "Smalltalk"), (38, "VHDL"), (39, "KiXtart"), (40, "AutoIt"), (41, "CAML"), (42, "Ada"),
    (43, "Verilog"), (44, "MATLAB"), (45, "Haskell"), (46, "Inno Setup"),
    (47, "Internal Search"), (50, "COBOL"), (51, "Gui4Cli"), (52, "D"), (55, "JSP"),
    (56, "CoffeeScript"), (59, "Fortran fixed form"), (60, "BaanC"), (61, "S-Record"),
    (62, "Intel HEX"), (63, "Tektronix extended HEX"), (65, "ASN.1"), (66, "AviSynth"),
    (67, "BlitzBasic"), (68, "PureBasic"), (69, "FreeBASIC"), (70, "Csound"), (71, "Erlang"),
    (72, "ESCRIPT"), (73, "Forth"), (74, "LaTeX"), (75, "MMIXAL"), (76, "Nim"),
    (77, "Nncrontab"), (78, "OScript"), (79, "REBOL"), (80, "registry"), (82, "Spice"),
    (83, "txt2tags"), (84, "Visual Prolog"), (86, "JSON5"), (87, "mssql"), (88, "GDScript"),
    (89, "Hollywood"), (91, "Raku"), (93, "SAS"), (94, "Error List"),
];
/// The number of the first language that comes from a plugin.
const ADDED: i32 = 95;
/// Menu commands of Notepad++, and the ones here that do the same.
#[rustfmt::skip]
const COMMANDS: [(usize, usize); 102] = [
    (41001, 1), (41002, 2), (41003, 7), (41004, 303), (41005, 304), (41006, 4),
    (41007, 6), (41008, 5), (41010, 346), (41011, 8), (41014, 301), (41015, 302),
    (41019, 308), (41020, 348), (41021, 307), (41022, 3), (41023, 349), (41027, 348),
    (42001, 2177), (42002, 2178), (42003, 2176), (42004, 2011), (42005, 2179),
    (42006, 2180), (42007, 2013), (42008, 2327), (42009, 2328), (42010, 2469),
    (42013, 318), (42014, 2620), (42015, 2621), (42016, 2341), (42017, 2340),
    (42018, 51), (42019, 51), (42021, 52), (42022, 325), (42023, 326), (42024, 313),
    (42028, 344), (42029, 328), (42030, 329), (42031, 330), (42042, 314),
    (42046, 316), (42053, 317), (42054, 317), (42055, 315), (42056, 315),
    (42059, 26), (42060, 310), (42061, 311), (42067, 319), (42071, 320),
    (42077, 27), (42079, 27), (42083, 312),
    (43001, 10), (43002, 20), (43003, 11), (43004, 12), (43005, 22), (43006, 23),
    (43007, 324), (43008, 323), (43009, 334), (43010, 21), (43013, 48),
    (43014, 336), (43015, 337),
    (44010, 58), (44019, 24), (44020, 372), (44022, 13), (44023, 2333),
    (44024, 2334), (44025, 24), (44026, 25), (44029, 59), (44032, 371),
    (44033, 28), (44034, 370), (44080, 374), (44084, 500), (44085, 14),
    (44095, 9), (44096, 377), (44097, 375), (10002, 49),
    (45001, 31), (45002, 32), (45003, 33), (45004, 394), (45005, 35), (45006, 37),
    (45007, 36), (45008, 34), (45009, 394), (45010, 34), (45011, 35), (45012, 37),
    (45013, 36),
];
/// The language menu of Notepad++, with the number of each language.
#[rustfmt::skip]
const LANGUAGE_MENU: [(usize, i32); 32] = [
    (46002, 2), (46003, 3), (46004, 6), (46005, 8), (46006, 9), (46007, 58),
    (46008, 1), (46010, 20), (46011, 11), (46012, 22), (46013, 21), (46016, 0),
    (46018, 10), (46019, 13), (46020, 17), (46021, 18), (46022, 12), (46023, 4),
    (46024, 23), (46027, 26), (46034, 33), (46037, 36), (46048, 48), (46049, 49),
    (46053, 53), (46054, 54), (46057, 57), (46063, 64), (46080, 81), (46084, 85),
    (46089, 90), (46091, 92),
];

/// Moves a tab to the other side of the split view.
const OTHER_SIDE: usize = 10001;

/// A command here for one in the menu of Notepad++.
fn translate(id: usize) -> Option<(usize, isize)> {
    match id {
        // Tab 1 to 9.
        44086..=44094 => Some((100, (id - 44085) as isize)),
        46000.. => {
            let n = LANGUAGE_MENU.iter().find(|c| c.0 == id)?.1;
            let own = language(n)?;
            Some((400 + lang::place(own), 0))
        }
        _ => COMMANDS.iter().find(|c| c.0 == id).map(|c| (c.1, 0)),
    }
}
/// Do what this command of Notepad++ does. False if there is no such thing here.
pub unsafe fn menu(h: HWND, id: usize) -> bool {
    if id == OTHER_SIDE {
        return with(|a| a.change_side()).is_some();
    }
    let Some((id, arg)) = translate(id) else {
        return false;
    };
    // Closing the window has to wait until the plugin is done.
    if id == 8 || with(|a| a.command(id, arg)).is_none() {
        PostMessageW(h, CMD, id, arg);
    }
    true
}

unsafe fn length(p: *const u16) -> usize {
    (0..32767).take_while(|&i| *p.add(i) != 0).count()
}
unsafe fn string(p: isize) -> Option<String> {
    let p = p as *const u16;
    (!p.is_null()).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(p, length(p))))
}
unsafe fn path(p: isize) -> Option<PathBuf> {
    let p = p as *const u16;
    if p.is_null() || *p == 0 {
        return None;
    }
    let s = OsString::from_wide(std::slice::from_raw_parts(p, length(p)));
    Some(std::path::absolute(&s).unwrap_or_else(|_| s.into()))
}
/// Copy text to a plugin that has room for `room` characters. 0 means that it
/// didn't say, and then a path has to fit.
unsafe fn give(text: &[u16], room: usize, to: isize) -> bool {
    let room = if room == 0 { 260 } else { room };
    let fits = to != 0 && text.len() < room;
    if fits {
        let to = to as *mut u16;
        copy_nonoverlapping(text.as_ptr(), to, text.len());
        *to.add(text.len()) = 0;
    }
    fits
}
fn units(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().collect()
}
/// Give a text and answer with its length. Without a buffer that's all.
unsafe fn give_length(text: &[u16], room: usize, to: isize) -> isize {
    if to == 0 || give(text, room, to) {
        text.len() as _
    } else {
        0
    }
}
fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b)
}
/// The path of a tab, or its name when it has none.
unsafe fn place(d: &Doc) -> Vec<u16> {
    match &d.path {
        Some(p) => units(p),
        None => units(d.name().trim_start_matches("● ")),
    }
}
impl App {
    /// The tabs on one side of the split view. 0 is the left one, which has all tabs
    /// except for the one on the right.
    fn on_side(&self, side: usize) -> Vec<usize> {
        let right = self.panes.map(|p| p.1);
        let here = |d: &Doc| (Some(d.h) == right) == (side == 1);
        let all = self.docs.iter().enumerate();
        all.filter(|(_, d)| here(d)).map(|(i, _)| i).collect()
    }
    /// Move the current tab to the other side. The right one only ever has one tab,
    /// so the one that was there comes back.
    unsafe fn change_side(&mut self) {
        if self.compare.is_some() {
            self.end_compare(None);
        }
        let h = self.d().h;
        let left = match self.panes {
            Some((_, r)) if r == h => None,
            Some((_, r)) => Some(r),
            None => self.docs.iter().rev().map(|d| d.h).find(|o| *o != h),
        };
        self.panes = left.map(|l| (l, h));
        self.select(self.i);
        self.refresh();
    }
    fn tab_of(&self, id: usize) -> Option<usize> {
        self.docs.iter().position(|d| d.h as usize == id)
    }
    unsafe fn tab_at(&self, p: &Path) -> Option<usize> {
        let name = || p.file_name().map(units);
        self.docs.iter().position(|d| match &d.path {
            Some(own) => same(own, p),
            None => name() == Some(place(d)),
        })
    }
}
fn language_number(l: &lang::Lang) -> i32 {
    if let Some(i) = lang::place_added(l) {
        return ADDED + i as i32;
    }
    let found = LANGUAGES.iter().find(|v| v.1 == l.name);
    found.map_or(0, |v| v.0)
}
fn language(n: i32) -> Option<&'static lang::Lang> {
    // JavaScript has another number inside a web page.
    let n = if n == 19 { 58 } else { n };
    if n >= ADDED {
        return lang::get_added((n - ADDED) as usize);
    }
    lang::named(LANGUAGES.iter().find(|v| v.0 == n)?.1)
}
unsafe fn set_language(id: usize, n: i32) -> bool {
    let Some(l) = language(n) else { return false };
    with(|a| {
        let Some(i) = a.tab_of(id) else { return false };
        a.set_language(i, l);
        a.refresh();
        true
    }) == Some(true)
}
/// ANSI, UTF-8 with BOM, UTF-16 BE and LE, and UTF-8, in the order of Notepad++.
const ENCODINGS: [Encoding; 5] = [
    Encoding::Ansi,
    Encoding::Bom,
    Encoding::Be,
    Encoding::Le,
    Encoding::Utf8,
];

/// Answer a message. `m` is one of Notepad++'s.
pub unsafe fn reply(h: HWND, m: u32, a: usize, b: isize) -> isize {
    if m >= FILE {
        return look(|app| about_file(app, m - FILE, a, b)).unwrap_or(0);
    }
    let current = || look(|a| a.d().h as usize).unwrap_or(0);
    let done = |r: Option<bool>| (r == Some(true)) as isize;
    match m - FIRST {
        4 => {
            if b != 0 {
                *(b as *mut i32) = look(plugin::side).unwrap_or(0) as i32;
            }
            1
        }
        5 => {
            if b != 0 {
                *(b as *mut i32) = look(|a| language_number(a.d().lang)).unwrap_or(0);
            }
            1
        }
        6 => set_language(current(), b as i32) as _,
        7 => look(|a| match b {
            0 => a.docs.len(),
            n => a.on_side((n - 1) as usize & 1).len(),
        })
        .unwrap_or(0) as _,
        8 | 17 | 18 => look(|app| {
            let tabs = match m - FIRST {
                8 => (0..app.docs.len()).collect(),
                n => app.on_side(n as usize - 17),
            };
            let names = std::slice::from_raw_parts(a as *const isize, tabs.len().min(b as usize));
            for (&i, &to) in tabs.iter().zip(names) {
                let mut name = place(&app.docs[i]);
                name.truncate(259);
                give(&name, 0, to);
            }
            names.len()
        })
        .unwrap_or(0) as _,
        12 => {
            plugin::dialog(b as HWND, a == 0);
            b
        }
        13 => {
            let files = path(b).and_then(|p| session_files(&p));
            if a != 0 {
                *(a as *mut i32) = files.is_some() as i32;
            }
            files.map_or(0, |f| f.len()) as _
        }
        14 => {
            let files = path(b).and_then(|p| session_files(&p));
            let Some(files) = files.filter(|_| a != 0) else {
                return 0;
            };
            for (i, f) in files.iter().enumerate() {
                let mut name = units(f);
                name.truncate(259);
                give(&name, 0, *(a as *const isize).add(i));
            }
            1
        }
        15 => {
            #[repr(C)]
            struct Session {
                to: isize,
                count: i32,
                files: *const isize,
            }
            let Some(s) = (b as *const Session).as_ref() else {
                return 0;
            };
            let files = (0..s.count.max(0) as usize).filter_map(|i| path(*s.files.add(i)));
            let files: Vec<_> = files.collect();
            let saved = path(s.to).is_some_and(|to| write_session(&to, &files, 0));
            if saved {
                s.to
            } else {
                0
            }
        }
        16 => {
            let open = look(|a| {
                let files: Vec<_> = a.docs.iter().filter_map(|d| d.path.clone()).collect();
                let front = files.iter().position(|p| Some(p) == a.d().path.as_ref());
                (files, front.unwrap_or(0))
            });
            let saved = path(b)
                .zip(open)
                .is_some_and(|(to, (files, front))| write_session(&to, &files, front));
            if saved {
                b
            } else {
                0
            }
        }
        20 => plugin::new_editor(if b == 0 { h } else { b as HWND }) as _,
        // Plugins of long ago ended their editors here. That happens by itself now.
        21 => 1,
        22 => 0,
        23 => look(|a| {
            let side = b as usize & 1;
            let front = match a.panes {
                Some((l, r)) => [l, r][side],
                None if side == 1 => return -1,
                None => a.d().h,
            };
            let tabs = a.on_side(side);
            let at = tabs.iter().position(|&i| a.docs[i].h == front);
            at.map_or(-1, |i| i as isize)
        })
        .unwrap_or(-1),
        24 => {
            let Some(text) = string(b).filter(|_| a < 6) else {
                return 0;
            };
            use chrome::Stat::*;
            let part = [Language, Size, Caret, Eol, Encoding, Insert]
                .into_iter()
                .nth(a);
            chrome::say(h, part.unwrap(), text);
            1
        }
        25 if a == 0 => plugin::menu() as _,
        25 => chrome::menu_handle() as _,
        26 | 27 => -1,
        28 => with(|app| {
            if let Some(&i) = app.on_side(a & 1).get(b as usize) {
                app.select(i)
            }
        })
        .is_some() as _,
        29 => done(with(|app| {
            if let Some(p) = path(a as isize).filter(|p| p.is_dir()) {
                app.folder(p)
            }
            app.command(48, 0);
            true
        })),
        30 | 31 => {
            dock::show(b as HWND, m - FIRST == 30);
            0
        }
        32 => {
            dock::update(b as HWND);
            0
        }
        33 => {
            if let Some(d) = (b as *const dock::Data).as_ref() {
                dock::register(d);
            }
            0
        }
        34 => {
            let files = path(b).and_then(|p| session_files(&p)).unwrap_or_default();
            with(|a| {
                for f in files.into_iter().filter(|f| f.exists()) {
                    a.open(Some(f), false)
                }
            });
            0
        }
        35 => {
            if let Some(name) = string(b) {
                dock::view(&name)
            }
            0
        }
        36 => {
            let Some(p) = path(b) else { return 0 };
            done(with(|app| {
                app.tab_at(&p).is_some_and(|i| app.load_again(i, a != 0))
            }))
        }
        37 => {
            let Some(p) = path(b) else { return 0 };
            done(with(|a| a.tab_at(&p).map(|i| a.select(i)).is_some()))
        }
        38 => done(with(|a| {
            let done = a.save(false);
            a.refresh();
            done
        })),
        39 => with(|a| a.command(6, 0)).is_some() as _,
        40 => {
            plugin::tick(a, b != 0);
            1
        }
        41 | 101 => {
            // A bitmap, an icon, and sometimes an icon for the dark theme.
            let p = b as *const isize;
            if p.is_null() {
                return 0;
            }
            let dark = if m - FIRST == 101 { *p.add(2) } else { 0 };
            chrome::add_tool(chrome::Extra {
                id: a,
                bitmap: *p as _,
                icon: *p.add(1) as _,
                dark: dark as _,
            });
            1
        }
        42 => windows_version(),
        43 => {
            let Some(file) = string(b) else { return 0 };
            dock::by_name(string(a as isize).as_deref(), &file) as _
        }
        44 => {
            with(|a| {
                let i = a.i;
                a.docs[i].changed = true;
                a.refresh()
            });
            1
        }
        45 => {
            let name = w("uxtheme.dll");
            let dll = LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            GetProcAddress(dll, c"EnableThemeDialogTexture".as_ptr().cast())
                .map_or(0, |f| f as *const () as isize)
        }
        46 => {
            let config = plugin::folder().join("Config");
            let _ = fs::create_dir_all(&config);
            let text = units(&config);
            if b == 0 {
                text.len() as _
            } else {
                give(&text, a, b) as _
            }
        }
        47 => {
            let Some(file) = string(a as isize) else {
                return 0;
            };
            plugin::tell(&file, b) as _
        }
        48 => plugin::command(h, b as usize & 0xffff, 0) as _,
        49 => {
            let i = look(|app| app.on_side(a & 1).get(b as usize).copied()).flatten();
            if let Some(i) = i {
                PostMessageW(h, CMD, 105, i as _);
            }
            i.is_some() as _
        }
        50 => VERSION,
        57 => look(|app| {
            let i = app.tab_of(a)?;
            let find = |side| Some((side, app.on_side(side).iter().position(|&t| t == i)?));
            let (side, at) = find(0).or_else(|| find(1))?;
            Some((side << 30 | at) as isize)
        })
        .flatten()
        .unwrap_or(-1),
        58 => look(|app| {
            let name = place(&app.docs[app.tab_of(a)?]);
            give(&name, 32768, b);
            Some(name.len() as isize)
        })
        .flatten()
        .unwrap_or(0),
        59 => look(|app| {
            let i = *app.on_side(b as usize & 1).get(a)?;
            Some(app.docs[i].h as isize)
        })
        .flatten()
        .unwrap_or(0),
        60 => current() as _,
        61 => done(with(|app| {
            app.tab_of(a).is_some_and(|i| app.load_again(i, b != 0))
        })),
        64 => tab(a, |d| language_number(d.lang)),
        65 => set_language(a, b as i32) as _,
        66 => tab(a, |d| {
            let i = ENCODINGS.iter().position(|e| *e == d.enc);
            i.unwrap_or(0) as i32
        }),
        67 => {
            let Some(&enc) = ENCODINGS.get(b as usize) else {
                return 0;
            };
            done(with(|app| {
                let i = app.tab_of(a).filter(|&i| app.docs[i].page.is_none());
                i.map(|i| {
                    app.docs[i].enc = enc;
                    app.docs[i].changed = true;
                    app.refresh()
                })
                .is_some()
            }))
        }
        68 => tab(a, |d| d.get(2030) as i32),
        69 if (0..3).contains(&b) => done(with(|app| {
            app.tab_of(a)
                .map(|i| {
                    app.docs[i].line_ends(b as usize);
                    app.docs[i].s(2031, b as usize, 0);
                    app.refresh()
                })
                .is_some()
        })),
        76 => {
            let keys = plugin::keys_of(a).filter(|_| b != 0);
            if let Some(keys) = keys {
                *(b as *mut [u8; 4]) = keys
            }
            keys.is_some() as _
        }
        77 => {
            let Some(p) = path(b) else { return 0 };
            done(with(|a| {
                match a.tab_at(&p) {
                    Some(i) => a.select(i),
                    None => a.open(Some(p.clone()), false),
                }
                a.d().path.as_ref().is_some_and(|own| same(own, &p))
            }))
        }
        78 => {
            let Some(p) = path(b) else { return 0 };
            done(with(|app| {
                if a == 0 {
                    let done = app.store(p);
                    app.refresh();
                    return done;
                }
                let d = app.d();
                d.page.is_none() && d.text().and_then(|b| save(&p, b, d.enc)).is_ok()
            }))
        }
        79 => 65001,
        80 => 1,
        81 | 82 | 113 => {
            let kind = match m - FIRST {
                81 => 0,
                82 => 1,
                _ => 2,
            };
            let first = plugin::allocate(kind, a).filter(|_| b != 0);
            if b != 0 {
                *(b as *mut i32) = first.unwrap_or(0) as i32;
            }
            first.is_some() as _
        }
        83 | 84 => {
            let n = a as i32;
            let known = LANGUAGES.iter().chain(&UNKNOWN).find(|l| l.0 == n);
            let name = match known {
                Some((0, _)) => "Normal text",
                Some((_, name)) => name,
                None => match language(n) {
                    Some(l) => l.name,
                    None => return 0,
                },
            };
            let text = match m - FIRST {
                84 if n != 0 => format!("{name} source file"),
                84 => format!("{name} file"),
                _ => name.to_owned(),
            };
            give_length(&units(text), 0, b)
        }
        88 => look(plugin::side).unwrap_or(0) as _,
        90 => look(|a| a.d().s(2481, 32, 0)).unwrap_or(0),
        91 => look(|a| a.d().s(2482, 32, 0)).unwrap_or(0),
        94 => {
            let Some(p) = path(b) else { return 0 };
            done(with(|a| {
                let Some(i) = a.tab_at(&p) else { return false };
                let front = replace(&mut a.i, i);
                let done = a.save(false);
                a.i = front;
                a.refresh();
                done
            }))
        }
        96 => plugin::drop_keys(a) as _,
        97 => give_length(&units(plugin::folder()), a, b),
        105 => prefs::get().indent as _,
        106 => features::recording() as _,
        107 => UI.with(|u| u.borrow().dark) as _,
        108 => {
            let to = b as *mut [u32; 12];
            if a != size_of::<[u32; 12]>() || to.is_null() {
                return 0;
            }
            let c = chrome::colors(true);
            // Backgrounds: usual, softer, hot, deepest and for errors. Text: usual,
            // darker, disabled and links. Edges: usual, hot and disabled.
            *to = [
                c.pane, c.rail, c.hover, c.bg, 0x5a2a34, c.ink, c.sub, 0x6b7186, c.accent, c.line,
                c.sub, c.line,
            ]
            .map(rgb);
            1
        }
        109 => {
            let all: Vec<_> = std::env::args_os().skip(1).collect();
            give_length(&units(all.join(std::ffi::OsStr::new(" "))), a, b)
        }
        110 => {
            let name = string(b).unwrap_or_default();
            lexer(&name)
        }
        111 => edit::BOOKMARK as _,
        112 => {
            dark::dress(b as HWND);
            a as _
        }
        114 => -1,
        115 => {
            let Some(name) = string(b) else { return 0 };
            done(with(|app| {
                let id = if a as i32 == -1 {
                    app.d().h as usize
                } else {
                    a
                };
                let i = app.tab_of(id).filter(|&i| app.docs[i].path.is_none());
                i.map(|i| {
                    app.docs[i].title = Some(name);
                    app.refresh()
                })
                .is_some()
            }))
        }
        117 => {
            plugin::report_also(b as usize);
            1
        }
        119 => give_length(&units(prefs::folder()), a, b),
        _ => 0,
    }
}
/// Something about the tab with this number, or -1.
unsafe fn tab(id: usize, f: impl FnOnce(&Doc) -> i32) -> isize {
    look(|a| Some(f(&a.docs[a.tab_of(id)?])))
        .flatten()
        .unwrap_or(-1) as _
}
/// 14 for Windows 10 and 15 for 11, as Notepad++ counts them.
fn windows_version() -> isize {
    // Shared by Windows with every program: the build number.
    let build = unsafe { *(0x7ffe_0260 as *const u32) } & 0xffff;
    if build >= 22000 {
        15
    } else {
        14
    }
}
/// Questions about the current file: its path or a part of it, and the caret.
unsafe fn about_file(app: &App, what: u32, room: usize, to: isize) -> isize {
    let d = app.d();
    let file = PathBuf::from(OsString::from_wide(&place(d)));
    let part = |p: Option<&std::ffi::OsStr>| p.map(units).unwrap_or_default();
    let exe = std::env::current_exe().unwrap_or_default();
    let line = d.s(2166, d.get(2008), 0) as usize;
    let text = |(from, to): (usize, usize)| {
        let bytes = d.slice(from, to.min(from + 0xffff));
        units(String::from_utf8_lossy(&bytes).as_ref())
    };
    let text = match what {
        1 => place(d),
        2 => part(file.parent().map(|p| p.as_os_str())),
        3 => part(file.file_name()),
        4 => part(file.file_stem()),
        5 => {
            let mut v = part(file.extension());
            if !v.is_empty() {
                v.insert(0, b'.' as u16)
            }
            v
        }
        6 | 11 => {
            let marked = d.range();
            if marked.0 != marked.1 {
                text(marked)
            } else if what == 6 {
                d.word().map(text).unwrap_or_default()
            } else {
                name_at(d)
            }
        }
        // Plugins look for their own files in `plugins` inside this folder.
        7 => units(prefs::folder()),
        8 => return line as _,
        9 => return d.s(2129, d.get(2008), 0),
        10 => units(&exe),
        12 => text((d.s(2167, line, 0) as usize, d.s(2136, line, 0) as usize)),
        _ => return 0,
    };
    give(&text, room, to) as _
}
/// The file name around the caret.
unsafe fn name_at(d: &Doc) -> Vec<u16> {
    let caret = d.get(2008);
    let line = d.s(2166, caret, 0) as usize;
    let start = d.s(2167, line, 0) as usize;
    let text = d.slice(start, d.s(2136, line, 0) as usize);
    let at = caret - start;
    let ends = |c: &u8| b" \t\"'<>|*?()[]{},;=".contains(c);
    let from = text[..at].iter().rposition(ends).map_or(0, |i| i + 1);
    let to = text[at..]
        .iter()
        .position(ends)
        .map_or(text.len(), |i| at + i);
    units(String::from_utf8_lossy(&text[from..to]).as_ref())
}

const ESCAPES: [(&str, &str); 5] = [
    ("&amp;", "&"),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&quot;", "\""),
    ("&apos;", "'"),
];
/// The files in a session that Notepad++ saved. None if it isn't one.
fn session_files(p: &Path) -> Option<Vec<PathBuf>> {
    let text = fs::read_to_string(p).ok()?;
    let inside = text.split_once("<Session")?.1;
    let files = inside.split("<File ").skip(1).filter_map(|f| {
        let f = f.split_once('>').map_or(f, |f| f.0);
        let mut name = f.split_once("filename=\"")?.1.split_once('"')?.0.to_owned();
        for (from, to) in ESCAPES.iter().rev() {
            name = name.replace(from, to)
        }
        Some(name.into())
    });
    Some(files.collect())
}
fn write_session(to: &Path, files: &[PathBuf], front: usize) -> bool {
    let mut text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<NotepadPlus>\r\n    \
         <Session activeView=\"0\">\r\n        <mainView activeIndex=\"{front}\">\r\n"
    );
    for f in files {
        let mut name = f.to_string_lossy().into_owned();
        for (to, from) in ESCAPES {
            name = name.replace(from, to)
        }
        text += &format!("            <File filename=\"{name}\" />\r\n");
    }
    text += "        </mainView>\r\n        <subView activeIndex=\"0\" />\r\n    </Session>\r\n</NotepadPlus>\r\n";
    fs::write(to, text).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sessions_come_back() {
        let to = std::env::temp_dir().join(format!("swiftpad-session-{}.xml", std::process::id()));
        let files = [
            PathBuf::from("C:\\a & b\\<1>.txt"),
            "D:\\it's \"x\" &lt;.c".into(),
        ];
        assert!(write_session(&to, &files, 1));
        assert_eq!(session_files(&to).unwrap(), files);
        fs::write(&to, "<html>").unwrap();
        assert!(session_files(&to).is_none());
        fs::remove_file(to).unwrap();
    }
    #[test]
    fn every_language_is_known() {
        for l in lang::all() {
            assert!(LANGUAGES.iter().any(|v| v.1 == l.name), "{}", l.name);
        }
        for (n, name) in LANGUAGES {
            assert!(lang::named(name).is_some(), "{name}");
            assert!(n == 15 || language_number(language(n).unwrap()) == n);
        }
        assert_eq!(translate(41006), Some((4, 0)));
        assert_eq!(translate(44087), Some((100, 2)));
        assert_eq!(translate(46016), Some((400, 0)));
        assert!(translate(46057).is_some());
        assert!(translate(49999).is_none());
    }
}
