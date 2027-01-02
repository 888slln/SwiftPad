//! Reads which files Notepad++ had open, so the first start of SwiftPad can
//! continue there. Nothing in the folder of Notepad++ is changed.
use super::*;
use std::fs;

#[derive(Debug, Default, PartialEq)]
pub struct Open {
    pub active: bool,
    /// Just a name, such as "new 1", for a tab that was never saved.
    pub path: String,
    /// The copy Notepad++ keeps of unsaved text.
    pub backup: Option<PathBuf>,
    /// The date of the file when Notepad++ loaded it, in 100 ns since 1601.
    pub date: u64,
    pub lang: String,
    pub caret: usize,
    pub anchor: usize,
    pub top: usize,
    pub marks: Vec<usize>,
}
/// The open files and the folder in the side panel, unless Notepad++ is set to
/// start without them.
pub fn read() -> Option<(Vec<Open>, Option<PathBuf>)> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("Notepad++");
    let text = |name| fs::read(dir.join(name)).map(|b| String::from_utf8_lossy(&b).into_owned());
    let (on, root) = config(&text("config.xml").unwrap_or_default());
    if !on {
        return None;
    }
    let files = session(&text("session.xml").unwrap_or_default());
    (!files.is_empty() || root.is_some()).then_some((files, root))
}

