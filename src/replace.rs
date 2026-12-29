//! Replace in files. Nothing is written until the user has seen the matches and
//! agreed, every original is copied first, and the last run can be undone.
use super::*;
use find::Stop;
use prefs::note;
use std::{
    fs, io as stdio,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
};

#[derive(Clone)]
pub struct Query {
    pub find: String,
    pub case: bool,
    pub word: bool,
}
/// A replacement waiting for the search to finish and the user to agree.
pub struct Plan {
    query: Query,
    with: String,
    missed: Arc<AtomicUsize>,
}
pub struct Change {
    path: PathBuf,
    copy: PathBuf,
    stamp: SystemTime,
}
#[derive(Default)]
pub struct Report {
    changes: Vec<Change>,
    matches: usize,
    failed: Vec<String>,
}

/// Byte ranges of every match, from left to right without overlap.
pub fn matches(text: &str, q: &Query) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let Some(first) = q.find.chars().next() else {
        return out;
    };
    let same = |a: char, b: char| a == b || !q.case && a.to_lowercase().eq(b.to_lowercase());
    let length = |at: usize| -> Option<usize> {
        let mut rest = text[at..].chars();
        let mut n = 0;
        for want in q.find.chars() {
            let c = rest.next().filter(|&c| same(c, want))?;
            n += c.len_utf8()
        }
        Some(n)
    };
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let whole = |a: usize, b: usize| {
        !q.word
            || !text[..a].chars().next_back().is_some_and(part)
                && !text[b..].chars().next().is_some_and(part)
    };
    if q.case {
        let mut at = 0;
        while let Some(i) = text[at..].find(&q.find) {
            let (a, b) = (at + i, at + i + q.find.len());
            if whole(a, b) {
                out.push((a, b));
                at = b;
            } else {
                at = a + first.len_utf8()
            }
        }
        return out;
    }
    let mut next = 0;
    for (i, c) in text.char_indices() {
        if i < next || !same(c, first) {
            continue;
        }
        if let Some(n) = length(i).filter(|&n| whole(i, i + n)) {
            out.push((i, i + n));
            next = i + n
        }
    }
    out
}
fn replaced(text: &str, found: &[(usize, usize)], with: &str) -> String {
    let mut out = String::with_capacity(text.len() + found.len() * with.len());
    let mut at = 0;
    for &(a, b) in found {
        out += &text[at..a];
        out += with;
        at = b
    }
    out + &text[at..]
}
/// Text files only. `Ok(None)` means binary, which is left alone.
fn read(path: &Path) -> stdio::Result<Option<Data>> {
    if fs::metadata(path)?.len() > LIMIT {
        return Err(stdio::Error::other("Too large"));
    }
    let data = load(path, 0, true)?;
    let wide = matches!(data.enc, Encoding::Le | Encoding::Be);
    Ok((data.enc != Encoding::Raw && (wide || !data.bytes.contains(&0))).then_some(data))
}
/// Version control data must never be edited by a text replacement.
fn private(name: &std::ffi::OsStr) -> bool {
    [".git", ".hg", ".svn", ".jj"].iter().any(|v| name == *v)
}
pub fn survey(
    root: &Path,
    q: &Query,
    stop: &AtomicBool,
    missed: &AtomicUsize,
) -> stdio::Result<Vec<Entry>> {
    let mut dirs = vec![root.to_owned()];
    let mut out = vec![];
    while let Some(dir) = dirs.pop() {
        let items = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(e) if dir == root => return Err(e),
            Err(_) => {
                missed.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };
        for e in items.flatten() {
            if stop.load(Ordering::Relaxed) {
                return Ok(vec![]);
            }
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_symlink() {
                continue;
            }
            let path = e.path();
            if kind.is_dir() {
                if !private(&e.file_name()) {
                    dirs.push(path)
                }
                continue;
            }
            let data = match read(&path) {
                Ok(Some(d)) => d,
                Ok(None) => continue,
                Err(_) => {
                    missed.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
            };
            let Ok(text) = std::str::from_utf8(&data.bytes) else {
                continue;
            };
            let found = matches(text, q);
            let Some(&(a, b)) = found.first() else {
                continue;
            };
            out.push(Entry {
                name: path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .display()
                    .to_string(),
                hit: Some((disk_offset(data.enc, text, a), b - a)),
                count: found.len(),
                path,
                dir: false,
            });
        }
    }
    out.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}
/// `reveal` expects positions as they are on disk.
fn disk_offset(enc: Encoding, text: &str, at: usize) -> u64 {
    (match enc {
        Encoding::Bom => at + 3,
        Encoding::Ansi => to_ansi(&text[..at]).map_or(at, |v| v.len()),
        _ => at,
    }) as u64
}
fn change(
    path: &Path,
    q: &Query,
    with: &str,
    spare: &Path,
) -> stdio::Result<Option<(usize, SystemTime)>> {
    let Some(data) = read(path)? else {
        return Ok(None);
    };
    let text = std::str::from_utf8(&data.bytes).map_err(stdio::Error::other)?;
    let found = matches(text, q);
    if found.is_empty() {
        return Ok(None);
    }
    let out = replaced(text, &found, with);
    fs::copy(path, spare)?;
    let meta = fs::metadata(path)?;
    if meta.modified()? != data.stamp || meta.len() != data.len {
        return Err(stdio::Error::other("Another program is changing this file"));
    }
    save(path, out.as_bytes(), data.enc)?;
    Ok(Some((found.len(), fs::metadata(path)?.modified()?)))
}
fn apply(files: &[PathBuf], q: &Query, with: &str, store: &Path) -> Report {
    let mut r = Report::default();
    if let Err(e) = fs::create_dir_all(store) {
        r.failed
            .push(format!("No safety copies could be made: {e}"));
        return r;
    }
    for (i, path) in files.iter().enumerate() {
        let spare = store.join(format!("{i}.bak"));
        match change(path, q, with, &spare) {
            Ok(Some((n, stamp))) => {
                r.matches += n;
                r.changes.push(Change {
                    path: path.clone(),
                    copy: spare,
                    stamp,
                })
            }
            Ok(None) => {}
            Err(e) => r.failed.push(format!("{}: {e}", path.display())),
        }
    }
    r
}
/// Put originals back, unless the file was changed again since.
fn restore(changes: Vec<Change>) -> (Vec<PathBuf>, Vec<Change>) {
    let (mut done, mut kept) = (vec![], vec![]);
    for c in changes {
        let same = fs::metadata(&c.path).and_then(|m| m.modified()).ok() == Some(c.stamp);
        let ok = same && fs::read(&c.copy).is_ok_and(|b| save(&c.path, &b, Encoding::Raw).is_ok());
        if ok {
            done.push(c.path)
        } else {
            kept.push(c)
        }
    }
    (done, kept)
}
fn store_root() -> PathBuf {
    prefs::folder().join("replaced")
}
/// Safety copies from earlier sessions are kept for a week.
pub fn tidy() {
    for e in fs::read_dir(store_root()).into_iter().flatten().flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|t| t.as_secs() > 7 * 24 * 3600);
        if old {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}
fn plural(n: usize, one: &str) -> String {
    format!("{} {one}{}", group(n), if n == 1 { "" } else { "s" })
}
fn sample(items: &[String]) -> String {
    let mut s = items.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
    if items.len() > 8 {
        s += &format!("\n…and {} more", items.len() - 8)
    }
    s
}
impl App {
    /// List every file with a match. With `write`, ask to replace them after.
    pub unsafe fn survey(&mut self, write: bool) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let query = Query {
            find: value(self.bar[0]),
            case: chrome::checked(self.bar[5]),
            word: chrome::checked(self.bar[8]),
        };
        if query.find.is_empty() {
            note("Type the text to find first");
            return;
        }
        let with = value(self.bar[1]);
        if write && with == query.find {
            note("Both texts are the same");
            return;
        }
        self.cancel_scan();
        let stop = Stop::default();
        self.scanning = Some(stop.clone());
        let missed = Arc::new(AtomicUsize::new(0));
        if write {
            self.plan = Some(Plan {
                query: query.clone(),
                with,
                missed: missed.clone(),
            });
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let hwnd = self.h as usize;
        std::thread::spawn(move || {
            if tx.send(survey(&root, &query, &stop, &missed)).is_ok() {
                PostMessageW(hwnd as HWND, WM_APP + 2, 0, 0);
            }
        });
        self.searching();
    }
    /// The search finished. Show what would change and ask.
    pub unsafe fn confirm_replace(&mut self) {
        let Some(plan) = self.plan.take() else { return };
        let (mut files, mut total) = (vec![], 0);
        let mut skipped = vec![];
        UI.with(|u| {
            for e in &u.borrow().entries {
                let unsaved = self
                    .docs
                    .iter()
                    .any(|d| d.path.as_ref() == Some(&e.path) && d.dirty());
                if unsaved {
                    skipped.push(e.name.clone())
                } else {
                    files.push(e.path.clone());
                    total += e.count
                }
            }
        });
        if files.is_empty() {
            note(if skipped.is_empty() {
                "No matches found"
            } else {
                "Save the open files first"
            });
            return;
        }
        let root = self.root.clone().unwrap_or_default();
        let head = format!(
            "Replace {} in {}?",
            plural(total, "match").replace("matchs", "matches"),
            plural(files.len(), "file")
        );
        let change = if plan.with.is_empty() {
            format!("\u{201c}{}\u{201d} will be deleted.", plan.query.find)
        } else {
            format!(
                "\u{201c}{}\u{201d} becomes \u{201c}{}\u{201d}.",
                plan.query.find, plan.with
            )
        };
        let mut text = format!(
            "{change}{}\n\n{}\nSubfolders are included. You can undo this from the Search menu until you close SwiftPad.",
            if plan.query.case {
                " Capital letters must match."
            } else {
                ""
            },
            root.display(),
        );
        if !skipped.is_empty() {
            text += &format!(
                "\n\nSkipped because of unsaved changes:\n{}",
                sample(&skipped)
            );
        }
        let missed = plan.missed.load(Ordering::Relaxed);
        if missed > 0 {
            text += &format!(
                "\n\n{} could not be read or is over 128 MB, and will be skipped.",
                plural(missed, "item")
            );
        }
        if !sheet::confirm(self.h, Tone::Warn, &head, &text, "Replace all", "Cancel") {
            note("Nothing was changed");
            return;
        }
        let store = store_root().join(format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let (tx, rx) = mpsc::channel();
        self.work = Some(rx);
        note("Replacing…");
        let hwnd = self.h as usize;
        std::thread::spawn(move || {
            let report = apply(&files, &plan.query, &plan.with, &store);
            if tx.send(report).is_ok() {
                PostMessageW(hwnd as HWND, WM_APP + 2, 0, 0);
            }
        });
    }
    pub unsafe fn finish_replace(&mut self) {
        let Some(Ok(r)) = self.work.as_ref().map(|w| w.try_recv()) else {
            return;
        };
        self.work = None;
        let paths: Vec<_> = r.changes.iter().map(|c| c.path.clone()).collect();
        self.reload_changed(&paths);
        note(format!(
            "Replaced {} in {}",
            plural(r.matches, "match").replace("matchs", "matches"),
            plural(r.changes.len(), "file")
        ));
        if !r.changes.is_empty() {
            // Only the latest run can be undone, so its copies replace the older ones.
            if let Some(dir) = self.undo.first().and_then(|c| c.copy.parent()) {
                let _ = fs::remove_dir_all(dir);
            }
            self.undo = r.changes;
        }
        if !r.failed.is_empty() {
            sheet::tell(
                self.h,
                Tone::Warn,
                &format!("{} couldn't be changed", plural(r.failed.len(), "file")),
                &format!("The original text is still there.\n\n{}", sample(&r.failed)),
            );
        }
    }
    pub unsafe fn undo_replace(&mut self) {
        if self.undo.is_empty() || self.work.is_some() {
            return;
        }
        let head = format!(
            "Put back the original text of {}?",
            plural(self.undo.len(), "file")
        );
        let text = "Files that changed again since the replacement are left alone.";
        if !sheet::confirm(self.h, Tone::Ask, &head, text, "Put back", "Cancel") {
            return;
        }
        let dir = self
            .undo
            .first()
            .and_then(|c| c.copy.parent().map(Path::to_owned));
        let (done, kept) = restore(std::mem::take(&mut self.undo));
        self.reload_changed(&done);
        note(format!("Restored {}", plural(done.len(), "file")));
        if kept.is_empty() {
            if let Some(dir) = dir {
                let _ = fs::remove_dir_all(dir);
            }
            return;
        }
        let names: Vec<_> = kept.iter().map(|c| c.path.display().to_string()).collect();
        self.undo = kept;
        sheet::tell(
            self.h,
            Tone::Warn,
            &format!("{} couldn't be put back", plural(names.len(), "file")),
            &format!(
                "They changed again or couldn't be written.\n\n{}",
                sample(&names)
            ),
        );
    }
    /// Show the new text in open tabs that have no unsaved changes.
    unsafe fn reload_changed(&mut self, paths: &[PathBuf]) {
        for i in 0..self.docs.len() {
            let d = &self.docs[i];
            if d.path.as_ref().is_some_and(|p| paths.contains(p)) && !d.dirty() {
                self.reload(i)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn query(find: &str, case: bool, word: bool) -> Query {
        Query {
            find: find.into(),
            case,
            word,
        }
    }
    #[test]
    fn matching() {
        let t = "Cat cat concat CAT_1 cat";
        assert_eq!(matches(t, &query("cat", true, false)).len(), 3);
        assert_eq!(matches(t, &query("cat", true, true)).len(), 2);
        assert_eq!(matches(t, &query("cat", false, true)).len(), 3);
        assert_eq!(matches("aaaa", &query("aa", true, false)), [(0, 2), (2, 4)]);
        assert_eq!(matches("ÉTÉ été", &query("été", false, false)).len(), 2);
        assert_eq!(matches("x", &query("", true, false)), []);
        let f = matches("a-b-a", &query("a", true, false));
        assert_eq!(replaced("a-b-a", &f, "xyz"), "xyz-b-xyz");
    }
    #[test]
    fn folder_replace_and_undo() {
        let root = std::env::temp_dir().join(format!("replace-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        let wide: Vec<u8> = [0xfeffu16]
            .into_iter()
            .chain("old\r\n".encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        let files: [(&str, &[u8]); 7] = [
            ("a.txt", b"old one\r\nold two\n"),
            ("sub/bom.txt", b"\xef\xbb\xbfan old one"),
            ("sub/ansi.txt", b"caf\xe9 old"),
            ("sub/wide.txt", &wide),
            ("none.txt", b"nothing here"),
            ("data.bin", b"old\0old"),
            (".git/config", b"old"),
        ];
        for (n, b) in &files {
            fs::write(root.join(n), b).unwrap();
        }
        let q = query("old", true, false);
        let missed = AtomicUsize::new(0);
        let hits = survey(&root, &q, &AtomicBool::new(false), &missed).unwrap();
        assert_eq!(hits.len(), 4);
        assert_eq!(hits.iter().map(|e| e.count).sum::<usize>(), 5);
        assert_eq!(missed.load(Ordering::Relaxed), 0);
        let ansi = hits.iter().find(|e| e.name.ends_with("ansi.txt")).unwrap();
        assert_eq!(ansi.hit, Some((5, 3)));
        let mut paths: Vec<_> = hits.into_iter().map(|e| e.path).collect();
        paths.push(root.join("missing.txt"));
        let r = apply(&paths, &q, "new", &root.join("copies"));
        assert_eq!((r.matches, r.changes.len(), r.failed.len()), (5, 4, 1));
        let get = |n: &str| fs::read(root.join(n)).unwrap();
        assert_eq!(get("a.txt"), b"new one\r\nnew two\n");
        assert_eq!(get("sub/bom.txt"), b"\xef\xbb\xbfan new one");
        assert_eq!(get("sub/ansi.txt"), b"caf\xe9 new");
        assert_eq!(
            load(&root.join("sub/wide.txt"), 0, true).unwrap().enc,
            Encoding::Le
        );
        assert_eq!(get("data.bin"), b"old\0old");
        assert_eq!(get(".git/config"), b"old");
        // A file edited afterwards keeps the newer text.
        std::thread::sleep(std::time::Duration::from_millis(30));
        fs::write(root.join("a.txt"), "edited").unwrap();
        let (done, kept) = restore(r.changes);
        assert_eq!((done.len(), kept.len()), (3, 1));
        assert_eq!(get("a.txt"), b"edited");
        for (n, b) in &files[1..] {
            assert_eq!(&get(n), b, "{n}");
        }
        // Text that ANSI cannot hold must leave the file untouched.
        let r = apply(
            &[root.join("sub/ansi.txt")],
            &q,
            "\u{1f600}",
            &root.join("copies"),
        );
        assert_eq!((r.changes.len(), r.failed.len()), (0, 1));
        assert_eq!(get("sub/ansi.txt"), b"caf\xe9 old");
        fs::remove_dir_all(root).unwrap();
    }
}
