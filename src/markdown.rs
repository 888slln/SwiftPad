//! Shows Markdown with its formatting instead of its symbols. Only the drawing changes,
//! never the text. Symbols are hidden until the caret is in the piece they belong to.
use super::*;
use std::ops::Range;

/// Waits for a double click before it shows the symbols under the mouse.
pub const TIMER: usize = 12;
const STRIKE: usize = 14;
const RULE: usize = 13;
/// Symbols in longer lines stay visible.
const LONGEST: usize = 16 * 1024;
/// How many lines to style in one go.
const LINES: usize = 500;

// Parts of a style number: text has the first three, and a heading adds its level.
const BOLD: u8 = 1;
const SLANT: u8 = 2;
const LINK: u8 = 4;
/// Not part of the number, because it is drawn as a line through the text.
const CROSSED: u8 = 8;
const HEADING: u8 = 8;
const HIDDEN: u8 = 40;
const SYMBOL: u8 = 41;
const BULLET: u8 = 42;
const TODO: u8 = 43;
const DONE: u8 = 44;
const QUOTE: u8 = 45;
const NUMBER: u8 = 46;
const CODE: u8 = 47;
const BLOCK: u8 = 48;
const FENCE: u8 = 49;
const TABLE: u8 = 50;
const TITLES: u8 = 51;
const GRID: u8 = 52;
const SPACE: u8 = 53;

// What one line tells the next one.
const TICKS: u32 = 1;
const WAVES: u32 = 2;
const FRONT: u32 = 3;
const KIND: u32 = 3;
const LIST: u32 = 1 << 10;
const EMPTY: u32 = 1 << 11;
const INDENTED: u32 = 1 << 12;
const ROWS: u32 = 1 << 13;
const TEXT: u32 = 1 << 14;
const QUOTED: u32 = 1 << 15;
const FIRST: u32 = 1 << 16;

/// One line, ready to be drawn.
#[derive(Default)]
struct Line {
    styles: Vec<u8>,
    state: u32,
    /// Where the text starts after symbols for a list, a quote or a heading.
    body: usize,
    rule: bool,
    links: Vec<(Range<usize>, String)>,
    crossed: Vec<Range<usize>>,
}
/// The part of the line that the caret or the selection is in.
type Caret = Option<(usize, usize)>;

