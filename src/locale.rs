//! The language of SwiftPad itself. The code has the English texts, and a file for each
//! other language says what they become. Most texts are looked up right before they show.
use super::*;
use std::cell::Cell;
use std::collections::HashMap;
use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

/// The commands that pick one: as Windows has it, English, and then the files.
pub const FIRST: usize = 740;
pub const LAST: usize = 779;
const BUILT: [&str; 2] = [
    include_str!("../languages/pt-BR.po"),
    include_str!("../languages/zh-CN.po"),
];
/// A text with places that are filled in, such as "Changed {}".
struct Form {
    /// What is between the places.
    parts: Vec<String>,
    /// The name of each place, which is empty for most.
    names: Vec<String>,
    to: String,
    letters: usize,
}
pub struct Language {
    /// Such as "pt-BR".
    pub tag: String,
    pub name: String,
    texts: HashMap<String, String>,
    forms: Vec<Form>,
}
thread_local! {
    static NOW: Cell<Option<&'static Language>> = const { Cell::new(None) };
}
/// The pairs of a .po file. Texts without a translation are left out.
fn pairs(text: &str) -> Vec<(String, String)> {
    let mut all = vec![];
    let (mut from, mut to) = (String::new(), String::new());
    let (mut second, mut skip) = (false, false);
    for line in text.lines().map(str::trim).chain(["msgid \"\""]) {
        let (line, start) = if let Some(rest) = line.strip_prefix("msgid ") {
            if second && !skip && !to.is_empty() {
                all.push((take(&mut from), take(&mut to)))
            }
            from.clear();
            to.clear();
            if second {
                skip = false
            }
            (rest, Some(false))
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            (rest, Some(true))
        } else {
            if line.starts_with("#,") && line.contains("fuzzy") {
                // It belongs to the next text, so finish this one first.
                if second && !skip && !to.is_empty() {
                    all.push((take(&mut from), take(&mut to)))
                }
                (second, skip) = (false, true);
            }
            (line, None)
        };
        second = start.unwrap_or(second);
        let Some(inside) = line.strip_prefix('"').and_then(|l| l.strip_suffix('"')) else {
            continue;
        };
        let out = if second { &mut to } else { &mut from };
        let mut chars = inside.chars();
        while let Some(c) = chars.next() {
            out.push(match c {
                '\\' => match chars.next() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some(c) => c,
                    None => break,
                },
                c => c,
            })
        }
    }
    all
}
/// Split a text at its places.
fn split(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut parts, mut names) = (vec![], vec![]);
    let (mut rest, mut from) = (text, 0);
    while let Some(a) = rest[from..].find('{').map(|i| i + from) {
        let end = rest[a..].find('}').map(|i| i + a);
        let name = end.map_or(" ", |b| &rest[a + 1..b]);
        // Something else can have such brackets too.
        if !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
            from = a + 1;
            continue;
        }
        parts.push(rest[..a].into());
        names.push(name.into());
        rest = &rest[end.unwrap_or(a) + 1..];
        from = 0;
    }
    parts.push(rest.into());
    (parts, names)
}
fn letters(parts: &[String]) -> usize {
    let all = parts.iter().flat_map(|p| p.chars());
    all.filter(|c| c.is_alphabetic()).count()
}
/// Which value each of these places is for, where `names` are those of the English text.
fn order(names: &[String], places: &[String]) -> Vec<usize> {
    let mut plain = names.iter().enumerate().filter(|n| n.1.is_empty());
    let mut at = |place: &String| match place.parse() {
        Ok(n) => n,
        Err(_) if place.is_empty() => plain.next().map_or(usize::MAX, |n| n.0),
        Err(_) => names.iter().position(|n| n == place).unwrap_or(usize::MAX),
    };
    places.iter().map(&mut at).collect()
}
fn insert(to: &str, names: &[String], values: &[String]) -> String {
    let (parts, places) = split(to);
    let mut out = String::new();
    for (i, part) in parts.iter().enumerate() {
        out += part;
        if let Some(v) = order(names, &places).get(i).and_then(|&n| values.get(n)) {
            out += v
        }
    }
    out
}
impl Form {
    /// What is in the places, if the text has this form.
    fn find<'a>(&self, text: &'a str) -> Option<Vec<&'a str>> {
        let (first, others) = self.parts.split_first()?;
        let (last, middle) = others.split_last()?;
        let mut rest = text
            .strip_prefix(first.as_str())?
            .strip_suffix(last.as_str())?;
        let mut values = vec![];
        for part in middle {
            let (a, b) = rest.split_once(part.as_str())?;
            values.push(a);
            rest = b;
        }
        values.push(rest);
        // "{} files" is for a number, and not for the "3 matches in 2" of "3 matches in 2 files".
        let end = last.strip_prefix(' ').unwrap_or(" ");
        if first.is_empty() && middle.is_empty() && self.names[0].is_empty() && !end.contains(' ') {
            let all = |v: &&str| v.bytes().all(|b| b.is_ascii_digit() || b == b',');
            return values.iter().all(all).then_some(values);
        }
        // With little else to go by, such as "{} in {}", only numbers of things fit.
        let number = |v: &&str| v.starts_with(|c: char| c.is_ascii_digit());
        (self.letters >= 5 || values.iter().all(number)).then_some(values)
    }
}
impl Language {
    pub fn read(text: &str) -> Option<Self> {
        let mut new = Self {
            tag: String::new(),
            name: String::new(),
            texts: HashMap::new(),
            forms: vec![],
        };
        for (from, to) in pairs(text) {
            if from.is_empty() {
                for line in to.lines() {
                    match line.split_once(':') {
                        Some(("Language", v)) => new.tag = v.trim().into(),
                        Some(("X-Name", v)) => new.name = v.trim().into(),
                        _ => {}
                    }
                }
                continue;
            }
            let (parts, names) = split(&from);
            if !names.is_empty() {
                new.forms.push(Form {
                    letters: letters(&parts),
                    parts,
                    names,
                    to: to.clone(),
                })
            }
            new.texts.insert(from, to);
        }
        if new.name.is_empty() {
            new.name.clone_from(&new.tag)
        }
        // The one that says the most comes first.
        new.forms.sort_by_key(|f| std::cmp::Reverse(f.letters));
        (!new.tag.is_empty()).then_some(new)
    }
    fn form(&self, text: &str) -> Option<String> {
        let (form, values) = self
            .forms
            .iter()
            .find_map(|f| f.find(text).map(|v| (f, v)))?;
        let mut all = vec![];
        for (value, before) in values.iter().zip(&form.parts) {
            // What someone typed, and names, stay as they are.
            let quoted = before.ends_with(['\u{201c}', '"', '<', '/', '&', '\\']);
            let more = !quoted && value.contains(' ');
            all.push(if more {
                self.text(value)
            } else {
                (*value).into()
            })
        }
        Some(insert(&form.to, &form.names, &all))
    }
    fn text(&self, text: &str) -> String {
        if let Some(t) = self.texts.get(text) {
            return t.clone();
        }
        // The shortcut of a menu item, and the one in a tip.
        if let Some((a, b)) = text.split_once('\t') {
            return format!("{}\t{b}", self.text(a));
        }
        if let Some((a, b)) = text.split_once("  (").filter(|_| text.ends_with(')')) {
            return format!("{}  ({b}", self.text(a));
        }
        if let Some(t) = self.form(text) {
            return t;
        }
        if text.contains('\n') {
            let lines: Vec<_> = text.split('\n').map(|l| self.text(l)).collect();
            return lines.join("\n");
        }
        text.into()
    }
}
/// This text in the chosen language. It stays the same without a translation.
pub fn text(s: &str) -> String {
    NOW.get().map_or_else(|| s.into(), |l| l.text(s))
}
/// The same for a text that is always the same.
pub fn word(s: &'static str) -> &'static str {
    NOW.get()
        .and_then(|l| l.texts.get(s))
        .map_or(s, String::as_str)
}
/// Fill in a text that says too little to be recognized afterwards.
pub fn fill(s: &'static str, values: &[&str]) -> String {
    let values: Vec<_> = values.iter().map(|v| (*v).to_owned()).collect();
    insert(word(s), &split(s).1, &values)
}
/// Chinese text needs another font.
pub fn chinese() -> bool {
    NOW.get().is_some_and(|l| l.tag.starts_with("zh"))
}
pub fn folder() -> PathBuf {
    prefs::folder().join("languages")
}
/// The built-in languages, and files in the folder, which replace those with the same tag.
/// With only their names, this takes next to no time.
fn all(names: bool) -> Vec<Language> {
    // The name is in the first text, which is an empty one.
    let part = |t: &str| {
        let start = t.find("msgid").map_or(t.len(), |n| n + 5);
        let end = t[start..].find("\nmsgid").map_or(t.len(), |n| start + n);
        Language::read(if names { &t[..end] } else { t })
    };
    let mut all: Vec<_> = BUILT.iter().filter_map(|t| part(t)).collect();
    for e in std::fs::read_dir(folder()).into_iter().flatten().flatten() {
        let path = e.path();
        let small = e.metadata().is_ok_and(|m| m.is_file() && m.len() < 4 << 20);
        if !small
            || path
                .extension()
                .is_none_or(|e| !e.eq_ignore_ascii_case("po"))
        {
            continue;
        }
        let text = std::fs::read(&path).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        if let Some(l) = part(text.trim_start_matches('\u{feff}')) {
            all.retain(|o| o.tag != l.tag);
            all.push(l)
        }
    }
    all.sort_by(|a, b| a.tag.cmp(&b.tag));
    all.truncate(LAST - FIRST - 1);
    all
}
/// The language of Windows itself, such as "en-US".
fn system() -> String {
    let (mut count, mut size) = (0, 0u32);
    unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, null_mut(), &mut size);
        let mut b = vec![0u16; size as usize];
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, b.as_mut_ptr(), &mut size)
            == 0
        {
            return String::new();
        }
        frombuf(&b).to_string_lossy().into_owned()
    }
}
/// The place of the best one for this language of Windows.
fn best(tags: &[&str], system: &str) -> Option<usize> {
    let same = tags.iter().position(|t| t.eq_ignore_ascii_case(system));
    let base = |t: &str| t.split('-').next().unwrap_or("").to_ascii_lowercase();
    // People who read traditional Chinese characters didn't ask for the simplified ones.
    let other = ["zh-TW", "zh-HK", "zh-MO", "zh-Hant"];
    if same.is_some() || other.iter().any(|t| system.starts_with(t)) {
        return same;
    }
    tags.iter().position(|t| base(t) == base(system))
}
/// Use this language: a tag, or nothing to follow Windows.
pub fn choose(tag: &str) {
    let wanted = if tag.is_empty() { system() } else { tag.into() };
    if wanted == "en" || wanted.starts_with("en-") {
        return NOW.set(None);
    }
    let mut all = all(false);
    let tags: Vec<_> = all.iter().map(|l| l.tag.as_str()).collect();
    let at = best(&tags, &wanted);
    NOW.set(at.map(|i| &*Box::leak(Box::new(all.swap_remove(i)))));
}
/// The menu with the languages. Their own names need no translation.
pub unsafe fn menu() -> HMENU {
    let m = CreatePopupMenu();
    let add = |id, name: &str| AppendMenuW(m, MF_STRING, id, w(name).as_ptr());
    add(FIRST, &text("Same as Windows"));
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    add(FIRST + 1, "English");
    for (i, l) in all(true).iter().enumerate() {
        add(FIRST + 2 + i, &l.name);
    }
    m
}
/// The command of the one in use.
pub fn chosen() -> usize {
    match prefs::get().language.as_str() {
        "" => FIRST,
        "en" => FIRST + 1,
        tag => all(true)
            .iter()
            .position(|l| l.tag == tag)
            .map_or(FIRST, |i| FIRST + 2 + i),
    }
}
/// The name of a new tab, and whether a name is such a name in any language.
pub fn numbered(name: &str) -> bool {
    let is = |form: &str| {
        let (a, b) = form.split_once("{i}").unwrap_or((form, ""));
        let n = name.strip_prefix(a).and_then(|n| n.strip_suffix(b));
        n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    ["new {i}", "novo {i}", "新建 {i}", word("new {i}")]
        .into_iter()
        .any(is)
}
impl App {
    /// Show everything in another language.
    pub unsafe fn speak(&mut self, id: usize) {
        let tag = match id - FIRST {
            0 => String::new(),
            1 => "en".into(),
            i => match all(true).into_iter().nth(i - 2) {
                Some(l) => l.tag,
                None => return,
            },
        };
        prefs::change(|p| p.language.clone_from(&tag));
        if plugin::on() {
            // Plugins know the menus that are there now.
            return prefs::note("SwiftPad uses this language from the next start");
        }
        choose(&tag);
        let old = UI.with(|u| {
            let s = &mut u.borrow_mut().skin;
            s.recent = null_mut();
            s.note.clear();
            std::mem::replace(&mut s.menu, null_mut())
        });
        DestroyMenu(old);
        self.rescaled(px(96));
        InvalidateRect(self.h, null(), 0);
        redraw(self.landing.get().copied().unwrap_or(null_mut()));
        redraw(self.symbol_list())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn translates_whole_and_filled_in_texts() {
        let l = Language::read(
            "# A note\nmsgid \"\"\nmsgstr \"\"\n\"Language: xx\\n\"\n\"X-Name: Test\\n\"\n\n\
             msgid \"Save\"\nmsgstr \"SAVE\"\n\nmsgid \"Later\"\nmsgstr \"\"\n\n\
             #, fuzzy\nmsgid \"Old\"\nmsgstr \"OLD\"\n\nmsgid \"{} in {}\"\nmsgstr \"{1}: {0}\"\n\n\
             msgid \"{} file\"\nmsgstr \"{} FILE\"\n\nmsgid \"{} matches\"\nmsgstr \"{} HITS\"\n\n\
             msgid \"No \\\"{name}\\\" here\"\nmsgstr \"NOT \\\"{name}\\\"\"\n\n\
             msgid \"Close\\n\"\n\"it\"\nmsgstr \"SHUT\\n\"\n\"IT\"\n",
        )
        .unwrap();
        assert_eq!((&*l.tag, &*l.name), ("xx", "Test"));
        for (from, to) in [
            ("Save", "SAVE"),
            ("Save\tCtrl+S", "SAVE\tCtrl+S"),
            ("Save  (Ctrl+S)", "SAVE  (Ctrl+S)"),
            ("Later", "Later"),
            ("Old", "Old"),
            ("3 matches in 1 file", "1 FILE: 3 HITS"),
            ("one in two", "one in two"),
            ("No \"3 matches\" here", "NOT \"3 matches\""),
            (
                "C:\\in a\\b in c.txt\n\nSave",
                "C:\\in a\\b in c.txt\n\nSAVE",
            ),
            ("Close\nit", "SHUT\nIT"),
        ] {
            assert_eq!(l.text(from), to);
        }
    }
    #[test]
    fn follows_the_language_of_windows() {
        let tags = ["pt-BR", "zh-CN"];
        for (system, want) in [
            ("pt-BR", Some(0)),
            ("pt-PT", Some(0)),
            ("zh-CN", Some(1)),
            ("zh-Hans-SG", Some(1)),
            ("zh-TW", None),
            ("de-DE", None),
            ("", None),
        ] {
            assert_eq!(best(&tags, system), want, "{system}");
        }
    }
    /// A file with a mistake would show a wrong text, or nothing at all.
    #[test]
    fn built_in_languages_are_complete() {
        let all = BUILT.map(|t| Language::read(t).unwrap());
        let mut bad = vec![];
        for l in &all {
            for (from, to) in &l.texts {
                let names = split(from).1;
                let uses = |places: &[String]| -> std::collections::BTreeSet<_> {
                    order(&names, places).into_iter().collect()
                };
                if uses(&split(to).1) != uses(&names) {
                    bad.push(format!("{}: the places of {from:?}", l.tag))
                }
                if all.iter().any(|o| !o.texts.contains_key(from)) {
                    bad.push(format!("only {} has {from:?}", l.tag))
                }
                if numbered(&from.replace("{i}", "3")) != numbered(&to.replace("{i}", "3")) {
                    bad.push(format!("{}: {from:?} isn't known in numbered()", l.tag))
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
