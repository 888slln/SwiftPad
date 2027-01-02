//! Small text files in %LOCALAPPDATA%\SwiftPad: preferences and recent files.
use super::*;
use std::{fs, time::Instant};

/// Where they are. The folder may not be there yet, so write to it with `write`.
pub fn folder() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("SwiftPad")
}
/// Write one of the small files, and make the folder if it isn't there.
pub fn write(name: &str, text: &str) {
    let file = folder().join(name);
    if fs::write(&file, text).is_err() {
        let _ = fs::create_dir_all(folder());
        let _ = fs::write(file, text);
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub font: String,
    /// The language of SwiftPad, or nothing to follow Windows.
    pub language: String,
    pub size: i32,
    pub tab: i32,
    pub spaces: bool,
    pub indent: bool,
    pub complete: bool,
    pub close: bool,
    pub numbers: bool,
    pub guides: bool,
    pub wrap: bool,
    pub blanks: bool,
    pub ends: bool,
    pub map: bool,
    /// Show CSV files in columns.
    pub table: bool,
    /// Show Markdown with its formatting.
    pub markdown: bool,
    pub outline: bool,
    /// Keep tabs and unsaved text after closing.
    pub remember: bool,
    /// Get new versions from GitHub.
    pub updates: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            font: "Cascadia Mono".into(),
            language: String::new(),
            size: 10,
            tab: 4,
            spaces: false,
            indent: true,
            complete: true,
            close: false,
            numbers: true,
            guides: true,
            wrap: false,
            blanks: false,
            ends: false,
            map: false,
            table: true,
            markdown: false,
            outline: false,
            remember: true,
            updates: true,
        }
    }
}
impl Prefs {
    fn switches(&mut self) -> [(&'static str, &mut bool); 15] {
        [
            ("spaces", &mut self.spaces),
            ("indent", &mut self.indent),
            ("complete", &mut self.complete),
            ("close", &mut self.close),
            ("numbers", &mut self.numbers),
            ("guides", &mut self.guides),
            ("wrap", &mut self.wrap),
            ("whitespace", &mut self.blanks),
            ("line-ends", &mut self.ends),
            ("map", &mut self.map),
            ("columns", &mut self.table),
            ("markdown", &mut self.markdown),
            ("functions", &mut self.outline),
            ("remember", &mut self.remember),
            ("updates", &mut self.updates),
        ]
    }
    fn parse(text: &str) -> Self {
        let mut p = Self::default();
        for (key, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let v = v.trim();
            match key.trim() {
                "font" if !v.is_empty() && v.len() < 32 => p.font = v.into(),
                "language" if v.len() < 32 => p.language = v.into(),
                "size" => p.size = v.parse().unwrap_or(p.size).clamp(6, 40),
                "tab" => p.tab = v.parse().unwrap_or(p.tab).clamp(1, 16),
                key => {
                    for (name, flag) in p.switches() {
                        if name == key {
                            *flag = v == "on"
                        }
                    }
                }
            }
        }
        p
    }
    fn write(&self) -> String {
        let mut p = self.clone();
        let mut out = format!("font={}\nsize={}\ntab={}\n", p.font, p.size, p.tab);
        if !p.language.is_empty() {
            out += &format!("language={}\n", p.language)
        }
        for (name, flag) in p.switches() {
            out += &format!("{name}={}\n", if *flag { "on" } else { "off" });
        }
        out
    }
    pub fn load() -> Self {
        Self::parse(&fs::read_to_string(folder().join("settings.txt")).unwrap_or_default())
    }
}
pub fn get() -> Prefs {
    UI.with(|u| u.borrow().prefs.clone())
}
pub fn change(f: impl FnOnce(&mut Prefs)) {
    let p = UI.with(|u| {
        let p = &mut u.borrow_mut().prefs;
        f(p);
        p.clone()
    });
    write("settings.txt", &p.write());
}
/// Show a short message in the status bar instead of interrupting with a dialog.
pub fn note(s: impl Into<String>) {
    UI.with(|u| {
        let mut u = u.borrow_mut();
        u.skin.note = locale::text(&s.into());
        u.noted = Some(Instant::now());
        u.status.clear();
    });
}
const RECENT: usize = 10;
pub fn load_recent() -> Vec<PathBuf> {
    fs::read_to_string(folder().join("recent.txt"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .take(RECENT)
        .map(PathBuf::from)
        .collect()
}
pub unsafe fn set_recent(v: Vec<PathBuf>) {
    let text: String = v.iter().map(|p| format!("{}\n", p.display())).collect();
    write("recent.txt", &text);
    show_recent(v);
}
pub unsafe fn add_recent(p: &Path) {
    let mut v = UI.with(|u| u.borrow().skin.recents.clone());
    if v.first().is_some_and(|x| x == p) {
        return;
    }
    v.retain(|x| x != p);
    v.insert(0, p.into());
    v.truncate(RECENT);
    set_recent(v)
}
pub unsafe fn show_recent(v: Vec<PathBuf>) {
    UI.with(|u| u.borrow_mut().skin.recents = v);
    fill_recent();
}
/// Put the recent files in their menu, if there is one yet.
pub unsafe fn fill_recent() {
    let (menu, v) = UI.with(|u| {
        let s = &u.borrow().skin;
        (s.recent, s.recents.clone())
    });
    if menu.is_null() {
        return;
    }
    while DeleteMenu(menu, 0, MF_BYPOSITION) != 0 {}
    for (i, p) in v.iter().enumerate() {
        let name = p.display().to_string().replace('&', "&&");
        AppendMenuW(menu, MF_STRING, 350 + i, w(&name).as_ptr());
    }
    if v.is_empty() {
        AppendMenuW(
            menu,
            MF_STRING | MF_GRAYED,
            0,
            w(locale::word("No recent files")).as_ptr(),
        );
    } else {
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, 360, w(locale::word("Clear list")).as_ptr());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_bad_values() {
        let mut p = Prefs::default();
        p.font = "Consolas".into();
        p.size = 12;
        p.map = true;
        p.indent = false;
        assert_eq!(Prefs::parse(&p.write()), p);
        let odd = Prefs::parse("size=900\ntab=x\nnonsense\nwrap=on\nother=on");
        assert_eq!((odd.size, odd.tab, odd.wrap), (40, 4, true));
    }
}