fn blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t')
}
fn trim(t: &[u8]) -> &[u8] {
    t.trim_ascii()
}
fn run(t: &[u8], at: usize) -> usize {
    t[at..].iter().take_while(|&&b| b == t[at]).count()
}
/// Spaces at the start: how many bytes, and how wide.
fn indent(t: &[u8]) -> (usize, usize) {
    let mut wide = 0;
    let n = t.iter().take_while(|b| blank(**b)).count();
    for b in &t[..n] {
        wide += if *b == b'\t' { 4 - wide % 4 } else { 1 };
    }
    (n, wide)
}
/// The line under the titles of a table.
fn divides(t: &[u8]) -> bool {
    let has = |c| t.contains(&c);
    has(b'|') && has(b'-') && t.iter().all(|b| b"|-: \t".contains(b))
}
fn rule(t: &[u8]) -> bool {
    let t = trim(t);
    let Some(&c) = t.first().filter(|c| b"-*_".contains(c)) else {
        return false;
    };
    t.iter().all(|&b| b == c || blank(b)) && t.iter().filter(|b| **b == c).count() > 2
}
/// The level of heading that this line makes of the text above it.
fn underline(t: &[u8]) -> Option<u8> {
    let (_, wide) = indent(t);
    let t = trim(t);
    let c = *t.first().filter(|_| wide < 4)?;
    if t.iter().any(|&b| b != c) {
        return None;
    }
    match c {
        b'=' => Some(1),
        b'-' if t.len() > 1 => Some(2),
        _ => None,
    }
}
/// How long the symbol of a list item is, and whether it is a number.
fn item(t: &[u8]) -> Option<(usize, bool)> {
    let digits = t.iter().take_while(|b| b.is_ascii_digit()).count();
    let n = match t.get(digits)? {
        b'-' | b'*' | b'+' if digits == 0 => 1,
        b'.' | b')' if (1..10).contains(&digits) => digits + 1,
        _ => return None,
    };
    t.get(n)
        .is_none_or(|b| blank(*b))
        .then_some((n, digits > 0))
}
/// The number of #s of a heading, and where its text starts.
fn heading(t: &[u8]) -> Option<(u8, usize)> {
    let n = t.iter().take_while(|b| **b == b'#').count();
    if !(1..7).contains(&n) || t.get(n).is_some_and(|b| !blank(*b)) {
        return None;
    }
    Some((n as u8, n + indent(&t[n..]).0))
}
/// The kind and length of the line that opens a block of code.
fn fence(t: &[u8]) -> Option<(u32, usize)> {
    let c = *t.first()?;
    let n = run(t, 0);
    match c {
        b'`' if n > 2 && !t[n..].contains(&b'`') => Some((TICKS, n)),
        b'~' if n > 2 => Some((WAVES, n)),
        _ => None,
    }
}
fn touches(caret: Caret, r: &Range<usize>) -> bool {
    caret.is_some_and(|(a, b)| a <= r.end && b >= r.start)
}
fn line(t: &[u8], next: &[u8], before: u32, caret: Caret) -> Line {
    let mut l = Line {
        styles: vec![0; t.len()],
        ..Line::default()
    };
    let end = t.len();
    let mut kind = before & KIND;
    if before & FIRST != 0 && trim(t) == b"---" && next.contains(&b':') {
        l.styles.fill(FENCE);
        l.state = FRONT;
        return l;
    }
    if kind == FRONT {
        let last = matches!(trim(t), b"---" | b"...");
        l.styles.fill(if last { FENCE } else { BLOCK });
        l.state = if last { EMPTY } else { FRONT };
        return l;
    }
    // Quotes come first, because anything can be in one.
    let mut at = 0;
    if kind == 0 || before & QUOTED != 0 {
        loop {
            let (n, wide) = indent(&t[at..]);
            if wide > 3 || t.get(at + n) != Some(&b'>') {
                break;
            }
            l.styles[at + n] = if touches(caret, &(at + n..at + n + 1)) {
                SYMBOL
            } else {
                QUOTE
            };
            at += n + 1;
            if t.get(at).is_some_and(|b| blank(*b)) {
                at += 1
            }
        }
        if at == 0 {
            kind = 0
        }
    }
    let quoted = if at > 0 { QUOTED } else { 0 };
    let rest = &t[at..];
    let (n, wide) = indent(rest);
    let inner = &rest[n..];
    l.body = at + n;
    if kind != 0 {
        let size = (before >> 2 & 255) as usize;
        let c = if kind == TICKS { b'`' } else { b'~' };
        let t = trim(rest);
        let last = wide < 4 && t.len() >= size && t.iter().all(|&b| b == c);
        l.styles[at..].fill(if last { FENCE } else { BLOCK });
        l.state = if last {
            before & LIST | EMPTY
        } else {
            before & (KIND | 255 << 2 | LIST) | quoted
        };
        return l;
    }
    if inner.is_empty() {
        l.state = before & (LIST | INDENTED) | EMPTY;
        return l;
    }
    let list = before & LIST != 0;
    if wide > 3 && !list && before & (EMPTY | INDENTED | FIRST) != 0 {
        l.styles[at..].fill(BLOCK);
        l.state = INDENTED;
        return l;
    }
    let keep = if wide > 1 { before & LIST } else { 0 };
    if let Some((kind, n)) = fence(inner) {
        l.styles[at..].fill(FENCE);
        l.state = kind | (n.min(255) as u32) << 2 | keep | quoted;
        return l;
    }
    if let Some((level, n)) = heading(inner) {
        let from = l.body + n;
        // #s at the end only count after a space.
        let text = t[from..].trim_ascii_end();
        let bare = text.len() - text.iter().rev().take_while(|b| **b == b'#').count();
        let to = if bare == 0 || blank(text[bare - 1]) {
            from + text[..bare].trim_ascii_end().len()
        } else {
            end
        };
        let (front, back) = (l.body..from, to..end);
        for r in [front, back] {
            let shown = touches(caret, &r) || from >= end;
            l.styles[r].fill(if shown { SYMBOL } else { HIDDEN });
        }
        l.body = from;
        inline(t, from..to, HEADING + (level - 1) * 4, caret, &mut l);
        l.state = EMPTY;
        return l;
    }
    if before & TEXT != 0 && underline(rest).is_some() {
        l.styles[at..].fill(SYMBOL);
        l.state = EMPTY;
        return l;
    }
    if rule(inner) && wide < 4 {
        let shown = touches(caret, &(0..end));
        l.styles[at..].fill(if shown { SYMBOL } else { HIDDEN });
        l.rule = !shown;
        l.state = EMPTY;
        return l;
    }
    let titles = inner.contains(&b'|') && divides(next);
    if titles || before & ROWS != 0 && inner.contains(&b'|') {
        // Cells keep their symbols and a font of one width, so columns stay lined up.
        let style = if titles { TITLES } else { TABLE };
        let bar = divides(inner);
        for (s, b) in l.styles[at..].iter_mut().zip(rest) {
            *s = if bar || *b == b'|' { GRID } else { style }
        }
        l.state = ROWS;
        return l;
    }
    if let Some((n, number)) = item(inner).filter(|_| wide < 4 || list) {
        let mark = l.body..l.body + n;
        l.styles[at..mark.start].fill(SPACE);
        let shown = touches(caret, &mark);
        l.styles[mark.clone()].fill(match number {
            true => NUMBER,
            false if shown => SYMBOL,
            false => BULLET,
        });
        l.body = mark.end + indent(&t[mark.end..]).0;
        let task = &t[l.body..];
        if task.len() > 3 && task[0] == b'[' && task[2] == b']' && blank(task[3]) {
            let style = match task[1] {
                b' ' => TODO,
                b'x' | b'X' => DONE,
                _ => 0,
            };
            if style != 0 {
                let r = l.body..l.body + 3;
                let shown = touches(caret, &r);
                l.styles[r].fill(if shown { SYMBOL } else { style });
                l.body += 4;
            }
        }
        inline(t, l.body..end, 0, caret, &mut l);
        l.state = LIST;
        return l;
    }
    if list && n > 0 {
        l.styles[at..l.body].fill(SPACE)
    }
    let level = underline(next).filter(|_| !list && !trim(next).is_empty());
    let base = level.map_or(0, |v| HEADING + (v - 1) * 4);
    inline(t, l.body..end, base, caret, &mut l);
    // Text right below an item still belongs to it.
    let keep = if before & EMPTY == 0 {
        before & LIST
    } else {
        keep
    };
    l.state = TEXT | keep;
    l
}
/// Stars, underscores or tildes that can start or end something.
struct Mark {
    at: usize,
    len: usize,
    c: u8,
    opens: bool,
    closes: bool,
}
fn mark(t: &[u8], r: &Range<usize>, at: usize) -> Mark {
    let c = t[at];
    let len = run(&t[..r.end], at);
    let side = |i: Option<usize>| i.filter(|i| r.contains(i)).map_or(b' ', |i| t[i]);
    let (a, b) = (side(at.checked_sub(1)), side(Some(at + len)));
    let (sa, sb) = (a.is_ascii_whitespace(), b.is_ascii_whitespace());
    let (pa, pb) = (a.is_ascii_punctuation(), b.is_ascii_punctuation());
    let left = !sb && (!pb || sa || pa);
    let right = !sa && (!pa || sb || pb);
    // An underscore inside a word is only a letter.
    let word = c == b'_';
    Mark {
        at,
        len,
        c,
        opens: left && (!word || !right || pa),
        closes: right && (!word || !left || pb),
    }
}
/// The address in `(address "title")`, and where that ends.
fn address(t: &[u8], from: usize, end: usize) -> Option<(String, usize)> {
    let mut depth = 0;
    let mut i = from;
    loop {
        match *t[..end].get(i)? {
            b'\\' => i += 1,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    let inside = String::from_utf8_lossy(trim(&t[from + 1..i])).into_owned();
    let url = match inside.strip_prefix('<').and_then(|v| v.split_once('>')) {
        Some((url, _)) => url.into(),
        None => inside.split_whitespace().next().unwrap_or("").into(),
    };
    Some((url, i + 1))
}
/// How much of this is an address written out in the text.
fn plain_address(t: &[u8]) -> usize {
    let starts = |s: &str| t.len() > s.len() && t[..s.len()].eq_ignore_ascii_case(s.as_bytes());
    if !["https://", "http://", "www."].iter().any(|s| starts(s)) {
        return 0;
    }
    let ends = |b: &u8| b.is_ascii_whitespace() || b"<>\"`|".contains(b);
    trimmed(t, t.iter().position(ends).unwrap_or(t.len()))
}
/// The length of an address without the punctuation of the sentence around it.
pub fn trimmed(t: &[u8], mut n: usize) -> usize {
    while n > 0 {
        let last = t[n - 1];
        let open = || t[..n].iter().filter(|b| **b == b'(').count();
        let close = || t[..n].iter().filter(|b| **b == b')').count();
        if !b".,;:!?'*_~]".contains(&last) && !(last == b')' && close() > open()) {
            break;
        }
        n -= 1
    }
    n
}
/// Style the text of a line. `base` is 0, or the first style of a heading.
fn inline(t: &[u8], r: Range<usize>, base: u8, caret: Caret, l: &mut Line) {
    if t.len() > LONGEST {
        l.styles[r].fill(base);
        return;
    }
    let mut look = vec![0u8; t.len()];
    // Symbols, each with the whole piece that shows them when the caret is in it.
    let mut symbols: Vec<(Range<usize>, Range<usize>)> = vec![];
    let mut marks: Vec<Mark> = vec![];
    let mut open: Vec<(usize, usize)> = vec![];
    let mut code: Vec<Range<usize>> = vec![];
    let mut i = r.start;
    while i < r.end {
        let more = &t[i..r.end];
        match t[i] {
            b'\\' if more.get(1).is_some_and(u8::is_ascii_punctuation) => {
                symbols.push((i..i + 1, i..i + 2));
                i += 2;
            }
            b'`' => {
                let n = run(more, 0);
                let mut j = n;
                while j < more.len() && (more[j] != b'`' || run(more, j) != n) {
                    j += if more[j] == b'`' { run(more, j) } else { 1 }
                }
                if j < more.len() {
                    let all = i..i + j + n;
                    symbols.push((i..i + n, all.clone()));
                    symbols.push((i + j..i + j + n, all.clone()));
                    code.push(i + n..i + j);
                    i = all.end;
                } else {
                    i += n
                }
            }
            b'<' => {
                let close = more.iter().position(|b| *b == b'>').unwrap_or(0);
                let inside = &more[1..close.max(1)];
                let text = String::from_utf8_lossy(inside);
                let all = i..i + close + 1;
                if inside.is_empty() {
                    i += 1;
                } else if web(&text) || text.contains('@') && !text.contains(' ') {
                    symbols.push((i..i + 1, all.clone()));
                    symbols.push((all.end - 1..all.end, all.clone()));
                    look[i + 1..all.end - 1].iter_mut().for_each(|v| *v |= LINK);
                    let to = if web(&text) {
                        text.into_owned()
                    } else {
                        format!("mailto:{text}")
                    };
                    l.links.push((i + 1..all.end - 1, to));
                    i = all.end;
                } else if inside[0].is_ascii_alphabetic() || b"/!".contains(&inside[0]) {
                    l.styles[all.clone()].fill(SYMBOL);
                    look[all.clone()].fill(128);
                    i = all.end;
                } else {
                    i += 1
                }
            }
            b'!' if more.get(1) == Some(&b'[') => {
                open.push((i, i + 2));
                i += 2;
            }
            b'[' => {
                open.push((i, i + 1));
                i += 1;
            }
            b']' => {
                let Some((a, text)) = open.pop() else {
                    i += 1;
                    continue;
                };
                let found = match more.get(1) {
                    Some(b'(') => address(t, i + 1, r.end),
                    Some(b'[') => {
                        let n = more[2..].iter().position(|b| *b == b']');
                        n.map(|n| (String::new(), i + n + 3))
                    }
                    _ => None,
                };
                // Without a text there would be nothing left to see.
                let Some((url, to)) = found.filter(|_| i > text) else {
                    i += 1;
                    continue;
                };
                symbols.push((a..text, a..to));
                symbols.push((i..to, a..to));
                look[text..i].iter_mut().for_each(|v| *v |= LINK);
                if !url.is_empty() {
                    l.links.push((text..i, url));
                }
                i = to;
            }
            b'*' | b'_' | b'~' => {
                let m = mark(t, &r, i);
                i += m.len;
                if marks.len() < 1000 && (m.c != b'~' || m.len == 2) {
                    marks.push(m)
                }
            }
            b'h' | b'H' | b'w' | b'W' if i == r.start || !t[i - 1].is_ascii_alphanumeric() => {
                let n = plain_address(more);
                if n > 0 {
                    look[i..i + n].iter_mut().for_each(|v| *v |= LINK);
                    let url = String::from_utf8_lossy(&more[..n]);
                    let to = if web(&url) {
                        url.into_owned()
                    } else {
                        format!("https://{url}")
                    };
                    l.links.push((i..i + n, to));
                }
                i += n.max(1)
            }
            _ => i += 1,
        }
    }
    // Each one that can end something looks back for its start.
    let mut stack: Vec<Mark> = vec![];
    for mut m in marks {
        while m.closes && m.len > 0 {
            let fits = |o: &Mark| {
                let odd = (o.closes || m.opens) && (o.len + m.len) % 3 == 0;
                o.c == m.c && !(odd && (o.len % 3 != 0 || m.len % 3 != 0))
            };
            let Some(k) = stack.iter().rposition(fits) else {
                break;
            };
            stack.truncate(k + 1);
            let o = &mut stack[k];
            let n = if o.len > 1 && m.len > 1 { 2 } else { 1 };
            let (a, b) = (o.at + o.len, m.at);
            let add = match (m.c, n) {
                (b'~', _) => CROSSED,
                (_, 2) => BOLD,
                _ => SLANT,
            };
            look[a..b].iter_mut().for_each(|v| *v |= add);
            let all = a - n..b + n;
            symbols.push((a - n..a, all.clone()));
            symbols.push((b..b + n, all));
            o.len -= n;
            m.at += n;
            m.len -= n;
            if o.len == 0 {
                stack.pop();
            }
        }
        if m.opens && m.len > 0 {
            stack.push(m)
        }
    }
    for i in r.clone() {
        if look[i] & 128 == 0 {
            l.styles[i] = base + (look[i] & (BOLD | SLANT | LINK))
        }
        if look[i] & CROSSED != 0 {
            match l.crossed.last_mut().filter(|v| v.end == i) {
                Some(v) => v.end += 1,
                None => l.crossed.push(i..i + 1),
            }
        }
    }
    for c in code {
        l.styles[c].fill(CODE)
    }
    for (s, all) in symbols {
        let shown = touches(caret, &all);
        l.styles[s].fill(if shown { SYMBOL } else { HIDDEN })
    }
    if base > 0 {
        // Headings are bold already, so they only have slanted text and links.
        for i in r {
            let v = l.styles[i];
            if v < HIDDEN {
                l.styles[i] = base + ((v - base) >> 1)
            }
        }
    }
}
/// Whether this is a link that is safe to hand to Windows.
fn web(url: &str) -> bool {
    let starts = |s: &str| {
        url.get(..s.len())
            .is_some_and(|v| v.eq_ignore_ascii_case(s))
    };
    ["https://", "http://", "mailto:"].iter().any(|s| starts(s))
        && !url.contains(|c: char| c.is_whitespace() || c.is_control() || "\"<>\\".contains(c))
}

struct View {
    h: HWND,
    /// The text whose symbols show, as positions.
    shown: Caret,
    /// Nobody has moved the caret since the file opened.
    fresh: bool,
}
thread_local! {static VIEWS: RefCell<Vec<View>> = const { RefCell::new(vec![]) };}

unsafe fn get(h: HWND, m: u32, a: usize) -> usize {
    send(h, m, a, 0) as usize
}
/// Whether this editor shows formatted text.
pub fn on(h: HWND) -> bool {
    VIEWS.with(|v| v.borrow().iter().any(|v| v.h == h))
}
/// The same for the document map, which shows the text of another window.
unsafe fn owner(h: HWND) -> Option<HWND> {
    let all: Vec<HWND> = VIEWS.with(|v| v.borrow().iter().map(|v| v.h).collect());
    if all.is_empty() || all.contains(&h) {
        return all.contains(&h).then_some(h);
    }
    let doc = send(h, 2357, 0, 0);
    all.into_iter().find(|&v| send(v, 2357, 0, 0) == doc)
}
/// Whether this tab can switch.
pub fn fits(d: &Doc) -> bool {
    d.lang.lexer == "markdown" && d.lang.added.is_none()
}
/// Forget a window before its language changes.
pub unsafe fn forget(h: HWND) {
    let had = VIEWS.with(|v| {
        let mut v = v.borrow_mut();
        let n = v.len();
        v.retain(|v| v.h != h);
        n != v.len()
    });
    if had {
        send(h, 2500, STRIKE, 0);
        send(h, 2505, 0, send(h, 2006, 0, 0));
        send(h, 2045, RULE, 0);
    }
}
/// Turn the view on or off as it should be. Whether that changed anything.
pub unsafe fn sync(d: &Doc) -> bool {
    // The document map follows its editor.
    if GetDlgCtrlID(d.h) == 98 {
        return false;
    }
    let want = fits(d) && prefs::get().markdown && !compare::has(d.h);
    if want == on(d.h) {
        return false;
    }
    if want {
        d.s(4033, 0, 0);
        d.get(2005);
        VIEWS.with(|v| {
            v.borrow_mut().push(View {
                h: d.h,
                shown: None,
                fresh: true,
            })
        });
        d.s(2032, 0, 0);
    } else {
        d.lex();
    }
    true
}
/// Fonts and colours, if this window shows formatted text.
pub unsafe fn theme(d: &Doc, dark: bool) -> bool {
    if owner(d.h).is_none() {
        return false;
    }
    let p = prefs::get();
    let look = themes::look(dark);
    let c = chrome::colors(dark);
    let text = (p.size + 1) * 100;
    let set = |i: u8, m: u32, v: isize| {
        d.s(m, i as _, v);
    };
    let font = |i: u8, name: &std::ffi::CStr| set(i, 2056, name.as_ptr() as _);
    let link = rgb(lang::Role::Func.color(dark)) as isize;
    for i in 0..HEADING + 24 {
        font(i, c"Segoe UI");
        set(i, 2051, rgb(look.text) as _);
        let (size, bold, slant, linked) = if i < HEADING {
            (100, i & BOLD != 0, i & SLANT != 0, i & LINK != 0)
        } else {
            let (level, more) = ((i - HEADING) / 4, i % 4);
            let size = [145, 125, 110, 100, 100, 100][level as usize];
            (size, true, more & 1 != 0, more & 2 != 0)
        };
        set(i, 2061, (text * size / 100) as _);
        set(i, 2053, bold as _);
        set(i, 2054, slant as _);
        if linked {
            set(i, 2051, link);
            set(i, 2059, 1);
            set(i, 2409, 1);
        }
    }
    let back = rgb(chrome::blend(c.sheet, c.ink, 20)) as isize;
    for i in [HIDDEN, SYMBOL, BULLET, TODO, DONE, QUOTE, NUMBER] {
        font(i, c"Segoe UI");
        set(i, 2061, text as _);
        set(i, 2051, rgb(c.sub) as _);
    }
    for (i, sign, name) in [
        (HIDDEN, c"", c"Segoe UI"),
        (BULLET, c"\u{2022}", c"Segoe UI"),
        (TODO, c"\u{2610}", c"Segoe UI Symbol"),
        (DONE, c"\u{2611}", c"Segoe UI Symbol"),
        (QUOTE, c"\u{2503}", c"Segoe UI Symbol"),
    ] {
        font(i, name);
        set(i, 2074, 0);
        set(i, 2256, sign.as_ptr() as _);
    }
    for i in [BULLET, DONE, QUOTE] {
        set(i, 2051, rgb(c.accent) as _);
    }
    // The rest keeps the font for code.
    set(CODE, 2051, rgb(lang::Role::Text.color(dark)) as _);
    for i in [BLOCK, FENCE] {
        set(i, 2052, back);
        set(i, 2057, 1);
    }
    for i in [FENCE, GRID] {
        set(i, 2051, rgb(c.sub) as _);
    }
    set(TITLES, 2053, 1);
    // Rows are as high as the largest heading needs. With less room above, other text
    // isn't too far apart, and the line through crossed out text is at its middle.
    d.s(2525, -px(4) as isize as usize, 0);
    d.s(2527, 0, 0);
    d.s(2080, STRIKE, 4);
    d.s(2082, STRIKE, rgb(look.text) as _);
    d.s(2040, RULE, 29);
    d.s(2042, RULE, rgb(chrome::blend(c.sheet, c.ink, 90)) as _);
    true
}
pub unsafe fn read(h: HWND, a: usize, b: usize) -> Vec<u8> {
    let p = send(h, 2643, a, (b - a) as _) as *const u8;
    if p.is_null() || b <= a {
        return vec![];
    }
    std::slice::from_raw_parts(p, b - a).to_vec()
}
unsafe fn parse(h: HWND, n: usize, shown: Caret) -> (usize, Line) {
    let (a, b) = (get(h, 2167, n), get(h, 2136, n));
    let text = read(h, a, b);
    let next = if n + 1 < get(h, 2154, 0) {
        let (a, b) = (get(h, 2167, n + 1), get(h, 2136, n + 1));
        read(h, a, b.min(a + 1000))
    } else {
        vec![]
    };
    let before = match n {
        0 => FIRST | EMPTY,
        _ => get(h, 2093, n - 1) as u32,
    };
    let caret = shown
        .filter(|s| s.0 <= b && s.1 >= a)
        .map(|s| (s.0.max(a) - a, s.1.min(b) - a));
    (a, line(&text, &next, before, caret))
}
unsafe fn paint(h: HWND, lines: Range<usize>, shown: Caret) {
    let from = get(h, 2167, lines.start);
    let mut styles: Vec<u8> = vec![];
    let mut crossed = vec![];
    for n in lines.clone() {
        let (a, l) = parse(h, n, shown);
        // Line ends, which also colour the rest of the row in a block of code.
        let filled = l.styles.last().is_some_and(|s| matches!(*s, BLOCK | FENCE));
        styles.resize(a - from, if filled { BLOCK } else { 0 });
        let block = filled || l.styles.is_empty() && l.state & KIND != 0;
        styles.extend(l.styles);
        let next = if n + 1 < get(h, 2154, 0) {
            get(h, 2167, n + 1)
        } else {
            get(h, 2006, 0)
        };
        styles.resize(next - from, if block { BLOCK } else { 0 });
        crossed.extend(l.crossed.iter().map(|r| (a + r.start, r.len())));
        send(h, 2092, n, l.state as _);
        let has = send(h, 2046, n, 0) & (1 << RULE) != 0;
        if has != l.rule {
            send(h, if has { 2044 } else { 2043 }, n, RULE as _);
        }
    }
    send(h, 2032, from, 0);
    send(h, 2073, styles.len(), styles.as_ptr() as _);
    send(h, 2500, STRIKE, 0);
    send(h, 2505, from, styles.len() as _);
    for (a, n) in crossed {
        send(h, 2504, a, n as _);
    }
}
/// The editor wants to draw up to here.
pub unsafe fn style(h: HWND, end: usize) {
    let Some(owner) = owner(h) else { return };
    let shown = VIEWS.with(|v| v.borrow().iter().find(|v| v.h == owner)?.shown);
    let done = get(h, 2028, 0);
    if done >= end {
        return;
    }
    // A line can turn the one above it into a heading or the titles of a table.
    let mut n = get(h, 2166, done).saturating_sub(1);
    let last = get(h, 2166, end) + 1;
    while n < last {
        let to = last.min(n + LINES);
        paint(h, n..to, shown);
        n = to
    }
}
/// Show the symbols at the caret, and hide the ones it left.
unsafe fn reveal(h: HWND, mouse: bool) {
    let (caret, anchor) = (get(h, 2008, 0), get(h, 2009, 0));
    let (a, b) = (caret.min(anchor), caret.max(anchor));
    if mouse && a != b {
        return;
    }
    let same = get(h, 2166, a) == get(h, 2166, b);
    let change = VIEWS.with(|v| {
        let mut v = v.borrow_mut();
        let v = v.iter_mut().find(|v| v.h == h)?;
        v.fresh &= b == 0;
        let now = Some((a, b)).filter(|_| same && !v.fresh);
        let old = std::mem::replace(&mut v.shown, now);
        (old != now).then_some((old, now))
    });
    let Some((old, now)) = change else { return };
    let done = get(h, 2028, 0);
    let last = get(h, 2006, 0);
    let mut lines: Vec<usize> = [old, now]
        .iter()
        .flatten()
        .map(|s| get(h, 2166, s.0.min(last)))
        .collect();
    lines.dedup();
    for n in lines {
        // Lines after this get their styles when they are drawn.
        if get(h, 2167, n) < done {
            paint(h, n..n + 1, now);
        }
    }
    send(h, 2032, done, 0);
}
/// The selection or the text changed.
pub unsafe fn moved(h: HWND) {
    if !on(h) {
        return;
    }
    // Text that moves between two clicks would make the second one miss.
    if GetKeyState(VK_LBUTTON as _) < 0 {
        SetTimer(GetParent(h), TIMER, GetDoubleClickTime(), None);
    } else {
        reveal(h, false)
    }
}
pub unsafe fn settle(main: HWND) {
    if GetKeyState(VK_LBUTTON as _) < 0 {
        return;
    }
    KillTimer(main, TIMER);
    let all: Vec<HWND> = VIEWS.with(|v| v.borrow().iter().map(|v| v.h).collect());
    for h in all {
        reveal(h, true)
    }
}
/// A click on a link. With Ctrl it opens.
pub unsafe fn click(h: HWND, pos: usize, open: bool) {
    if !on(h) {
        return;
    }
    let (a, l) = parse(h, get(h, 2166, pos), None);
    let at = pos.saturating_sub(a);
    let Some((_, url)) = l.links.into_iter().find(|l| l.0.contains(&at)) else {
        return;
    };
    follow(h, pos, &url, open)
}
/// Open this address, or say how to.
pub unsafe fn follow(h: HWND, pos: usize, url: &str, open: bool) {
    if !open {
        prefs::note(format!("Ctrl+click opens {url}"));
        return;
    }
    // Ctrl+click also adds a second caret.
    send(h, 2556, pos, 0);
    if !web(url) {
        prefs::note("Only web and mail links can be opened from here");
        return;
    }
    // The tests note the address in a file instead of opening a browser.
    if let Some(file) = std::env::var_os("SWIFTPAD_LINKS") {
        let _ = std::fs::write(file, url);
        return;
    }
    let code = late::ShellExecuteW(
        GetParent(h),
        w("open").as_ptr(),
        w(url).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    );
    if code as usize <= 32 {
        prefs::note("Windows couldn't open this link");
    }
}
/// How to put `n` stars around `a..b`, or take them away: the text without the stars
/// that are selected with it, and whether it has them already.
fn around(t: &[u8], mut a: usize, mut b: usize, n: usize) -> (usize, usize, bool) {
    while a < b && blank(t[a]) {
        a += 1
    }
    while a < b && blank(t[b - 1]) {
        b -= 1
    }
    while b - a > 2 && matches!(t[a], b'*' | b'_') && t[a] == t[b - 1] {
        (a, b) = (a + 1, b - 1);
    }
    let star = |v: Option<&u8>| v.copied().filter(|b| matches!(b, b'*' | b'_'));
    let Some(c) = a.checked_sub(1).and_then(|i| star(t.get(i))) else {
        return (a, b, false);
    };
    let left = t[..a].iter().rev().take_while(|v| **v == c).count();
    let right = t[b..].iter().take_while(|v| **v == c).count();
    let both = left.min(right);
    let has = if n == 2 { both > 1 } else { both % 2 == 1 };
    (a, b, has)
}
/// Make the selection or the word at the caret bold or italic, or plain again.
pub unsafe fn toggle(d: &Doc, bold: bool) {
    let n = if bold { 2 } else { 1 };
    let (mut a, mut b) = d.range();
    if a == b {
        (a, b) = (d.s(2266, a, 1) as _, d.s(2267, a, 1) as _);
    }
    let lines = get(d.h, 2166, a)..get(d.h, 2166, b) + 1;
    let many = lines.len() > 1;
    let mut add = None;
    let mut select = (a, b);
    d.get(2078);
    // From the end, so that the earlier places stay right.
    for k in lines.rev() {
        let (from, l) = parse(d.h, k, None);
        let end = get(d.h, 2136, k);
        let text = read(d.h, from, end);
        let low = a.max(from) - from;
        let low = if many { low.max(l.body) } else { low };
        let high = b.min(end) - from;
        if many && (low >= high || l.styles.last().is_some_and(|s| *s >= BLOCK)) {
            continue;
        }
        let (x, y, has) = around(&text, low, high.max(low), n);
        let (x, y) = (from + x, from + y);
        if *add.get_or_insert(!has) {
            if has {
                continue;
            }
            let stars = if bold { c"**" } else { c"*" };
            d.s(2003, y, stars.as_ptr() as _);
            d.s(2003, x, stars.as_ptr() as _);
            select = (x + n, y + n);
        } else if has {
            d.s(2645, y, n as _);
            d.s(2645, x - n, n as _);
            select = (x - n, y - n);
        }
    }
    d.get(2079);
    if !many {
        d.s(2160, select.0, select.1 as _);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The text as it looks, with the signs that stand in for symbols.
    fn seen(text: &str, caret: Caret) -> Vec<String> {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut state = FIRST | EMPTY;
        let mut out = vec![];
        for (i, t) in lines.iter().enumerate() {
            let next = lines.get(i + 1).unwrap_or(&"");
            let l = line(t.as_bytes(), next.as_bytes(), state, caret);
            state = l.state;
            assert_eq!(l.styles.len(), t.len());
            let mut s = if l.rule { "____" } else { "" }.to_owned();
            let mut last = 0;
            for (j, c) in t.char_indices() {
                let style = l.styles[j];
                let sign = match style {
                    HIDDEN => "",
                    BULLET => "•",
                    TODO => "☐",
                    DONE => "☑",
                    QUOTE => "┃",
                    _ => {
                        s.push(c);
                        last = style;
                        continue;
                    }
                };
                if style != last {
                    s += sign
                }
                last = style
            }
            out.push(s)
        }
        out
    }
    fn one(text: &str) -> String {
        seen(text, None).join("\n")
    }
    fn style_of(text: &str, part: &str) -> u8 {
        let l = line(text.as_bytes(), b"", EMPTY, None);
        l.styles[text.find(part).unwrap()]
    }
    #[test]
    fn hides_symbols() {
        for (text, want) in [
            ("# Title", "Title"),
            ("### Title ###", "Title"),
            ("# C#", "C#"),
            ("#hash", "#hash"),
            ("a **b** *c* __d__ _e_ ~~f~~ `g`", "a b c d e f g"),
            ("***both***", "both"),
            ("**a *b* c**", "a b c"),
            ("snake_case_name 2 * 3 * 4", "snake_case_name 2 * 3 * 4"),
            ("**open and *more", "**open and *more"),
            ("** a **", "** a **"),
            (r"\*no\* `\*`", r"*no* \*"),
            ("``a ` b``", "a ` b"),
            ("`*a*` *b*", "*a* b"),
            ("[a *b*](http://x.y/(z)) c", "a b c"),
            ("![cat](a.png) [x][1]", "cat x"),
            ("![](a.png) []() [x]", "![](a.png) []() [x]"),
            ("<https://a.b> <b>c</b>", "https://a.b <b>c</b>"),
            ("- a\n  - [ ] b\n  - [x] c", "• a\n  • ☐ b\n  • ☑ c"),
            ("> a\n> > - b", "┃ a\n┃ ┃ • b"),
            ("a\n\n---\n* * *", "a\n\n____\n____"),
            ("日本 **語** é", "日本 語 é"),
            ("~a~ ~~", "~a~ ~~"),
        ] {
            assert_eq!(one(text), want, "{text}");
        }
    }
    #[test]
    fn leaves_code_and_tables() {
        for text in [
            "```md\n**a**\n\n# b\n```",
            "~~~\n```\n*a*\n~~~",
            "text\n\n    *code*\n    # b",
            "| *a* | b |\n|---|---|\n| `c` | **d** |",
            "---\ntitle: *a*\n---",
        ] {
            assert_eq!(one(text), text);
        }
        assert_eq!(one("```\n*a*\n```\n*a*"), "```\n*a*\n```\na");
        assert_eq!(one("> ```\n> *a*\n*b*"), "┃ ```\n┃ *a*\nb");
        // Indented text in a list isn't code.
        assert_eq!(one("- a\n\n    *b*"), "• a\n\n    b");
    }
    #[test]
    fn shows_symbols_at_the_caret() {
        let text = "a **b** and *c*";
        assert_eq!(seen(text, Some((4, 4)))[0], "a **b** and c");
        assert_eq!(seen(text, Some((9, 9)))[0], "a b and c");
        assert_eq!(seen(text, Some((0, 15)))[0], text);
        assert_eq!(seen("# Title", Some((2, 2)))[0], "# Title");
        assert_eq!(seen("# Title", Some((5, 5)))[0], "Title");
    }
    #[test]
    fn styles_add_up() {
        assert_eq!(style_of("***a***", "a"), BOLD | SLANT);
        assert_eq!(style_of("**[a](b)**", "a"), BOLD | LINK);
        assert_eq!(style_of("## a *b*", "a"), HEADING + 4);
        assert_eq!(style_of("## a *b*", "b"), HEADING + 5);
        assert_eq!(style_of("## a [b](c)", "b"), HEADING + 6);
        assert_eq!(style_of("x `a`", "a"), CODE);
        let l = line(b"Title", b"=====", EMPTY, None);
        assert_eq!(l.styles, [HEADING; 5]);
        let l = line(b"~~ab~~ c", b"", EMPTY, None);
        assert_eq!(l.crossed, [2..4]);
    }
    #[test]
    fn finds_links() {
        let links = |t: &str| {
            let l = line(t.as_bytes(), b"", EMPTY, None);
            let v = l.links.into_iter().map(|l| l.1);
            v.collect::<Vec<_>>()
        };
        assert_eq!(links("[a](b.md \"title\") [c](<d e>)"), ["b.md", "d e"]);
        assert_eq!(
            links("(see https://a.b/c_d_(e).) www.x.y, <me@x.y>"),
            ["https://a.b/c_d_(e)", "https://www.x.y", "mailto:me@x.y"]
        );
        assert!(links("`https://a.b`").is_empty());
        assert!(web("HTTPS://a.b"));
        for bad in [
            "file:///c:/a.exe",
            "a.exe",
            "ms-settings:",
            "https://a b",
            "é",
        ] {
            assert!(!web(bad), "{bad}");
        }
    }
    #[test]
    fn finds_the_stars_around() {
        let t = b"a **b** *c* ***d*** _e_";
        assert_eq!(around(t, 4, 5, 2), (4, 5, true));
        assert_eq!(around(t, 2, 7, 2), (4, 5, true));
        assert_eq!(around(t, 4, 5, 1), (4, 5, false));
        assert_eq!(around(t, 9, 10, 1), (9, 10, true));
        assert_eq!(around(t, 15, 16, 1), (15, 16, true));
        assert_eq!(around(t, 15, 16, 2), (15, 16, true));
        assert_eq!(around(t, 21, 22, 1), (21, 22, true));
        assert_eq!(around(b" a ", 0, 3, 1), (1, 2, false));
        assert_eq!(around(b"", 0, 0, 2), (0, 0, false));
    }
    #[test]
    fn any_text_is_safe() {
        // Symbols in every order, with a caret in every place.
        let parts = b"*_~`[]()<>!\\#-+|: \t1.>ax\xc3\xa9h";
        let mut seed = 7u32;
        for round in 0..30000 {
            let mut next = || {
                seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                (seed >> 16) as usize
            };
            let mut text = || -> Vec<u8> {
                let n = next() % 24;
                (0..n).map(|_| parts[next() % parts.len()]).collect()
            };
            let (a, b) = (text(), text());
            let state = (round as u32).wrapping_mul(2654435761) >> 15;
            let at = round % (a.len() + 1);
            let l = line(&a, &b, state, Some((at, at)));
            assert_eq!(l.styles.len(), a.len());
            assert!(l.body <= a.len());
        }
        let start = std::time::Instant::now();
        for c in ["*", "[", "`", "<", "*a", "a](", "[a](", "**a "] {
            line(c.repeat(LONGEST / c.len()).as_bytes(), b"", EMPTY, None);
        }
        assert!(start.elapsed().as_secs() < 5);
    }
}
