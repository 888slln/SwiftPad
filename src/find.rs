//! Find in files. Several files are searched at once, a piece at a time, so the size
//! of a file doesn't matter.
use super::*;
use pattern::{Found, Pattern, Room, Template};
use scan::Needle;
use std::{
    borrow::Cow,
    cell::RefCell,
    ffi::OsStr,
    fs::{self, File},
    io::{self, Read},
    os::windows::fs::FileTypeExt,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};
pub type Stop = Arc<AtomicBool>;

/// Files are read in pieces of this size, or larger ones when a line is longer.
const PIECE: usize = 256 * 1024;
const LONGEST: usize = if cfg!(test) { 1 } else { 16 } * 1024 * 1024;
/// How much of a longer line is searched again with its next piece.
const OVERLAP: usize = 4096;
/// Lines listed for one file and for all of them. The matches are counted further.
const LINES: usize = 100;
const ROWS: usize = 20_000;

#[derive(Clone, Default, PartialEq)]
pub struct Query {
    pub find: String,
    pub case: bool,
    pub word: bool,
    pub regex: bool,
    /// `\n`, `\t` and the like stand for a character in ordinary text too.
    pub escapes: bool,
    /// A dot in a regular expression also fits a line break.
    pub dot: bool,
    /// Matches are going to be replaced. Then empty ones such as `^` count as well.
    pub replace: bool,
}
impl Query {
    /// What takes the place of a match, if `with` was typed for it.
    pub fn template(&self, finder: &Finder, with: &str) -> Result<Template, String> {
        if self.regex {
            let groups = finder.pattern.as_ref().map_or(0, |p| p.groups);
            return Template::groups(with, groups);
        }
        Ok(if self.escapes {
            Template::text(&pattern::unescape(with))
        } else {
            Template::text(with)
        })
    }
}
/// Looks for the same text again and again.
pub struct Finder {
    query: Query,
    needle: Option<Needle>,
    pattern: Option<Pattern>,
}
/// Whether a match starts and ends where a word does, as the editor sees it.
fn whole(text: &str, a: usize, b: usize) -> bool {
    let kind = |c: Option<char>| match c.unwrap_or(' ') {
        c if c.is_alphanumeric() || c == '_' => 2,
        c if c <= ' ' || c.is_whitespace() => 1,
        _ => 3,
    };
    let edge = |inside, outside| kind(inside) > 1 && kind(inside) != kind(outside);
    let within = &text[a..b];
    edge(within.chars().next(), text[..a].chars().next_back())
        && edge(within.chars().next_back(), text[b..].chars().next())
}
impl Finder {
    /// The error says what is wrong with a regular expression.
    pub fn new(query: &Query) -> Result<Self, String> {
        let mut q = query.clone();
        let (mut needle, mut pattern) = (None, None);
        if q.escapes && !q.regex {
            q.find = pattern::unescape(&q.find);
            if q.find.contains(['\r', '\n']) {
                // A pattern finds every kind of line break.
                q.find = pattern::escape(&q.find);
                q.regex = true;
            }
        }
        if q.regex {
            let mut p = Pattern::new(&q.find, q.case, q.dot)?;
            p.note = q.replace && p.groups > 0;
            pattern = Some(p);
        } else {
            needle = Needle::new(q.find.as_bytes(), q.case, q.word);
        }
        Ok(Self {
            query: q,
            needle,
            pattern,
        })
    }
    /// Whether matches can go over the end of a line.
    pub fn across(&self) -> bool {
        self.pattern.as_ref().is_some_and(|p| p.across)
    }
    /// The text to look for and the editor's search flags. None for a pattern.
    pub fn plain(&self) -> Option<(&[u8], usize)> {
        let q = &self.query;
        let flags = q.case as usize * 4 + q.word as usize * 2;
        self.pattern.is_none().then_some((q.find.as_bytes(), flags))
    }
    /// Visit every match from left to right without overlap, until `f` returns false.
    /// `text` has to start and end at the edge of a line. Only a pattern can start
    /// anywhere else than at 0.
    pub fn each(&self, text: &str, from: usize, room: &mut Room, f: &mut dyn FnMut(Found) -> bool) {
        let q = &self.query;
        if let Some(p) = &self.pattern {
            p.each(text, from, room, &mut |m| {
                m.a == m.b && !q.replace || q.word && !whole(text, m.a, m.b) || f(m)
            });
            return;
        }
        let f = RefCell::new(|a, b| f(Found::new(a, b, &text[a..b])));
        if let Some(n) = &self.needle {
            n.each(
                text.as_bytes(),
                |a| f.borrow_mut()(a, a + n.len()),
                |x, y| self.letters(&text[x..y], |a, b| f.borrow_mut()(x + a, x + b)),
            );
        } else {
            self.letters(text, |a, b| f.borrow_mut()(a, b));
        }
    }
    /// The same letter by letter, for any language. False when `f` returned false.
    fn letters(&self, text: &str, mut f: impl FnMut(usize, usize) -> bool) -> bool {
        let q = &self.query;
        let Some(first) = q.find.chars().next() else {
            return true;
        };
        let same = |a: char, b: char| a == b || !q.case && a.to_lowercase().eq(b.to_lowercase());
        let length = |at: usize| -> Option<usize> {
            let mut rest = text[at..].chars();
            let mut n = 0;
            for want in q.find.chars() {
                n += rest.next().filter(|&c| same(c, want))?.len_utf8()
            }
            Some(n)
        };
        let mut next = 0;
        for (i, c) in text.char_indices() {
            if i < next || !same(c, first) {
                continue;
            }
            let Some(n) = length(i) else { continue };
            if !q.word || whole(text, i, i + n) {
                if !f(i, i + n) {
                    return false;
                }
                next = i + n
            }
        }
        true
    }
}
/// Where a match is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hit {
    /// The offset on the disk, for files that open a page at a time.
    pub at: u64,
    /// The line, counted from 0, and the bytes before the match in it.
    pub line: usize,
    pub col: usize,
    pub len: usize,
}
/// Follows the line numbers from match to match.
#[derive(Default)]
pub struct Lines {
    line: usize,
    start: usize,
    at: usize,
}
impl Lines {
    /// Go on to `at` and return the line there and where it starts.
    pub fn reach(&mut self, text: &str, at: usize) -> (usize, usize) {
        let part = &text.as_bytes()[self.at..at];
        let n = scan::breaks(part);
        if n > 0 {
            self.line += n;
            let last = part.iter().rposition(|b| matches!(b, b'\n' | b'\r'));
            self.start = self.at + last.map_or(0, |i| i + 1);
        }
        self.at = at;
        (self.line, self.start)
    }
}
/// Whole lines of a file.
struct Piece<'a> {
    text: &'a str,
    enc: Encoding,
    /// Where it starts on the disk.
    start: u64,
    /// Matches from here on come again with the next piece.
    until: usize,
    last: bool,
}
impl Piece<'_> {
    /// How many bytes the first part of the text takes on the disk.
    fn disk(&self, at: usize) -> u64 {
        let text = &self.text[..at];
        let n = match self.enc {
            Encoding::Le | Encoding::Be => text.encode_utf16().count() * 2,
            Encoding::Ansi => to_ansi(text).map_or(at, |v| v.len()),
            Encoding::Raw => text.chars().count(),
            _ => at,
        };
        self.start + n as u64
    }
}
/// The text of some bytes, and the encoding if that is found out only now.
fn decode(b: &[u8], enc: Encoding) -> (Cow<'_, str>, Encoding) {
    let wide = |unit: fn([u8; 2]) -> u16| {
        let units = b.chunks_exact(2).map(|v| unit([v[0], v[1]]));
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect::<String>()
            .into()
    };
    match enc {
        Encoding::Le => return (wide(u16::from_le_bytes), enc),
        Encoding::Be => return (wide(u16::from_be_bytes), enc),
        _ => {}
    }
    if let Ok(s) = std::str::from_utf8(b) {
        return (s.into(), enc);
    }
    match from_ansi(b) {
        Some(s) => (s.into(), Encoding::Ansi),
        None => (b.iter().map(|&b| b as char).collect(), Encoding::Raw),
    }
}
/// The end of the last whole line.
fn cut(b: &[u8], enc: Encoding) -> Option<usize> {
    let wide: Option<fn([u8; 2]) -> u16> = match enc {
        Encoding::Le => Some(u16::from_le_bytes),
        Encoding::Be => Some(u16::from_be_bytes),
        _ => None,
    };
    if let Some(unit) = wide {
        let mut units = b.chunks_exact(2).map(|v| unit([v[0], v[1]]));
        return units.rposition(|u| u == 10).map(|i| i * 2 + 2);
    }
    b.iter()
        .rposition(|&b| b == b'\n')
        .map(|i| i + 1)
        .or_else(|| {
            // Old Mac line ends. The last one could be half of a Windows one.
            let before = b.len().checked_sub(1)?;
            b[..before].iter().rposition(|&b| b == b'\r').map(|i| i + 1)
        })
}
/// The nearest place at or before `at` that isn't in the middle of a character.
fn between(b: &[u8], mut at: usize, enc: Encoding) -> usize {
    if matches!(enc, Encoding::Le | Encoding::Be) {
        at &= !1;
        let high = at + if enc == Encoding::Le { 1 } else { 0 };
        if at >= 2 && b.get(high).is_some_and(|b| (0xdc..0xe0).contains(b)) {
            at -= 2;
        }
        return at;
    }
    for back in 0..4.min(at) {
        if b.get(at - back).is_none_or(|b| b & 0xc0 != 0x80) {
            return at - back;
        }
    }
    at
}
/// Read a text file piece by piece. False for a binary file or when it was stopped.
/// With `large`, the pieces are as large as they can be.
fn pieces(
    f: &mut impl Read,
    large: bool,
    buf: &mut Vec<u8>,
    stop: &AtomicBool,
    mut visit: impl FnMut(&Piece),
) -> io::Result<bool> {
    buf.resize(PIECE, 0);
    let (mut have, mut start) = (0, 0);
    let mut enc = None;
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let n = f.read(&mut buf[have..])?;
        let last = n == 0;
        if enc.is_none() {
            if !last && have + n < 3 {
                have += n;
                continue;
            }
            let (kind, mark) = match &buf[..have + n] {
                [0xef, 0xbb, 0xbf, ..] => (Encoding::Bom, 3),
                [0xff, 0xfe, ..] => (Encoding::Le, 2),
                [0xfe, 0xff, ..] => (Encoding::Be, 2),
                _ => (Encoding::Utf8, 0),
            };
            enc = Some(kind);
            buf.copy_within(mark..have + n, 0);
            start = mark as u64;
            have = have + n - mark;
            if !matches!(kind, Encoding::Le | Encoding::Be) && buf[..have].contains(&0) {
                return Ok(false);
            }
        } else {
            let new = &buf[have..have + n];
            if !matches!(enc, Some(Encoding::Le | Encoding::Be)) && new.contains(&0) {
                return Ok(false);
            }
            have += n;
        }
        let enc = enc.unwrap_or(Encoding::Utf8);
        let data = &buf[..have];
        let place = if large && have < LONGEST {
            None
        } else {
            cut(data, enc)
        };
        let (end, until) = match place {
            _ if last => (have, have),
            Some(n) => (n, n),
            None if have < buf.len() => continue,
            None if have < LONGEST => {
                buf.resize(have * 2, 0);
                continue;
            }
            // No end of this line in sight, so take it in parts.
            None => {
                let end = between(data, have, enc);
                (end, between(data, end - OVERLAP, enc))
            }
        };
        let (text, enc) = decode(&data[..end], enc);
        let piece = Piece {
            until: if until == end {
                text.len()
            } else {
                decode(&data[..until], enc).0.len()
            },
            text: &text,
            enc,
            start,
            last,
        };
        visit(&piece);
        if last {
            return Ok(true);
        }
        buf.copy_within(until..have, 0);
        have -= until;
        start += until as u64;
    }
}
/// One line for the list, and which part of it matched.
fn snippet(text: &str, start: usize, a: usize, b: usize) -> (String, (usize, usize)) {
    let bytes = text.as_bytes();
    let near = |mut i: usize| {
        while !text.is_char_boundary(i) {
            i -= 1
        }
        i
    };
    let most = near((a + 240).min(text.len()));
    let end = scan::line_end(&bytes[a..most]).map_or(most, |i| a + i);
    let mut from = near(start.max(a.saturating_sub(400)));
    from += text[from..a].len() - text[from..a].trim_start().len();
    let mut out = String::new();
    // The match has to be in view, so leave out some of a long start.
    if a - from > 36 {
        from = near(a - 24);
        out.push('\u{2026}');
    }
    let at = out.len() + a - from;
    let shown = |c: char| if c.is_control() { ' ' } else { c };
    out.extend(text[from..end].trim_end().chars().map(shown));
    let n = out.len();
    (out, (at.min(n), (at + b - a).min(n)))
}
/// What one thread keeps from file to file.
#[derive(Default)]
pub struct Kit {
    buf: Vec<u8>,
    pub room: Room,
}
/// The file and its lines with a match, or None when there are none.
fn look(
    f: &mut impl Read,
    long: bool,
    finder: &Finder,
    stop: &AtomicBool,
    listed: &AtomicUsize,
    kit: &mut Kit,
) -> io::Result<Option<Vec<Entry>>> {
    let mut rows = vec![Entry::default()];
    let mut line = 0;
    let Kit { buf, room } = kit;
    let text = pieces(f, finder.across(), buf, stop, |piece| {
        let mut lines = Lines {
            line,
            ..Default::default()
        };
        let text = piece.text;
        finder.each(text, 0, room, &mut |Found { a, b, .. }| {
            if a >= piece.until && !piece.last {
                return false;
            }
            rows[0].count += 1;
            if rows.len() > LINES {
                return !stop.load(Ordering::Relaxed);
            }
            let (line, start) = lines.reach(text, a);
            let one = piece.enc == Encoding::Raw;
            let size = |x: usize, y: usize| {
                if one {
                    text[x..y].chars().count()
                } else {
                    y - x
                }
            };
            let hit = Hit {
                at: if long { piece.disk(a) } else { 0 },
                line,
                col: size(start, a),
                len: size(a, b),
            };
            if rows[0].found.is_none() {
                rows[0].found = Some(Box::new((hit, (0, 0))));
            } else if rows
                .last()
                .and_then(Entry::hit)
                .is_some_and(|h| h.line == line)
            {
                return true;
            }
            if listed.fetch_add(1, Ordering::Relaxed) < ROWS {
                let (name, mark) = snippet(text, start, a, b);
                rows.push(Entry {
                    found: Some(Box::new((hit, mark))),
                    line: true,
                    name,
                    ..Default::default()
                });
            }
            true
        });
        if !piece.last && rows.len() <= LINES {
            line = lines.reach(text, piece.until).0;
        }
    })?;
    Ok((text && rows[0].count > 0).then_some(rows))
}
/// Version control data is of no interest here, and must never be edited.
fn private(name: &OsStr) -> bool {
    [".git", ".hg", ".svn", ".jj"].iter().any(|v| name == *v)
}
/// Look at every file below `root`, several at a time, and collect what `look`
/// returns in order of name. `missed` counts folders that couldn't be read. Each
/// thread has its own kit.
pub fn sweep(
    root: &Path,
    stop: &AtomicBool,
    missed: &AtomicUsize,
    look: impl Fn(&Path, &mut Kit) -> Option<Vec<Entry>> + Sync,
) -> io::Result<Vec<Entry>> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    // The files are handed out in small groups, so that a huge folder never has to be
    // listed in memory.
    let (tx, rx) = mpsc::sync_channel::<Vec<PathBuf>>(threads * 2);
    let rx = Mutex::new(rx);
    let work = || {
        let mut found = vec![];
        let mut kit = Kit::default();
        loop {
            let next = rx.lock().unwrap().recv();
            let Ok(files) = next else { return found };
            for path in files {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                if let Some(mut rows) = look(&path, &mut kit) {
                    let name = path.strip_prefix(root).unwrap_or(&path);
                    rows[0].name = name.display().to_string();
                    rows[0].path = path;
                    found.push(rows);
                }
            }
        }
    };
    let mut result = std::thread::scope(|s| {
        let team: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        let listed = (|| {
            let mut dirs = vec![root.to_owned()];
            let mut group = vec![];
            while let Some(dir) = dirs.pop() {
                let items = match fs::read_dir(&dir) {
                    Ok(items) => items,
                    Err(e) if dir == root => return Err(e),
                    Err(_) => {
                        missed.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                };
                for e in items.flatten() {
                    if stop.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    let Ok(kind) = e.file_type() else { continue };
                    if kind.is_symlink() || kind.is_symlink_dir() {
                        continue;
                    }
                    if kind.is_dir() {
                        if !private(&e.file_name()) {
                            dirs.push(e.path())
                        }
                    } else if kind.is_file() {
                        group.push(e.path());
                        if group.len() == 32 {
                            let _ = tx.send(std::mem::take(&mut group));
                        }
                    }
                }
            }
            let _ = tx.send(group);
            Ok(())
        })();
        drop(tx);
        let mut all = vec![];
        for t in team {
            all.append(&mut t.join().unwrap())
        }
        listed.map(|_| all)
    })?;
    if stop.load(Ordering::Relaxed) {
        return Ok(vec![]);
    }
    result.sort_unstable_by(|a, b| a[0].name.cmp(&b[0].name));
    Ok(result.into_iter().flatten().collect())
}
fn run(
    root: &Path,
    finder: &Finder,
    stop: &AtomicBool,
    missed: &AtomicUsize,
) -> io::Result<Vec<Entry>> {
    let listed = AtomicUsize::new(0);
    sweep(root, stop, missed, |path, kit| {
        let found = File::open(path).and_then(|mut f| {
            // Only a file that opens a page at a time needs places on the disk.
            let long = f.metadata()?.len() > LIMIT;
            look(&mut f, long, finder, stop, &listed, kit)
        });
        found.unwrap_or_else(|_| {
            missed.fetch_add(1, Ordering::Relaxed);
            None
        })
    })
}
impl App {
    pub unsafe fn cancel_scan(&mut self) {
        if let Some(stop) = self.scanning.take() {
            stop.store(true, Ordering::Relaxed)
        }
        self.plan = None;
    }
    pub unsafe fn scan(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some((_, finder, _)) = self.wanted(false) else {
            return;
        };
        self.in_background(move |stop, missed| run(&root, &finder, stop, missed))
    }
    /// Search the folder while the window stays usable. `tick` gets the result.
    pub unsafe fn in_background(
        &mut self,
        work: impl FnOnce(&AtomicBool, &AtomicUsize) -> io::Result<Vec<Entry>> + Send + 'static,
    ) {
        self.cancel_scan();
        let stop = Stop::default();
        self.scanning = Some(stop.clone());
        let missed = Arc::new(AtomicUsize::new(0));
        self.missed = missed.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let hwnd = self.h as usize;
        std::thread::spawn(move || {
            if tx.send(work(&stop, &missed)).is_ok() {
                PostMessageW(hwnd as HWND, WM_APP + 2, 0, 0);
            }
        });
        send(self.file_list(), LB_SETCOUNT, 0, 0);
        UI.with(|u| {
            let mut u = u.borrow_mut();
            u.folder = match keys::now(43, "F5") {
                k if k.is_empty() => locale::text("Searching…"),
                k => locale::fill("Searching…   {k} cancels", &[&k]),
            };
            u.rows.clear();
            u.entries.clear()
        });
        self.layout()
    }
    /// Say how much a finished search found. The files are listed in the panel.
    pub unsafe fn found(&self, files: usize, matches: usize) {
        let missed = self.missed.load(Ordering::Relaxed);
        let text = format!("{} in {}", plural(matches, "match"), plural(files, "file"));
        let mut text = locale::text(&text);
        if files == 0 {
            text = locale::text("No matches in this folder");
        }
        if missed > 0 {
            text += locale::word(". ");
            text += &locale::text(&format!("{} couldn't be read", plural(missed, "item")));
        }
        prompt::say(text);
    }
    /// Go to a match in the file that was just opened.
    pub unsafe fn reveal(&mut self, p: &Path, hit: Hit) {
        if self.d().path.as_deref() != Some(p) {
            return;
        }
        if self.d().page.is_none() {
            let d = self.d();
            let last = d.get(2154).saturating_sub(1);
            let line = hit.line.min(last);
            let end = d.s(2136, line, 0) as usize;
            let start = (d.s(2167, line, 0) as usize + hit.col).min(end);
            d.s(2232, line, 0);
            d.s(2160, start, (start + hit.len).min(end) as _);
            d.get(2169);
            return;
        }
        if self.d().dirty() {
            return;
        }
        self.command(47, (hit.at / PAGE + 1) as isize);
        if self.d().range.start > hit.at && hit.at >= PAGE {
            self.command(47, (hit.at / PAGE) as isize)
        }
        let d = self.d();
        let offset = hit.at.saturating_sub(d.range.start) as usize;
        // The byte order mark isn't part of the text.
        let mark = |n| if d.range.start == 0 { n } else { 0 };
        let start = match d.enc {
            Encoding::Le | Encoding::Be => {
                d.s(2716, 0, (offset.saturating_sub(mark(2)) / 2) as _) as usize
            }
            Encoding::Bom => offset.saturating_sub(mark(3)),
            _ => offset,
        };
        d.s(2160, start, (start + hit.len).min(d.get(2006)) as _);
        d.get(2169);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn query(find: &str) -> Query {
        Query {
            find: find.into(),
            case: true,
            ..Default::default()
        }
    }
    /// A file that hands out its bytes in small, uneven parts.
    struct Slow<'a>(&'a [u8], usize);
    impl Read for Slow<'_> {
        fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
            let n = self.1.min(self.0.len()).min(to.len());
            to[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }
    fn rows(bytes: &[u8], part: usize, q: &Query) -> Option<Vec<Entry>> {
        let finder = Finder::new(q).unwrap();
        let (stop, listed) = Default::default();
        let mut f = Slow(bytes, part);
        look(&mut f, true, &finder, &stop, &listed, &mut Kit::default()).unwrap()
    }
    fn wide(text: &str, unit: fn(u16) -> [u8; 2]) -> Vec<u8> {
        "\u{feff}"
            .chars()
            .chain(text.chars())
            .flat_map(|c| {
                let mut b = [0; 2];
                c.encode_utf16(&mut b)
                    .iter()
                    .flat_map(|&u| unit(u))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
    #[test]
    fn every_encoding() {
        let text = "é one\r\nTWO été 🌳x\rthree\n  one more\n";
        let q = Query {
            case: false,
            ..query("ÉTÉ 🌳X")
        };
        let ansi = b"\xe9 one\r\nTWO \xe9t\xe9 x\rthree\n";
        let files = [
            (text.as_bytes().to_vec(), 12),
            ([b"\xef\xbb\xbf", text.as_bytes()].concat(), 15),
            (wide(text, u16::to_le_bytes), 24),
            (wide(text, u16::to_be_bytes), 24),
        ];
        for (bytes, at) in &files {
            for part in [1, 2, 3, 7, 1000] {
                let r = rows(bytes, part, &q).unwrap();
                assert_eq!((r.len(), r[0].count), (2, 1));
                let hit = Hit {
                    at: *at,
                    line: 1,
                    col: 4,
                    len: 11,
                };
                assert_eq!(r[1].hit(), Some(hit), "{part}");
                assert_eq!(r[1].name, "TWO été 🌳x");
                assert_eq!(
                    {
                        let mark = r[1].found.as_ref().unwrap().1;
                        &r[1].name[mark.0..mark.1]
                    },
                    "été 🌳x"
                );
            }
        }
        let r = rows(
            ansi,
            5,
            &Query {
                case: false,
                ..query("ÉTÉ")
            },
        )
        .unwrap();
        assert_eq!(
            r[1].hit(),
            Some(Hit {
                at: 11,
                line: 1,
                col: 4,
                len: 5
            })
        );
        assert!(rows(b"one\0one", 100, &query("one")).is_none());
        assert!(rows(b"", 100, &query("one")).is_none());
    }
    /// Pieces and small reads never lose, repeat or move a match.
    #[test]
    fn pieces_change_nothing() {
        let mut dice = scan::Dice(5);
        for round in 0..60 {
            let lines = if round % 4 == 0 { 60_000 } else { 40 };
            let mut text = String::new();
            for _ in 0..dice.roll(lines) {
                text += ["one two", "", "é one", "ONE", "x"][dice.roll(5)];
                text += ["\n", "\r\n", "\n", " "][dice.roll(4)];
            }
            let across = Query {
                regex: true,
                ..query("(two|é one)\\n+x")
            };
            for q in [
                query("one"),
                across,
                Query {
                    case: false,
                    word: true,
                    ..query("one")
                },
                Query {
                    regex: true,
                    ..query("^\\w+ o?|two$")
                },
            ] {
                let finder = Finder::new(&q).unwrap();
                let (mut want, mut lines) = (vec![], Lines::default());
                finder.each(
                    &text,
                    0,
                    &mut Room::default(),
                    &mut |Found { a, b, .. }| {
                        let (line, start) = lines.reach(&text, a);
                        want.push(Hit {
                            at: a as u64,
                            line,
                            col: a - start,
                            len: b - a,
                        });
                        true
                    },
                );
                let part = 1 + dice.roll(if text.len() > 9999 { 90_000 } else { 30 });
                let r = rows(text.as_bytes(), part, &q).unwrap_or_default();
                assert_eq!(r.first().map_or(0, |r| r.count), want.len());
                want.dedup_by_key(|h| h.line);
                want.truncate(LINES);
                let got: Vec<_> = r.iter().skip(1).map(|r| r.hit().unwrap()).collect();
                assert_eq!(got, want);
            }
        }
    }
    #[test]
    fn a_line_without_end() {
        // The match lies across the place where the line is taken apart.
        for shift in [0, 1, 5, OVERLAP - 3, OVERLAP] {
            let mut text = "é".repeat(LONGEST / 2 - 4);
            text.truncate(text.len() - shift / 2 * 2);
            text += "needle in a haystack é";
            text += &"y".repeat(9000);
            let r = rows(text.as_bytes(), 1 << 20, &query("needle in a haystack")).unwrap();
            assert_eq!((r.len(), r[0].count), (2, 1), "{shift}");
            let at = text.find("needle").unwrap();
            assert_eq!(r[0].hit().unwrap().at, at as u64);
        }
    }
    #[test]
    fn short_and_long_lines_in_the_list() {
        let show = |text: &str, a: usize, b: usize| {
            let (s, m) = snippet(text, 0, a, b);
            (s[m.0..m.1].to_owned(), s)
        };
        assert_eq!(
            show("\t\tlet x\t= 1;\r\n", 2, 5),
            ("let".into(), "let x = 1;".into())
        );
        let long = "a ".repeat(300) + "here" + &" b".repeat(300);
        let (hit, s) = show(&long, 600, 604);
        assert_eq!(hit, "here");
        assert!(s.starts_with('\u{2026}') && s.len() < 300, "{s}");
    }
}
