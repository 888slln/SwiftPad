//! Replace in files. Nothing is written until the user has seen the matches and
//! agreed, every original is copied first, and the last run can be undone.
use super::*;
use find::{Finder, Hit, Lines, Query};
use pattern::{Room, Template};
use prompt::say;
use std::{
    fs, io as stdio,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

const BIG: u64 = 8 * 1024 * 1024;

/// A replacement waiting for the search to finish and the user to agree.
pub struct Plan {
    query: Query,
    finder: Arc<Finder>,
    with: Template,
    /// The replacement as it was typed.
    typed: String,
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

/// The text with every match replaced, and how many there were.
fn replaced(text: &str, finder: &Finder, with: &Template) -> stdio::Result<(String, usize)> {
    let line = match scan::line_end(text.as_bytes()).map(|i| &text[i..]) {
        Some(end) if end.starts_with("\r\n") => "\r\n",
        Some(end) if end.starts_with('\r') => "\r",
        _ => "\n",
    };
    let (mut out, mut at, mut n) = (String::with_capacity(text.len()), 0, 0);
    let mut room = Room::default();
    finder.each(text, 0, &mut room, &mut |m| {
        out += &text[at..m.a];
        with.write(&m, line, &mut out);
        at = m.b;
        n += 1;
        true
    });
    if room.gave_up {
        return Err(stdio::Error::other("This pattern takes too long here"));
    }
    Ok((out + &text[at..], n))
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
pub fn survey(
    root: &Path,
    finder: &Finder,
    stop: &AtomicBool,
    missed: &AtomicUsize,
) -> stdio::Result<Vec<Entry>> {
    // Files are read whole, so take the big ones one after another.
    let big = Mutex::new(());
    find::sweep(root, stop, missed, |path, _| {
        let size = fs::metadata(path).map_or(0, |m| m.len());
        let _turn = (size > BIG).then(|| big.lock().unwrap());
        let data = match read(path) {
            Ok(d) => d?,
            Err(_) => {
                missed.fetch_add(1, Ordering::Relaxed);
                return None;
            }
        };
        let text = std::str::from_utf8(&data.bytes).ok()?;
        let (mut first, mut count) = (None, 0);
        let mut room = Room::default();
        finder.each(text, 0, &mut room, &mut |m| {
            first.get_or_insert((m.a, m.b));
            count += 1;
            true
        });
        if room.gave_up {
            missed.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        let (a, b) = first?;
        let (line, start) = Lines::default().reach(text, a);
        let hit = Hit {
            at: 0,
            line,
            col: a - start,
            len: b - a,
        };
        Some(vec![Entry {
            found: Some(Box::new((hit, (0, 0)))),
            count,
            ..Default::default()
        }])
    })
}
fn change(
    path: &Path,
    finder: &Finder,
    with: &Template,
    spare: &Path,
) -> stdio::Result<Option<(usize, SystemTime)>> {
    let Some(data) = read(path)? else {
        return Ok(None);
    };
    let text = std::str::from_utf8(&data.bytes).map_err(stdio::Error::other)?;
    let (out, n) = replaced(text, finder, with)?;
    if n == 0 {
        return Ok(None);
    }
    fs::copy(path, spare)?;
    let meta = fs::metadata(path)?;
    if meta.modified()? != data.stamp || meta.len() != data.len {
        return Err(stdio::Error::other("Another program is changing this file"));
    }
    save(path, out.as_bytes(), data.enc)?;
    Ok(Some((n, fs::metadata(path)?.modified()?)))
}
fn apply(files: &[PathBuf], finder: &Finder, with: &Template, store: &Path) -> Report {
    let mut r = Report::default();
    if let Err(e) = fs::create_dir_all(store) {
        r.failed
            .push(format!("SwiftPad couldn't make safety copies: {e}"));
        return r;
    }
    for (i, path) in files.iter().enumerate() {
        let spare = store.join(format!("{i}.bak"));
        match change(path, finder, with, &spare) {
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
/// What a replacement does, for a question about it.
pub fn change_text(find: &str, with: &str) -> String {
    if with.is_empty() {
        locale::fill("\u{201c}{find}\u{201d} will be deleted.", &[find])
    } else {
        locale::fill(
            "\u{201c}{find}\u{201d} becomes \u{201c}{with}\u{201d}.",
            &[find, with],
        )
    }
}
pub fn sample(items: &[String]) -> String {
    let mut s = items.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
    if items.len() > 8 {
        s += "\n";
        s += &locale::fill("…and {} more", &[&(items.len() - 8).to_string()])
    }
    s
}
impl App {
    /// List every file with a match, to ask about replacing them after that.
    pub unsafe fn survey(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some((query, finder, with)) = self.wanted(true) else {
            return;
        };
        let typed = self.prompt.typed(1);
        if typed == query.find && !query.regex && !with.capitals {
            say("Both texts are the same");
            return;
        }
        let finder = Arc::new(finder);
        let shared = finder.clone();
        self.in_background(move |stop, missed| survey(&root, &shared, stop, missed));
        self.plan = Some(Plan {
            query,
            finder,
            with,
            typed,
            missed: self.missed.clone(),
        });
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
            say(if skipped.is_empty() {
                "No matches found"
            } else {
                "Save the open files first"
            });
            return;
        }
        let root = self.root.clone().unwrap_or_default();
        let head = format!(
            "Replace {} in {}?",
            plural(total, "match"),
            plural(files.len(), "file")
        );
        let change = change_text(&plan.query.find, &plan.typed);
        let mut text = format!(
            "{change}{}\n\n{}\n{}",
            locale::word(if plan.query.case {
                " Capital letters must match."
            } else {
                ""
            }),
            root.display(),
            locale::word("Subfolders are included. You can undo this from the Search menu until you close SwiftPad.")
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
                "\n\nAlso skipped: {} over 128 MiB or not readable.",
                plural(missed, "item")
            );
        }
        if !sheet::confirm(self.h, Tone::Warn, &head, &text, "Replace all", "Cancel") {
            say("Nothing was changed");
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
        say("Replacing…");
        let hwnd = self.h as usize;
        std::thread::spawn(move || {
            let report = apply(&files, &plan.finder, &plan.with, &store);
            if tx.send(report).is_ok() {
                PostMessageW(hwnd as HWND, WM_APP + 2, 0, 0);
            }
        });
    }
    pub unsafe fn finish_replace(&mut self) {
        let Some(Ok(r)) = self.work.as_ref().map(mpsc::Receiver::try_recv) else {
            return;
        };
        self.work = None;
        let paths: Vec<_> = r.changes.iter().map(|c| c.path.clone()).collect();
        self.reload_changed(&paths);
        say(format!(
            "Replaced {} in {}",
            plural(r.matches, "match"),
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
        say(format!("Restored {}", plural(done.len(), "file")));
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
    fn query(find: &str, case: bool, word: bool) -> Finder {
        let query = Query {
            find: find.into(),
            case,
            word,
            replace: true,
            ..Default::default()
        };
        Finder::new(&query).unwrap()
    }
    fn matches(text: &str, finder: &Finder) -> Vec<(usize, usize)> {
        let mut out = vec![];
        finder.each(text, 0, &mut Room::default(), &mut |m| {
            out.push((m.a, m.b));
            true
        });
        out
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
    }
    #[test]
    fn replacing() {
        let change_all = |text: &str, find: &str, with: &str, regex: bool, escapes: bool| {
            let query = Query {
                find: find.into(),
                case: true,
                regex,
                escapes,
                replace: true,
                ..Default::default()
            };
            let finder = Finder::new(&query).unwrap();
            let with = query.template(&finder, with).unwrap();
            replaced(text, &finder, &with).unwrap().0
        };
        assert_eq!(change_all("a-b-a", "a", "xyz", false, false), "xyz-b-xyz");
        assert_eq!(change_all("a\\n", "\\n", "$1", false, false), "a$1");
        assert_eq!(change_all("a\r\nb\r\n", "\\n", ",", false, true), "a,b,");
        assert_eq!(
            change_all("a;b\r\n", ";", "\\n\\t", false, true),
            "a\r\n\tb\r\n"
        );
        let pairs = "one=1\ntwo=2\n";
        assert_eq!(
            change_all(pairs, r"(\w+)=(\d)", "$2: \\1", true, false),
            "1: one\n2: two\n"
        );
        assert_eq!(
            change_all(pairs, "^", "- ", true, false),
            "- one=1\n- two=2\n"
        );
        assert_eq!(
            change_all("a\r\n\r\n\r\nb", r"\n+", r"\n", true, false),
            "a\r\nb"
        );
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
        // Counted in the text the editor shows, where é takes two bytes.
        let hit = Hit {
            col: 6,
            len: 3,
            ..Default::default()
        };
        assert_eq!(ansi.hit(), Some(hit));
        let mut paths: Vec<_> = hits.into_iter().map(|e| e.path).collect();
        paths.push(root.join("missing.txt"));
        let r = apply(&paths, &q, &Template::text("new"), &root.join("copies"));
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
            &Template::text("\u{1f600}"),
            &root.join("copies"),
        );
        assert_eq!((r.changes.len(), r.failed.len()), (0, 1));
        assert_eq!(get("sub/ansi.txt"), b"caf\xe9 old");
        fs::remove_dir_all(root).unwrap();
    }
}
