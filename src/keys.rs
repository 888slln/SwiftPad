//! Keyboard shortcuts that people changed, and the list of everything that can have one.
//! The usual shortcuts come from the labels of the menus.
use super::*;
use std::collections::BTreeMap;

/// Ctrl, Alt and Shift as 0 or 1, and the key.
pub type Keys = [u8; 4];

/// Keys by the name that they have in menus and in the file.
const NAMES: [(u8, &str); 32] = [
    (0x08, "Backspace"),
    (0x09, "Tab"),
    (0x0d, "Enter"),
    (0x13, "Pause"),
    (0x1b, "Esc"),
    (0x20, "Space"),
    (0x21, "PgUp"),
    (0x22, "PgDn"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2d, "Insert"),
    (0x2e, "Del"),
    (0x6a, "*"),
    (0x6e, "Num ."),
    (0x6f, "Num /"),
    (0x91, "Scroll Lock"),
    (0xba, ";"),
    (0xbb, "Plus"),
    (0xbc, ","),
    (0xbd, "Minus"),
    (0xbe, "."),
    (0xbf, "/"),
    (0xc0, "`"),
    (0xdb, "["),
    (0xdc, "\\"),
    (0xdd, "]"),
    (0xde, "'"),
    (0xe2, "<"),
];
const EDIT: &str = "Edit";
const CARET: &str = "Caret";
/// What the editor does by itself, without a menu item.
const MORE: [(usize, &str, &str); 34] = [
    (2308, "Word left", "Ctrl+Left"),
    (2309, "Select word left", "Ctrl+Shift+Left"),
    (2310, "Word right", "Ctrl+Right"),
    (2311, "Select word right", "Ctrl+Shift+Right"),
    (2390, "Part of a word left", "Ctrl+/"),
    (2391, "Select part of a word left", "Ctrl+Shift+/"),
    (2392, "Part of a word right", "Ctrl+\\"),
    (2393, "Select part of a word right", "Ctrl+Shift+\\"),
    (2415, "Paragraph up", "Ctrl+["),
    (2416, "Select paragraph up", "Ctrl+Shift+["),
    (2413, "Paragraph down", "Ctrl+]"),
    (2414, "Select paragraph down", "Ctrl+Shift+]"),
    (2316, "Start of the file", "Ctrl+Home"),
    (2317, "Select to the start of the file", "Ctrl+Shift+Home"),
    (2318, "End of the file", "Ctrl+End"),
    (2319, "Select to the end of the file", "Ctrl+Shift+End"),
    (2343, "Scroll up", "Ctrl+Up"),
    (2342, "Scroll down", "Ctrl+Down"),
    (2619, "Scroll the caret to the middle", ""),
    (2335, "Delete word left", "Ctrl+Backspace"),
    (2336, "Delete word right", "Ctrl+Del"),
    (
        2395,
        "Delete to the start of the line",
        "Ctrl+Shift+Backspace",
    ),
    (2396, "Delete to the end of the line", "Ctrl+Shift+Del"),
    (2337, "Cut line", "Ctrl+L"),
    (2455, "Copy line", ""),
    (2339, "Swap with the line above", "Ctrl+T"),
    (2427, "Select column up", "Alt+Shift+Up"),
    (2426, "Select column down", "Alt+Shift+Down"),
    (2428, "Select column left", "Alt+Shift+Left"),
    (2429, "Select column right", "Alt+Shift+Right"),
    (2331, "Start of the text on the line", "Home"),
    (2332, "Select to the start of the text", "Shift+Home"),
    (2314, "End of the line", "End"),
    (2315, "Select to the end of the line", "Shift+End"),
];

/// Something that can have a shortcut.
#[derive(Clone)]
pub struct Row {
    pub id: usize,
    pub group: String,
    pub name: String,
    /// What it is called in the file: the number of a command, or a plugin and its label.
    pub mark: String,
    pub usual: Option<Keys>,
    pub keys: Option<Keys>,
}
thread_local! {
    /// The changes, by `Row::mark`. None takes the shortcut away.
    static CHANGED: RefCell<BTreeMap<String, Option<Keys>>> = const { RefCell::new(BTreeMap::new()) };
    /// Everything in the menus, once they are there.
    static ROWS: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
}