/// The name of each tag, what follows the name, and the text up to the next tag.
fn tags(xml: &str) -> impl Iterator<Item = (&str, &str, &str)> {
    let mut rest = xml;
    std::iter::from_fn(move || {
        rest = &rest[rest.find('<')? + 1..];
        let mut quote = None;
        let end = rest.find(|c| {
            match quote {
                Some(q) if q == c => quote = None,
                None if c == '"' || c == '\'' => quote = Some(c),
                None => return c == '>',
                _ => {}
            }
            false
        })?;
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        let (name, more) = tag.split_at(tag.find([' ', '\t', '\r', '\n']).unwrap_or(tag.len()));
        Some((name, more, &rest[..rest.find('<').unwrap_or(rest.len())]))
    })
}
fn value(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    loop {
        let (key, more) = rest.split_once('=')?;
        let more = more.trim_start();
        let quote = more.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (text, after) = more[1..].split_once(quote)?;
        if key.trim() == name {
            return Some(plain(text));
        }
        rest = after;
    }
}
/// Replace codes such as `&amp;` with their characters.
fn plain(mut s: &str) -> String {
    let mut out = String::new();
    while let Some(at) = s.find('&') {
        out += &s[..at];
        s = &s[at..];
        let found = s.find(';').and_then(|end| {
            let c = match &s[1..end] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                code => {
                    let n = code.strip_prefix('#')?;
                    let n = match n.strip_prefix('x') {
                        Some(hex) => u32::from_str_radix(hex, 16),
                        None => n.parse(),
                    };
                    char::from_u32(n.ok()?)?
                }
            };
            Some((c, end + 1))
        });
        let (c, n) = found.unwrap_or(('&', 1));
        out.push(c);
        s = &s[n..];
    }
    out + s
}
/// Whether Notepad++ brings its files back, and the folder it shows.
fn config(xml: &str) -> (bool, Option<PathBuf>) {
    let (mut on, mut shown, mut root) = (true, false, None);
    for (name, tag, text) in tags(xml) {
        let is = |key, v: &str| value(tag, key).is_some_and(|x| x == v);
        match name {
            "GUIConfig" if is("name", "RememberLastSession") => on = text.trim() != "no",
            // The number of its command for Folder as Workspace.
            "PluginDlg" if is("id", "44085") => shown = is("isVisible", "yes"),
            // It can show several folders, and SwiftPad shows one.
            "root" if root.is_none() => root = value(tag, "foldername").map(PathBuf::from),
            _ => {}
        }
    }
    (on, root.filter(|p| shown && p.is_absolute()))
}
fn session(xml: &str) -> Vec<Open> {
    let mut all: Vec<Open> = vec![];
    let (mut view, mut front, mut index, mut active) = (0, 0, 0, 0);
    // A file shown in both views is listed twice. Its marks belong to either.
    let mut last = None;
    for (name, tag, _) in tags(xml) {
        let number = |key| value(tag, key).and_then(|v| v.parse::<i64>().ok());
        let size = |key| number(key).unwrap_or(0).max(0) as usize;
        match name {
            "Session" => front = size("activeView"),
            "mainView" | "subView" => {
                view = (name == "subView") as usize;
                active = size("activeIndex");
                index = 0;
            }
            "File" => {
                let now = view == front && index == active;
                index += 1;
                last = None;
                let Some(path) = value(tag, "filename").filter(|p| !p.is_empty()) else {
                    continue;
                };
                if let Some(i) = all.iter().position(|f| f.path == path) {
                    all[i].active |= now;
                    continue;
                }
                // Older versions write these two halves as negative numbers.
                let half = |key| number(key).unwrap_or(0) as u32 as u64;
                let date = half("originalFileLastModifTimestampHigh") << 32
                    | half("originalFileLastModifTimestamp");
                let backup = value(tag, "backupFilePath").filter(|p| !p.is_empty());
                last = Some(all.len());
                all.push(Open {
                    active: now,
                    path,
                    backup: backup.map(PathBuf::from),
                    date,
                    lang: value(tag, "lang").unwrap_or_default(),
                    caret: size("endPos"),
                    anchor: size("startPos"),
                    top: size("firstVisibleLine"),
                    marks: vec![],
                });
            }
            "Mark" => {
                if let (Some(i), Some(line)) = (last, number("line")) {
                    all[i].marks.push(line.max(0) as usize)
                }
            }
            _ => {}
        }
    }
    all
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_both_views() {
        let v = session(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<NotepadPlus><Session activeView="1">
<mainView activeIndex="0">
<File firstVisibleLine="3" startPos="9" endPos="4" lang="C++" filename="C:\a &amp; b\&#x6587;&gt;.cpp" backupFilePath="" originalFileLastModifTimestamp="-1" originalFileLastModifTimestampHigh="2"><Mark line="5" /><Mark line="8" /></File>
<File filename="new 1" backupFilePath="C:\backup\new 1@2026" lang="None (Normal Text)" />
</mainView>
<subView activeIndex="1"><File filename="" /><File filename="new 1" /><File filename='C:\"x">.txt' /></subView>
</Session></NotepadPlus>"#,
        );
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].path, "C:\\a & b\\文>.cpp");
        assert_eq!((v[0].anchor, v[0].caret, v[0].top), (9, 4, 3));
        assert_eq!((v[0].date, &v[0].marks[..]), (0x2_ffff_ffff, &[5, 8][..]));
        assert_eq!(
            (v[0].active, v[1].active, v[2].active),
            (false, true, false)
        );
        assert_eq!(v[1].backup, Some("C:\\backup\\new 1@2026".into()));
        assert_eq!(v[2].path, "C:\\\"x\">.txt");
    }
    #[test]
    fn respects_the_settings() {
        let panel = |on| {
            format!(
                r#"<FileBrowser latestSelectedItem=""><root foldername="C:\one" /><root foldername="C:\two" /></FileBrowser><PluginDlg pluginName="x" id="44085" isVisible="{on}" />"#
            )
        };
        assert_eq!(config(&panel("yes")), (true, Some("C:\\one".into())));
        assert_eq!(config(&panel("no")), (true, None));
        let off = r#"<GUIConfig name="RememberLastSession">no</GUIConfig>"#;
        assert_eq!(config(off), (false, None));
        assert_eq!(config(""), (true, None));
    }
    #[test]
    fn damaged_lists_are_harmless() {
        for bad in [
            "",
            "<",
            "<File",
            "<File filename=\"a",
            "<File filename=>",
            "&#x;",
        ] {
            assert!(session(bad).is_empty());
        }
        assert_eq!(plain("a&b;&#xD800;&amp;&"), "a&b;&#xD800;&&");
    }
}