/// Both Plus keys are the same one here, and both Minus keys.
pub fn plain(keys: Keys) -> Keys {
    let k = match keys[3] {
        0x6b => 0xbb,
        0x6d => 0xbd,
        k => k,
    };
    [keys[0], keys[1], keys[2], k]
}
fn named(keys: Keys, key: String) -> String {
    if key.is_empty() {
        return key;
    }
    let mut s = String::new();
    for (on, name) in keys.iter().zip(["Ctrl+", "Alt+", "Shift+"]) {
        if *on != 0 {
            s += name
        }
    }
    s + &key
}
/// The name of a shortcut in the file. Empty for keys without a name.
pub fn text(keys: Keys) -> String {
    let keys = plain(keys);
    let key = match keys[3] {
        k @ (b'0'..=b'9' | b'A'..=b'Z') => (k as char).to_string(),
        k @ 0x60..=0x69 => format!("Num {}", k - 0x60),
        k @ 0x70..=0x87 => format!("F{}", k - 0x6f),
        k => {
            let found = NAMES.iter().find(|n| n.0 == k);
            found.map_or("", |n| n.1).into()
        }
    };
    named(keys, key)
}
/// The name of a shortcut on this keyboard, where `;` can be another character.
pub fn shown(keys: Keys) -> String {
    let k = keys[3];
    if k >= 0xba && !matches!(k, 0xbb | 0xbd) {
        let c = unsafe { MapVirtualKeyW(k as _, 2) } & 0x7fff_ffff;
        if let Some(c) = char::from_u32(c).filter(|c| !c.is_control()) {
            return named(keys, c.to_uppercase().collect());
        }
    }
    text(keys)
}
pub fn parse(s: &str) -> Option<Keys> {
    let mut keys = [0; 4];
    let mut rest = s.trim();
    for (i, name) in ["Ctrl+", "Alt+", "Shift+"].into_iter().enumerate() {
        if let Some(r) = rest.strip_prefix(name) {
            keys[i] = 1;
            rest = r
        }
    }
    let number = |s: &str, max: u8| s.parse::<u8>().ok().filter(|n| *n <= max);
    keys[3] = match rest.as_bytes() {
        [k @ (b'0'..=b'9' | b'A'..=b'Z')] => *k,
        _ => {
            if let Some(n) = NAMES.iter().find(|n| n.1 == rest) {
                n.0
            } else if let Some(n) = rest.strip_prefix("Num ") {
                0x60 + number(n, 9)?
            } else {
                0x6f + number(rest.strip_prefix('F')?, 24).filter(|n| *n > 0)?
            }
        }
    };
    Some(keys)
}
/// Why these keys can't be a shortcut. Empty if they can.
pub fn refuse(keys: Keys) -> &'static str {
    let alone = matches!(keys[3], 0x13 | 0x1b | 0x2d | 0x70..=0x87 | 0x91);
    if text(keys).is_empty() {
        "This key can't be used"
    } else if keys[0] == 0 && keys[1] == 0 && !alone {
        "You need this key for typing. Add Ctrl or Alt."
    } else {
        ""
    }
}

const FILE: &str = "shortcuts.txt";
pub fn load() {
    let text = std::fs::read_to_string(prefs::folder().join(FILE)).unwrap_or_default();
    CHANGED.set(read(&text));
}
fn read(text: &str) -> BTreeMap<String, Option<Keys>> {
    let lines = text.lines().filter_map(|l| l.rsplit_once('='));
    lines
        .filter_map(|(mark, keys)| {
            let now = parse(keys).filter(|k| refuse(*k).is_empty());
            // Nothing takes the shortcut away, but a mistake leaves the usual one.
            (now.is_some() || keys.trim().is_empty()).then(|| (mark.trim().into(), now))
        })
        .collect()
}
fn write(all: &BTreeMap<String, Option<Keys>>) -> String {
    let line = |(mark, keys): (&String, &Option<Keys>)| {
        format!("{mark}={}\n", keys.map(text).unwrap_or_default())
    };
    all.iter().map(line).collect()
}
/// The change for a command, if there is one.
pub fn changed(mark: &str) -> Option<Option<Keys>> {
    CHANGED.with(|c| c.borrow().get(mark).copied())
}
/// Whether someone chose these keys for anything.
pub fn chosen(keys: Keys) -> bool {
    CHANGED.with(|c| c.borrow().values().any(|k| *k == Some(keys)))
}
/// The keys of a command as text, where `usual` is what they are without changes.
pub fn now(id: usize, usual: &str) -> String {
    match changed(&id.to_string()) {
        None => usual.into(),
        Some(keys) => keys.map(shown).unwrap_or_default(),
    }
}
/// Put the keys into a tip such as "Save  (Ctrl+S)".
pub fn tip(id: usize, s: &str) -> String {
    let Some((name, keys)) = s.strip_suffix(')').and_then(|s| s.split_once("  (")) else {
        return locale::text(s);
    };
    let name = locale::text(name);
    match now(id, keys) {
        keys if keys.is_empty() => name,
        keys => format!("{name}  ({keys})"),
    }
}

/// Note what is in the menus. They were just made.
pub unsafe fn collect(bar: HMENU) {
    unsafe fn walk(m: HMENU, group: &str, above: &str, rows: &mut Vec<Row>) {
        for i in 0..GetMenuItemCount(m).max(0) {
            let label = label(m, i as _, MF_BYPOSITION);
            let (name, keys) = label.split_once('\t').unwrap_or((&label, ""));
            let name = name.replace("&&", "&");
            let sub = GetSubMenu(m, i);
            if !sub.is_null() {
                walk(sub, group, &format!("{above}{name} > "), rows);
                continue;
            }
            let id = GetMenuItemID(m, i) as usize;
            // Recent files, languages and themes aren't always the same.
            if name.is_empty()
                || matches!(id, 0 | 350..=360 | 400..=499 | locale::FIRST..=locale::LAST)
                || themes::sample(id).is_some()
            {
                continue;
            }
            rows.push(Row {
                id,
                group: group.into(),
                name: format!("{above}{}", name.trim_end_matches('…')),
                mark: id.to_string(),
                usual: parse(keys),
                keys: None,
            });
        }
    }
    let mut rows = vec![];
    for (i, name) in chrome::MENUS.iter().enumerate() {
        walk(GetSubMenu(bar, i as _), name, "", &mut rows);
    }
    let mut add = |id: usize, group: &str, name: &str, keys| {
        rows.push(Row {
            id,
            group: group.into(),
            name: locale::text(name),
            mark: id.to_string(),
            usual: parse(keys),
            keys: None,
        })
    };
    add(396, EDIT, "Bold in formatted Markdown", "Ctrl+B");
    add(397, EDIT, "Italic in formatted Markdown", "Ctrl+I");
    for (id, name, keys) in MORE {
        add(id, CARET, name, keys)
    }
    ROWS.set(rows);
    if CHANGED.with(|c| !c.borrow().is_empty()) {
        relabel(bar)
    }
}
unsafe fn label(m: HMENU, item: u32, how: u32) -> String {
    let mut b = [0u16; 512];
    let n = GetMenuStringW(m, item, b.as_mut_ptr(), b.len() as _, how);
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
/// Write the shortcuts behind the menu items.
unsafe fn relabel(bar: HMENU) {
    for r in list(false) {
        let old = label(bar, r.id as _, MF_BYCOMMAND);
        let name = old.split('\t').next().unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let new = match r.keys {
            Some(k) => format!("{name}\t{}", shown(k)),
            None => name.into(),
        };
        if new != old {
            let text = w(&new);
            let mut d: MENUITEMINFOW = zeroed();
            d.cbSize = size_of::<MENUITEMINFOW>() as _;
            d.fMask = MIIM_STRING;
            d.dwTypeData = text.as_ptr() as _;
            SetMenuItemInfoW(bar, r.id as _, 0, &d);
        }
    }
}
/// Everything that can have a shortcut, with the one it has now.
pub unsafe fn all() -> Vec<Row> {
    chrome::menu_handle();
    list(true)
}
fn list(more: bool) -> Vec<Row> {
    let mut rows = ROWS.with(|r| r.borrow().clone());
    for r in &mut rows {
        r.keys = changed(&r.mark).unwrap_or(r.usual)
    }
    rows.extend(plugin::rows());
    rows.retain(|r| more || r.group != CARET);
    rows
}
/// Whether both can have these keys, because only one of them works at a time.
fn share(a: &Row, b: &Row, keys: Keys) -> bool {
    a.usual == Some(keys) && b.usual == Some(keys)
}
/// What has these keys already.
pub unsafe fn others(row: &Row, keys: Keys) -> Vec<Row> {
    let mut rows = all();
    rows.retain(|r| r.mark != row.mark && r.keys == Some(keys) && !share(r, row, keys));
    rows
}
/// What else these keys do, which isn't in the list.
pub fn menu_of(keys: Keys) -> bool {
    matches!(keys, [0, 0, 0, 0x79]) || keys[..3] == [0, 1, 0] && MENU_KEYS.contains(&keys[3])
}
/// File, Edit, Search, View, eNcoding, Language, seTtings, tOols, Macro, Plugins, Themes
/// (A for appearance), Help.
pub const MENU_KEYS: [u8; chrome::MENUS.len()] = *b"FESVNLTOMPAH";

/// Give a command these keys, or none. Anything else that had them loses them.
pub unsafe fn assign(row: &Row, keys: Option<Keys>) {
    let keys = keys.map(plain);
    let losers = keys.map_or(vec![], |k| others(row, k));
    CHANGED.with(|c| {
        let mut c = c.borrow_mut();
        for r in losers {
            plugin::set_keys(r.id, None);
            c.insert(r.mark, None);
        }
        if keys == row.usual {
            c.remove(&row.mark);
        } else {
            c.insert(row.mark.clone(), keys);
        }
    });
    plugin::set_keys(row.id, keys);
    save()
}
pub unsafe fn reset() {
    for r in plugin::rows() {
        plugin::set_keys(r.id, r.usual)
    }
    CHANGED.with(|c| c.borrow_mut().clear());
    save()
}
unsafe fn save() {
    prefs::write(FILE, &CHANGED.with(|c| write(&c.borrow())));
    relabel(chrome::menu_handle());
}

/// What to do for a key.
#[derive(PartialEq, Debug)]
pub enum Act {
    Run(usize),
    /// It had a usual shortcut that was changed.
    Nothing,
    Usual,
}
/// Look a key up. `usual` is the command that it has without changes, or 0. Commands for
/// the text only work while `editing`.
pub unsafe fn find(keys: Keys, usual: usize, editing: bool) -> Act {
    if CHANGED.with(|c| c.borrow().is_empty()) {
        return Act::Usual;
    }
    chrome::menu_handle();
    let keys = plain(keys);
    ROWS.with(|rows| {
        let rows = rows.borrow();
        let works = |r: &&Row| editing || r.group != EDIT && r.group != CARET;
        let mut moved = rows
            .iter()
            .filter(works)
            .filter_map(|r| changed(&r.mark).map(|now| (r, now)));
        let mut act = Act::Usual;
        for (r, now) in &mut moved {
            if now == Some(keys) {
                return Act::Run(r.id);
            }
            if r.id == usual || usual == 0 && r.usual == Some(keys) {
                act = Act::Nothing
            }
        }
        act
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_round_trip() {
        for k in 0..=255u8 {
            let keys = plain([1, 0, 1, k]);
            let name = text(keys);
            if !name.is_empty() {
                assert_eq!(parse(&name), Some(keys), "{name}");
            }
        }
        assert_eq!(parse("Ctrl+Alt+Shift+F12"), Some([1, 1, 1, 0x7b]));
        for bad in ["", "Ctrl+", "F0", "F25", "Num 10", "Hyper+A", "a"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        for (_, name, keys) in MORE {
            assert!(keys.is_empty() || parse(keys).is_some(), "{name}");
        }
    }
    #[test]
    fn keys_for_typing_are_refused() {
        for s in [
            "Esc",
            "F5",
            "Shift+F5",
            "Ctrl+A",
            "Alt+1",
            "Ctrl+Alt+K",
            "Insert",
        ] {
            assert_eq!(refuse(parse(s).unwrap()), "", "{s}");
        }
        for s in [
            "A",
            "Shift+A",
            "Enter",
            "Tab",
            "Shift+Tab",
            "Left",
            "Del",
            "Space",
        ] {
            assert_ne!(refuse(parse(s).unwrap()), "", "{s}");
        }
        assert_ne!(refuse([1, 0, 0, 0xff]), "");
    }
    #[test]
    fn the_file() {
        let all = read("7=Esc\n1=\n2=nonsense\n4=A\na.dll|x = y=Ctrl+Alt+K\njunk");
        let has = |s: &str| all.get(s).copied();
        assert_eq!(has("7"), Some(Some([0, 0, 0, 27])));
        assert_eq!(has("1"), Some(None));
        assert_eq!((has("2"), has("4"), all.len()), (None, None, 3));
        assert_eq!(has("a.dll|x = y"), Some(Some([1, 1, 0, b'K'])));
        assert_eq!(read(&write(&all)), all);
    }
    #[test]
    fn tips() {
        CHANGED.set(read("4=Ctrl+Alt+S\n7="));
        assert_eq!(tip(4, "Save  (Ctrl+S)"), "Save  (Ctrl+Alt+S)");
        assert_eq!(tip(7, "Close  (Ctrl+W)"), "Close");
        assert_eq!(tip(2, "Open  (Ctrl+O)"), "Open  (Ctrl+O)");
        assert_eq!(tip(4, "Save"), "Save");
    }
}
