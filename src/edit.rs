//! Text commands: line operations, comments, marks, completion and typing aids.
use super::*;
use find::{Finder, Query};
use lang::{Lang, Role};
use pattern::{Found, Room, Template};
use prefs::note;
use scan::Needle;
use std::collections::{BTreeSet, HashSet};

const SMALL: usize = 8 * 1024 * 1024;
/// The marker for bookmarks, and the bit it has in the markers of a line. Notepad++
/// uses this one too, so plugins leave it alone.
pub const BOOKMARK: usize = 20;
pub const BOOKMARKS: isize = 1 << BOOKMARK;
const MARKED: usize = 8;
/// The part that a search in the selection stays in.
const SCOPE: usize = 11;
/// Everything that the popup found.
const FOUND: usize = 12;
/// More replacements than this are grouped, together with the text between them.
const MANY: usize = 10_000;
const NEAR: usize = 4096;
const PIECE: usize = 1024 * 1024;
const SAME: usize = 9;

/// What the search for the next match came to.
#[derive(Debug, PartialEq)]
pub enum Next {
    None,
    Hit(usize, usize),
    TooLong,
}
/// One text for all matches, or all of their texts and where each ends.
enum With<'a> {
    Same(&'a [u8]),
    Each(&'a [u8], &'a [usize]),
}
impl With<'_> {
    /// How long the texts of the first `n` matches are.
    fn before(&self, n: usize) -> usize {
        match self {
            With::Same(s) => s.len() * n,
            With::Each(_, ends) => n.checked_sub(1).map_or(0, |i| ends[i]),
        }
    }
    fn get(&self, i: usize) -> &[u8] {
        match self {
            With::Same(s) => s,
            With::Each(all, _) => &all[self.before(i)..self.before(i + 1)],
        }
    }
}
fn split_lines(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            out.push(&s[start..i]);
            if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                i += 1
            }
            start = i + 1;
        }
        i += 1
    }
    out.push(&s[start..]);
    out
}
fn number(s: &str) -> Option<f64> {
    let s = s.trim_start();
    let end = s
        .char_indices()
        .take_while(|&(i, c)| c.is_ascii_digit() || c == '.' || i == 0 && (c == '-' || c == '+'))
        .last()?
        .0;
    s[..=end].trim_end_matches('.').parse().ok()
}
fn to_tabs(line: &str, tab: usize) -> String {
    let rest = line.trim_start_matches([' ', '\t']);
    let col = line[..line.len() - rest.len()].chars().fold(0, |c, ch| {
        if ch == '\t' {
            (c / tab + 1) * tab
        } else {
            c + 1
        }
    });
    "\t".repeat(col / tab) + &" ".repeat(col % tab) + rest
}
fn to_spaces(line: &str, tab: usize) -> String {
    let mut out = String::new();
    let mut col = 0;
    for ch in line.chars() {
        if ch == '\t' {
            let n = tab - col % tab;
            out.extend(std::iter::repeat_n(' ', n));
            col += n
        } else {
            out.push(ch);
            col += 1
        }
    }
    out
}
fn line_command(id: usize, lines: &[&str], tab: usize) -> Vec<String> {
    let mut v: Vec<&str> = lines.to_vec();
    match id {
        26 => v.sort(),
        27 => {
            let mut seen = HashSet::new();
            v.retain(|l| seen.insert(*l));
        }
        310 => v.sort_by(|a, b| b.cmp(a)),
        311 => v.sort_by(|a, b| match (number(a), number(b)) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (x, y) => y.is_some().cmp(&x.is_some()),
        }),
        312 => v.reverse(),
        313 => v = v.iter().map(|l| l.trim_end()).collect(),
        314 => v = v.iter().map(|l| l.trim_start()).collect(),
        315 => v.retain(|l| !l.trim().is_empty()),
        316 => return v.iter().map(|l| to_spaces(l, tab)).collect(),
        317 => return v.iter().map(|l| to_tabs(l, tab)).collect(),
        318 => {
            let mut out = v[0].trim_end().to_owned();
            for l in &v[1..] {
                let l = l.trim();
                if !l.is_empty() {
                    if !out.is_empty() {
                        out.push(' ')
                    }
                    out += l
                }
            }
            return vec![out];
        }
        _ => {}
    }
    v.into_iter().map(str::to_owned).collect()
}
fn toggle_lines(lines: &[&str], token: &str) -> Vec<String> {
    let body = |l: &str| l.len() - l.trim_start().len();
    let full = || lines.iter().filter(|l| !l.trim().is_empty());
    let on = full().count() > 0 && full().all(|l| l.trim_start().starts_with(token));
    let depth = full().map(|l| body(l)).min().unwrap_or(0);
    lines
        .iter()
        .map(|l| {
            if l.trim().is_empty() {
                l.to_string()
            } else if on {
                let i = body(l);
                let rest = &l[i + token.len()..];
                format!("{}{}", &l[..i], rest.strip_prefix(' ').unwrap_or(rest))
            } else {
                format!("{}{token} {}", &l[..depth], &l[depth..])
            }
        })
        .collect()
}
fn title_case(s: &str) -> String {
    let mut start = true;
    s.chars()
        .flat_map(|c| {
            let v: Vec<char> = if start {
                c.to_uppercase().collect()
            } else {
                c.to_lowercase().collect()
            };
            start = !(c.is_alphanumeric() || c == '\'' || c == '_');
            v
        })
        .collect()
}
fn swap_case(s: &str) -> String {
    s.chars()
        .flat_map(|c| -> Vec<char> {
            if c.is_uppercase() {
                c.to_lowercase().collect()
            } else {
                c.to_uppercase().collect()
            }
        })
        .collect()
}
/// Does this text indent with spaces? None when it hardly indents at all.
pub fn indent_style(text: &[u8]) -> Option<bool> {
    let (mut tabs, mut spaces) = (0, 0);
    for line in text.split(|&b| b == b'\n') {
        if line.starts_with(b"\t") {
            tabs += 1
        } else if line.starts_with(b"  ") {
            spaces += 1
        }
    }
    (tabs != spaces).then_some(spaces > tabs)
}
fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}
impl Doc {
    pub unsafe fn slice(&self, a: usize, b: usize) -> Vec<u8> {
        if b <= a {
            return vec![];
        }
        let p = self.s(2643, a, (b - a) as _) as *const u8;
        if p.is_null() {
            return vec![];
        }
        std::slice::from_raw_parts(p, b - a).to_vec()
    }
    pub unsafe fn range(&self) -> (usize, usize) {
        (self.get(2143), self.get(2145))
    }
    pub unsafe fn put(&self, a: usize, b: usize, s: &str) {
        self.put_bytes(a, b, s.as_bytes())
    }
    unsafe fn put_bytes(&self, a: usize, b: usize, s: &[u8]) {
        self.s(2686, a, b as _);
        self.s(2194, s.len(), s.as_ptr() as _);
    }
    pub unsafe fn fixed(&self) -> bool {
        if self.page.is_some() || self.get(2140) != 0 {
            note("This document is read-only");
            return true;
        }
        false
    }
    /// Rewrite whole lines: the selected ones, or every line when `all` is set
    /// and nothing is selected.
    unsafe fn lines(&self, all: bool, f: impl FnOnce(&[&str]) -> Vec<String>) {
        if self.fixed() {
            return;
        }
        let (a, b) = self.range();
        let mut l1 = self.s(2166, a, 0);
        let mut l2 = self.s(2166, b, 0);
        let whole = all && a == b;
        if whole {
            l1 = 0;
            l2 = self.get(2154) as isize - 1;
        } else if l2 > l1 && self.s(2167, l2 as _, 0) as usize == b {
            l2 -= 1;
        }
        let start = self.s(2167, l1 as _, 0) as usize;
        let mut end = self.s(2136, l2 as _, 0) as usize;
        // Leave a final line break in place instead of sorting an empty line.
        if whole && l2 > 0 && self.s(2167, l2 as _, 0) as usize == end {
            end = self.s(2136, l2 as usize - 1, 0) as usize;
        }
        let bytes = self.slice(start, end);
        let Ok(text) = std::str::from_utf8(&bytes) else {
            note("This only works with valid UTF-8 text");
            return;
        };
        let eol = ["\r\n", "\r", "\n"][self.get(2030).min(2)];
        let out = f(&split_lines(text)).join(eol);
        if out == text {
            return;
        }
        self.put(start, end, &out);
        if a != b {
            self.s(2160, start, (start + out.len()) as _);
        }
    }
    pub unsafe fn word(&self) -> Option<(usize, usize)> {
        let (a, b) = self.range();
        if a != b {
            return Some((a, b));
        }
        let x = self.s(2266, a, 1) as usize;
        let y = self.s(2267, a, 1) as usize;
        (x < y).then_some((x, y))
    }
    /// Visit the matches between two positions until `f` returns false. `f` must not
    /// change the text. False if a pattern took too long.
    pub unsafe fn each(
        &self,
        q: &Finder,
        from: usize,
        to: usize,
        f: &mut dyn FnMut(Found) -> bool,
    ) -> bool {
        if let Some((text, flags)) = q.plain() {
            self.matches(text, flags, from, to, |a, b| f(Found::new(a, b, "")));
            return true;
        }
        let mut room = Room::default();
        let len = self.get(2006);
        let to = to.min(len);
        // An empty match at the start of the line after this part isn't in it.
        let next_line = to > from && self.line_start(to) == to;
        let mut at = if q.across() { 0 } else { self.line_start(from) };
        let mut go = true;
        while at < to && go {
            // Whole lines, about as many as fit in one piece.
            let mut end = len;
            if !q.across() {
                let line = self.s(2166, (at + PIECE).min(to), 0) as usize;
                let next = self.s(2167, line + 1, 0);
                if next > 0 {
                    end = next as usize
                }
            }
            let bytes = self.view_of(at, end);
            let mut visit = |text: &str, start: usize| {
                q.each(text, from.saturating_sub(start), &mut room, &mut |m| {
                    let m = m.moved(start);
                    let outside = m.b > to || next_line && m.a == to;
                    go = m.a <= to && (outside || f(m));
                    go
                });
            };
            match std::str::from_utf8(bytes) {
                Ok(text) => visit(text, at),
                Err(_) => {
                    let mut start = at;
                    for part in bytes.utf8_chunks() {
                        if start + part.valid().len() >= from {
                            visit(part.valid(), start)
                        }
                        start += part.valid().len() + part.invalid().len();
                    }
                }
            }
            if room.gave_up {
                return false;
            }
            at = end;
        }
        true
    }
    /// The first match from `from` to `to`, or the last one when it goes back. An empty
    /// match at `seen` was found before.
    pub unsafe fn next(
        &self,
        q: &Finder,
        from: usize,
        to: usize,
        back: bool,
        seen: Option<usize>,
    ) -> Next {
        let mut hit = None;
        let (mut low, mut high) = if back { (to, from) } else { (from, to) };
        loop {
            if back && !q.across() {
                low = self.line_start(high.saturating_sub(PIECE)).max(to)
            }
            let done = self.each(q, low, high, &mut |m| {
                if m.a == m.b && Some(m.a) == seen {
                    return true;
                }
                hit = Some((m.a, m.b));
                back
            });
            if !done {
                return Next::TooLong;
            }
            if hit.is_some() || !back || low == to {
                return hit.map_or(Next::None, |(a, b)| Next::Hit(a, b));
            }
            high = low;
        }
    }
    unsafe fn line_start(&self, at: usize) -> usize {
        self.s(2167, self.s(2166, at, 0) as usize, 0) as usize
    }
    /// The text between two positions, until something changes it.
    unsafe fn view_of(&self, a: usize, b: usize) -> &[u8] {
        let p = self.s(2643, a, (b - a) as _) as *const u8;
        if p.is_null() || a >= b {
            return &[];
        }
        std::slice::from_raw_parts(p, b - a)
    }
    /// The parts that a search in the selection stays in.
    pub unsafe fn scope(&self) -> Vec<(usize, usize)> {
        let len = self.get(2006);
        let (mut out, mut at) = (vec![], 0);
        while at < len {
            let end = (self.s(2509, SCOPE, at as _).max(0) as usize).min(len);
            if self.s(2507, SCOPE, at as _) != 0 {
                out.push((at, end.max(at + 1)))
            }
            if end <= at {
                break;
            }
            at = end
        }
        out
    }
    pub unsafe fn set_scope(&self, parts: &[(usize, usize)]) {
        self.s(2500, SCOPE, 0);
        self.s(2505, 0, self.get(2006) as _);
        for &(a, b) in parts {
            self.s(2504, a, (b - a) as _);
        }
    }
    /// The line break that this text has.
    pub unsafe fn line_end(&self) -> &'static str {
        ["\r\n", "\r", "\n"][self.get(2030).min(2)]
    }
    /// The new text for the match at these positions. None if there isn't one.
    pub unsafe fn new_text(
        &self,
        q: &Finder,
        with: &Template,
        at: (usize, usize),
    ) -> Option<String> {
        let (a, b) = at;
        let mut out = None;
        // A line break after it can be part of what the pattern looks at.
        self.each(q, a, self.get(2006), &mut |m| {
            if (m.a, m.b) == (a, b) {
                let mut s = String::new();
                self.write(with, m, &mut s);
                out = Some(s);
            }
            false
        });
        out
    }
    unsafe fn write(&self, with: &Template, m: Found, out: &mut String) {
        // The plain search doesn't come with the text it found.
        let old = self.view_of(m.a, m.b);
        match std::str::from_utf8(old) {
            Ok(old) if with.capitals && m.is_plain() => {
                with.write(&Found::new(m.a, m.b, old), self.line_end(), out)
            }
            _ => with.write(&m, self.line_end(), out),
        }
    }
    /// Visit matches of `q` between two positions until `f` returns false. `f` must
    /// not change the text.
    pub unsafe fn matches(
        &self,
        q: &[u8],
        flags: usize,
        from: usize,
        to: usize,
        mut f: impl FnMut(usize, usize) -> bool,
    ) {
        let needle = if flags & !6 == 0 {
            Needle::new(q, flags & 4 != 0, flags & 2 != 0)
        } else {
            None
        };
        let Some(needle) = needle else {
            self.engine_matches(q, flags, from, to, f);
            return;
        };
        let len = self.get(2006);
        let to = to.min(len);
        // Start of the line at `p`, and of the one after it.
        let line = |p: usize| {
            let l = self.s(2166, p, 0);
            let next = self.s(2167, l as usize + 1, 0);
            let next = if next < 0 { len } else { next as usize };
            (self.s(2167, l as _, 0) as usize, next)
        };
        // Lines that are only partly in range, and the one where the editor's buffer
        // is split in two, are left to the editor.
        let mut cuts = vec![];
        for p in [from, to, self.get(2644)] {
            let (a, b) = line(p);
            if p != a && p != len && p >= from && p <= to {
                cuts.push((a.max(from), b.min(to)));
            } else if p > from && p < to {
                cuts.push((p, p));
            }
        }
        cuts.push((to, to));
        cuts.sort_unstable();
        let mut at = from;
        let go = std::cell::Cell::new(true);
        let f = std::cell::RefCell::new(&mut f);
        let visit = |a: usize, b: usize| {
            go.set((*f.borrow_mut())(a, b));
            go.get()
        };
        for (a, b) in cuts {
            if a > at {
                let p = self.s(2643, at, (a - at) as _) as *const u8;
                if p.is_null() {
                    return;
                }
                let base = at;
                needle.each(
                    std::slice::from_raw_parts(p, a - at),
                    |x| visit(base + x, base + x + needle.len()),
                    |x, y| {
                        self.engine_matches(q, flags, base + x, base + y, visit);
                        go.get()
                    },
                );
            }
            if go.get() && b > a.max(at) {
                self.engine_matches(q, flags, a.max(at), b, visit);
            }
            if !go.get() {
                return;
            }
            at = at.max(b);
        }
    }
    /// The same with the editor's own search, which knows every kind.
    unsafe fn engine_matches(
        &self,
        q: &[u8],
        flags: usize,
        from: usize,
        to: usize,
        mut f: impl FnMut(usize, usize) -> bool,
    ) {
        self.s(2198, flags, 0);
        let mut pos = from;
        while pos < to {
            self.s(2686, pos, to as _);
            let a = self.s(2197, q.len(), q.as_ptr() as _);
            if a < 0 {
                break;
            }
            let b = self.get(2193);
            // The editor's search can go past the end of the range.
            if b <= a as usize || b > to || !f(a as usize, b) {
                break;
            }
            pos = b;
        }
    }
    /// Replace every match in these parts as one step to undo. None if a pattern took
    /// too long, and then nothing changed.
    pub unsafe fn replace_all(
        &self,
        q: &Finder,
        with: &Template,
        parts: &[(usize, usize)],
    ) -> Option<usize> {
        let mut hits = vec![];
        let fixed = with.fixed();
        let (mut text, mut ends) = (String::new(), vec![]);
        for &(from, to) in parts {
            let done = self.each(q, from, to, &mut |m| {
                hits.push((m.a as u32, m.b as u32));
                if fixed.is_none() {
                    self.write(with, m, &mut text);
                    ends.push(text.len());
                }
                true
            });
            if !done {
                return None;
            }
        }
        self.swap(
            &hits,
            match fixed {
                Some(s) => With::Same(s.as_bytes()),
                None => With::Each(text.as_bytes(), &ends),
            },
        );
        Some(hits.len())
    }
    /// Replace all of `hits`, which are in order and don't overlap.
    unsafe fn swap(&self, hits: &[(u32, u32)], with: With) {
        // One at a time keeps everything around them, but the editor does a lot of work
        // for each. When there are very many, rewrite the text around them as well.
        let many = hits.len() > MANY;
        let grow = |n: usize| with.before(n) as isize;
        let length =
            |hits: &[(u32, u32)]| -> usize { hits.iter().map(|h| (h.1 - h.0) as usize).sum() };
        // Positions mostly come in order, so go on from the one before.
        let past = std::cell::Cell::new((0, 0));
        let moved = |p: usize| {
            // Where a position ends up: after the replacement if it was inside of one.
            let n = hits.partition_point(|h| (h.0 as usize) < p);
            let (from, gone) = if past.get().0 <= n {
                past.get()
            } else {
                (0, 0)
            };
            let gone = gone + length(&hits[from..n]);
            past.set((n, gone));
            let inside = n > 0 && hits[n - 1].1 as usize > p;
            let p = if inside { hits[n - 1].1 as usize } else { p };
            (p as isize - gone as isize + grow(n)) as usize
        };
        let scope: Vec<_> = self
            .scope()
            .iter()
            .map(|s| (moved(s.0), moved(s.1)))
            .collect();
        let keep = many.then(|| {
            let marks = self.bookmarks().into_iter();
            let marks: Vec<_> = marks.map(|l| moved(self.get_at(2167, l))).collect();
            let (anchor, caret) = (moved(self.get(2009)), moved(self.get(2008)));
            (anchor, caret, self.get(2152), marks)
        });
        self.get(2078);
        let mut out = vec![];
        let mut shift = 0isize;
        let mut i = 0;
        while i < hits.len() {
            let (a, mut b) = (hits[i].0 as usize, hits[i].1 as usize);
            let mut j = i + 1;
            while many && j < hits.len() && hits[j].0 as usize - b < NEAR && b - a < PIECE {
                b = hits[j].1 as usize;
                j += 1;
            }
            let at = |p: usize| (p as isize + shift) as usize;
            if j == i + 1 {
                self.put_bytes(at(a), at(b), with.get(i));
            } else {
                out.clear();
                let old = self.view_of(at(a), at(b));
                let mut from = 0;
                for (h, k) in hits[i..j].iter().zip(i..) {
                    out.extend_from_slice(&old[from..h.0 as usize - a]);
                    out.extend_from_slice(with.get(k));
                    from = h.1 as usize - a;
                }
                self.put_bytes(at(a), at(b), &out);
            }
            shift += grow(j) - grow(i) - length(&hits[i..j]) as isize;
            i = j;
        }
        if let Some((anchor, caret, top, marks)) = keep {
            self.s(2045, BOOKMARK, 0);
            for p in marks {
                self.s(2043, self.get_at(2166, p), BOOKMARK as _);
            }
            self.s(2026, anchor, 0);
            self.s(2141, caret, 0);
            self.s(2613, top, 0);
        }
        if !scope.is_empty() {
            self.set_scope(&scope);
        }
        self.get(2079);
    }
    /// Replace one match. `keep` leaves the new text in the part being searched.
    pub unsafe fn replace_in(&self, a: usize, b: usize, new: &str, keep: bool) {
        self.put(a, b, new);
        if keep {
            self.s(2500, SCOPE, 0);
            self.s(2504, a, new.len() as _);
        }
    }
    unsafe fn get_at(&self, m: u32, a: usize) -> usize {
        self.s(m, a, 0) as usize
    }
    pub unsafe fn bookmarks(&self) -> Vec<usize> {
        let mut out = vec![];
        let mut line = self.s(2047, 0, BOOKMARKS);
        while line >= 0 {
            out.push(line as usize);
            line = self.s(2047, line as usize + 1, BOOKMARKS);
        }
        out
    }
    /// Give every line the same ending: 0 for CR LF, 1 for CR and 2 for LF.
    pub unsafe fn line_ends(&self, kind: usize) {
        let with: &[u8] = [&b"\r\n"[..], b"\r", b"\n"][kind.min(2)];
        let mut hits = vec![];
        if self.get(2154) > MANY && self.get(2140) == 0 {
            let len = self.get(2006);
            let p = self.s(2643, 0, len as _) as *const u8;
            let text = std::slice::from_raw_parts(p, len);
            let mut i = 0;
            while let Some(n) = scan::line_end(&text[i..]) {
                let a = i + n;
                i = a + 1 + text[a..].starts_with(b"\r\n") as usize;
                if text[a..i] != *with {
                    hits.push((a as u32, i as u32));
                }
            }
        }
        if hits.len() > MANY {
            self.swap(&hits, With::Same(with))
        } else {
            self.s(2029, kind, 0);
        }
    }
    /// Capitals or small letters for a large plain selection. Returns false to leave
    /// it to the editor.
    pub unsafe fn change_case(&self, up: bool) -> bool {
        let (a, b) = self.range();
        if b - a < PIECE || self.get(2570) != 1 || self.get(2140) != 0 {
            return false;
        }
        let mut text = self.slice(a, b);
        if scan::ascii(&text) < text.len() {
            return false;
        }
        let other = |c: &u8| {
            if up {
                c.is_ascii_lowercase()
            } else {
                c.is_ascii_uppercase()
            }
        };
        let Some(first) = text.iter().position(other) else {
            return true;
        };
        let last = text.iter().rposition(other).unwrap() + 1;
        if up {
            text.make_ascii_uppercase()
        } else {
            text.make_ascii_lowercase()
        }
        let (anchor, caret, top) = (self.get(2009), self.get(2008), self.get(2152));
        self.put_bytes(a + first, a + last, &text[first..last]);
        self.s(2026, anchor, 0);
        self.s(2141, caret, 0);
        self.s(2613, top, 0);
        true
    }
    /// The lines on the screen, as far as they are worth searching.
    unsafe fn in_view(&self) -> (usize, usize) {
        let top = self.get(2152);
        let first = self.get_at(2221, top);
        let last = self.get_at(2221, top + self.get(2370) + 1);
        let from = self.s(2167, first, 0).max(0) as usize;
        let to = self.s(2136, last, 0).max(0) as usize;
        (from, to.min(from + 256 * 1024))
    }
    /// Colour what the popup found on the screen, or nothing.
    pub unsafe fn light_up(&self, q: Option<&Finder>) {
        self.s(2500, FOUND, 0);
        self.s(2505, 0, self.get(2006) as _);
        let Some(q) = q else { return };
        let (from, to) = self.in_view();
        let (a, b) = self.range();
        let scope = self.scope();
        self.each(q, from, to, &mut |m| {
            let inside = scope.is_empty() || scope.iter().any(|s| s.0 <= m.a && m.b <= s.1);
            // The selection has its own colour.
            if inside && (m.a, m.b) != (a, b) {
                self.s(2500, FOUND, 0);
                self.s(2504, m.a, (m.b - m.a) as _);
            }
            true
        });
    }
    /// Light up the matching brace and, if wanted, other copies of the selected word.
    pub unsafe fn highlight(&self, copies: bool) {
        let len = self.get(2006);
        let caret = self.get(2008);
        links::update(self.h);
        let mut brace = None;
        if len < SMALL {
            for p in [caret.wrapping_sub(1), caret] {
                if p < len && b"()[]{}".contains(&(self.s(2007, p, 0) as u8)) {
                    brace = Some(p);
                    break;
                }
            }
        }
        match brace {
            Some(p) => {
                let other = self.s(2353, p, 0);
                if other < 0 {
                    self.s(2352, p, 0);
                } else {
                    self.s(2351, p, other);
                }
            }
            None => {
                self.s(2351, usize::MAX, -1);
            }
        }
        self.s(2500, SAME, 0);
        self.s(2505, 0, len as _);
        let (a, b) = self.range();
        if !copies || b <= a || b - a > 200 || self.get(2570) != 1 {
            return;
        }
        let text = self.slice(a, b);
        if !text.iter().all(|&c| is_word(c)) || self.word_edges(a, b) != (a, b) {
            return;
        }
        // Match case and whole word, like a double-click in Notepad++.
        let (from, to) = self.in_view();
        self.matches(&text, 6, from, to, |x, y| {
            if x != a {
                self.s(2504, x, (y - x) as _);
            }
            true
        });
    }
    unsafe fn word_edges(&self, a: usize, b: usize) -> (usize, usize) {
        (self.s(2266, a, 1) as _, self.s(2267, b, 1) as _)
    }
}
pub unsafe fn indicators(d: &Doc, dark: bool) {
    let c = chrome::colors(dark);
    for (i, color, alpha) in [
        (MARKED, if dark { 0xe0a53a } else { 0xf2b632 }, 90),
        (SAME, c.accent, 55),
        (FOUND, if dark { 0xe0a53a } else { 0xf2a900 }, 55),
        (SCOPE, c.accent, 24),
    ] {
        d.s(2080, i, 7);
        d.s(2082, i, rgb(color) as _);
        d.s(2523, i, alpha);
        d.s(2558, i, if i == SCOPE { 0 } else { 120 });
        d.s(2510, i, 1);
    }
    links::look(d, dark);
}
impl App {
    pub unsafe fn edit_command(&mut self, id: usize) {
        let d = self.d();
        let (a, b) = d.range();
        match id {
            26 | 27 | 310..=317 => {
                let tab = d.get(2121).max(1);
                d.lines(true, |v| line_command(id, v, tab))
            }
            318 => {
                if d.s(2166, a, 0) == d.s(2166, b, 0) {
                    // With no selection, pull up the next line.
                    let next = d.s(2166, b, 0) + 1;
                    if next as usize >= d.get(2154) {
                        return;
                    }
                    d.s(2160, a, d.s(2136, next as _, 0));
                }
                d.lines(false, |v| line_command(id, v, 1));
                let end = d.get(2145);
                d.s(2025, end, 0);
            }
            319 | 320 => {
                if a == b || d.fixed() {
                    return;
                }
                if let Ok(s) = std::str::from_utf8(&d.slice(a, b)) {
                    let s = if id == 319 {
                        title_case(s)
                    } else {
                        swap_case(s)
                    };
                    d.put(a, b, &s);
                    d.s(2160, a, (a + s.len()) as _);
                }
            }
            321 | 322 => {
                let rows = d.bookmarks();
                if rows.is_empty() {
                    note("No bookmarked lines");
                } else if id == 321 {
                    let mut out = vec![];
                    for &l in &rows {
                        let end = d.s(2167, l + 1, 0);
                        let end = if end < 0 { d.get(2006) } else { end as usize };
                        out.extend(d.slice(d.s(2167, l, 0) as _, end));
                    }
                    d.s(2420, out.len(), out.as_ptr() as _);
                    note(format!("Copied {} bookmarked lines", rows.len()));
                } else if !d.fixed() {
                    d.get(2078);
                    for &l in rows.iter().rev() {
                        d.s(2044, l, BOOKMARK as _);
                        let start = d.s(2167, l, 0) as usize;
                        let (start, end) = if l + 1 < d.get(2154) {
                            (start, d.s(2167, l + 1, 0) as usize)
                        } else if l > 0 {
                            (d.s(2136, l - 1, 0) as usize, d.get(2006))
                        } else {
                            (0, d.get(2006))
                        };
                        d.s(2645, start, (end - start) as _);
                    }
                    d.get(2079);
                    note(format!("Removed {} bookmarked lines", rows.len()));
                }
            }
            323 => {
                d.s(2045, BOOKMARK, 0);
            }
            324 => {
                let line = d.s(2166, d.get(2008), 0);
                let mut l = if line > 0 {
                    d.s(2048, line as usize - 1, BOOKMARKS)
                } else {
                    -1
                };
                if l < 0 {
                    l = d.s(2048, d.get(2154), BOOKMARKS)
                }
                if l >= 0 {
                    d.s(2024, l as _, 0);
                }
            }
            325 if !d.lang.line.is_empty() => {
                let token = d.lang.line;
                d.lines(false, |v| toggle_lines(v, token))
            }
            325 | 326 => self.block_comment(),
            327 => {
                let mut t = zeroed();
                GetLocalTime(&mut t);
                let s = format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}\0",
                    t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute
                );
                d.s(2170, 0, s.as_ptr() as _);
            }
            328..=330 => {
                let Some(p) = &d.path else { return };
                let s = match id {
                    328 => p.as_os_str(),
                    329 => p.file_name().unwrap_or_default(),
                    _ => p.parent().map_or(p.as_os_str(), |p| p.as_os_str()),
                }
                .to_string_lossy();
                d.s(2420, s.len(), s.as_ptr() as _);
                note(locale::fill("Copied  {s}", &[&s]));
            }
            331..=333 => {
                d.s(2500, MARKED, 0);
                if id != 333 {
                    d.s(2505, 0, d.get(2006) as _);
                }
                if id == 332 {
                    return;
                }
                // What the popup looks for, or the word at the caret.
                let mut q = self.searched();
                if let (None, Some((a, b))) = (&q, d.word()) {
                    let query = Query {
                        find: String::from_utf8_lossy(&d.slice(a, b)).into(),
                        case: true,
                        ..Default::default()
                    };
                    q = Finder::new(&query).ok();
                }
                let Some(q) = q else { return };
                let mut n = 0;
                // Calling the editor directly is quicker than sending a message to it.
                type Call = unsafe extern "C" fn(isize, u32, usize, isize) -> isize;
                let call: Option<Call> = transmute(d.s(2184, 0, 0));
                let (Some(call), editor) = (call, d.s(2185, 0, 0)) else {
                    return;
                };
                for (from, to) in self.parts() {
                    d.each(&q, from, to, &mut |m| {
                        if id == 331 {
                            call(editor, 2504, m.a, (m.b - m.a) as _);
                        }
                        n += 1;
                        true
                    });
                }
                let verb = if id == 331 { " marked" } else { "" };
                note(plural(n, "match") + verb);
            }
            334 | 335 => {
                let caret = d.get(2008);
                for p in [caret, caret.wrapping_sub(1)] {
                    let other = if p < d.get(2006) { d.s(2353, p, 0) } else { -1 };
                    if other >= 0 {
                        let other = other as usize;
                        if id == 334 {
                            d.s(2025, other, 0);
                        } else {
                            d.s(2160, p.min(other), (p.max(other) + 1) as _);
                        }
                        return;
                    }
                }
                note("The caret is not next to a matching bracket");
            }
            336 | 337 => self.find_word(id == 337),
            338 => {
                d.get(2690);
                d.s(2198, 4, 0);
                d.get(2688);
            }
            339 => self.summary(),
            340..=343 => self.hash(id - 340),
            344 => {
                if d.page.is_none() {
                    d.s(2171, (d.get(2140) == 0) as _, 0);
                }
            }
            347 => complete(d.h, d.lang, 1),
            _ => {}
        }
    }
    unsafe fn block_comment(&self) {
        let d = self.d();
        let (open, close) = d.lang.block;
        if open.is_empty() {
            note(format!("{} has no block comments", d.lang.name));
            return;
        }
        if d.fixed() {
            return;
        }
        let (mut a, mut b) = d.range();
        if a == b {
            let line = d.s(2166, a, 0) as usize;
            a = d.s(2128, line, 0) as _;
            b = d.s(2136, line, 0) as _;
        }
        let bytes = d.slice(a, b);
        let Ok(s) = std::str::from_utf8(&bytes) else {
            return;
        };
        let out = match s
            .trim()
            .strip_prefix(open)
            .and_then(|v| v.strip_suffix(close))
        {
            Some(v) => v.trim_matches(' ').to_owned(),
            None => format!("{open} {s} {close}"),
        };
        d.put(a, b, &out);
        d.s(2160, a, (a + out.len()) as _);
    }
    unsafe fn summary(&self) {
        let d = self.d();
        let count = |a, b| {
            let v = d.slice(a, b);
            let s = String::from_utf8_lossy(&v);
            (s.chars().count(), s.split_whitespace().count())
        };
        let len = d.get(2006);
        let mut rows = vec![("Lines", group(d.get(2154)))];
        if len <= 64 * 1024 * 1024 {
            let (chars, words) = count(0, len);
            rows.push(("Words", group(words)));
            rows.push(("Characters", group(chars)));
        }
        rows.push(("Bytes", group(len)));
        let (a, b) = d.range();
        if a != b && b - a <= 64 * 1024 * 1024 {
            let (chars, words) = count(a, b);
            rows.push(("Selected words", group(words)));
            rows.push(("Selected characters", group(chars)));
        }
        let path = d.path.as_ref().map(|p| p.display().to_string());
        let name = d.name();
        sheet::facts(
            self.h,
            name.trim_start_matches("● "),
            &path.unwrap_or_default(),
            &rows,
        );
    }
    /// Hash the selection, the saved file, or unsaved text, in that order.
    unsafe fn hash(&self, kind: usize) {
        let d = self.d();
        let (a, b) = d.range();
        let (data, what) = if a != b {
            (d.slice(a, b), "selection")
        } else if let (Some(p), false) = (&d.path, d.dirty()) {
            match std::fs::read(p) {
                Ok(v) => (v, "file"),
                Err(e) => return note(e.to_string()),
            }
        } else {
            (d.slice(0, d.get(2006)), "text")
        };
        let name = ["MD5", "SHA-1", "SHA-256", "SHA-512"][kind];
        match digest(kind, &data) {
            Some(s) => {
                d.s(2420, s.len(), s.as_ptr() as _);
                note(locale::fill(
                    "Copied {name} of {what}:  {s}",
                    &[name, locale::word(what), &s],
                ));
            }
            None => note(format!("{name} is unavailable")),
        }
    }
}
pub fn digest(kind: usize, data: &[u8]) -> Option<String> {
    use windows_sys::Win32::Security::Cryptography::*;
    let (alg, n) = [
        (BCRYPT_MD5_ALG_HANDLE, 16),
        (BCRYPT_SHA1_ALG_HANDLE, 20),
        (BCRYPT_SHA256_ALG_HANDLE, 32),
        (BCRYPT_SHA512_ALG_HANDLE, 64),
    ][kind];
    let mut out = [0u8; 64];
    let len = u32::try_from(data.len()).ok()?;
    let ok = unsafe { late::BCryptHash(alg, null(), 0, data.as_ptr(), len, out.as_mut_ptr(), n) };
    (ok == 0).then(|| {
        out[..n as usize]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    })
}
/// Offer words that start like the one being typed.
pub unsafe fn complete(h: HWND, lang: &Lang, least: usize) {
    let s = |m, a, b| send(h, m, a, b);
    let pos = s(2008, 0, 0) as usize;
    let start = s(2266, pos, 1) as usize;
    if pos - start < least || s(2102, 0, 0) != 0 || s(2570, 0, 0) != 1 {
        return;
    }
    let read = |a: usize, b: usize| -> &[u8] {
        let p = if b > a { s(2643, a, (b - a) as _) } else { 0 };
        if p == 0 {
            &[]
        } else {
            std::slice::from_raw_parts(p as *const u8, b - a)
        }
    };
    const REACH: usize = 200 * 1024;
    let stem = read(start, pos).to_vec();
    if stem.first().is_none_or(u8::is_ascii_digit) {
        return;
    }
    let mut found: BTreeSet<Vec<u8>> = BTreeSet::new();
    let len = s(2006, 0, 0) as usize;
    for part in [
        (start.saturating_sub(REACH), start),
        (pos, len.min(pos + REACH)),
    ] {
        for word in read(part.0, part.1).split(|&b| !is_word(b)) {
            if word.len() > stem.len() && word.len() < 80 && word.starts_with(&stem) {
                found.insert(word.to_vec());
            }
        }
    }
    for word in lang.words.iter().flat_map(|w| w.1.split(' ')) {
        if word.len() > stem.len() && word.as_bytes().starts_with(&stem) {
            found.insert(word.into());
        }
    }
    let mut list = found
        .into_iter()
        .filter(|w| std::str::from_utf8(w).is_ok())
        .take(200)
        .collect::<Vec<_>>()
        .join(&b' ');
    if list.is_empty() {
        return;
    }
    list.push(0);
    s(2100, stem.len(), list.as_ptr() as _);
}
/// Auto-indent, bracket pairs and completion, run as each character arrives.
pub unsafe fn typed(h: HWND, ch: u32) {
    let (p, lang) = UI.with(|u| {
        let u = u.borrow();
        (u.prefs.clone(), u.lang)
    });
    let s = |m, a, b| send(h, m, a, b);
    if s(2570, 0, 0) != 1 {
        return;
    }
    let pos = s(2008, 0, 0) as usize;
    let line = s(2166, pos, 0) as usize;
    if p.indent && line > 0 && (ch == 10 || ch == 13 && s(2030, 0, 0) == 1) {
        let mut depth = s(2127, line - 1, 0);
        let start = s(2167, line - 1, 0) as usize;
        let mut end = s(2136, line - 1, 0) as usize;
        while end > start && matches!(s(2007, end - 1, 0), 32 | 9) {
            end -= 1
        }
        let last = if end > start {
            s(2007, end - 1, 0) as u8
        } else {
            0
        };
        let opens = matches!(last, b'{' | b'[' | b'(') || last == b':' && lang.lexer == "python";
        if opens && !lang.lexer.is_empty() {
            depth += s(2121, 0, 0)
        }
        if depth > 0 {
            s(2126, line, depth);
            s(2556, s(2128, line, 0) as _, 0);
        }
        return;
    }
    if p.indent && ch == b'}' as u32 && s(2128, line, 0) as usize == pos - 1 {
        let open = s(2353, pos - 1, 0);
        if open >= 0 {
            s(2126, line, s(2127, s(2166, open as _, 0) as _, 0));
            return;
        }
    }
    if p.close && !features::recording() {
        let next = s(2007, pos, 0) as u8;
        let pair = match ch as u8 as char {
            '(' => ")\0",
            '[' => "]\0",
            '{' => "}\0",
            '"' if next != b'"' => "\"\0",
            _ => "",
        };
        if ch < 128 && matches!(ch as u8, b')' | b']' | b'}' | b'"') && next as u32 == ch {
            s(2645, pos, 1);
            return;
        }
        if !pair.is_empty() && !is_word(next) {
            s(2003, pos, pair.as_ptr() as _);
            return;
        }
    }
    let code = !lang.lexer.is_empty() && !markdown::on(h);
    if p.complete && code && ch < 0x110000 && (ch > 127 || is_word(ch as u8)) {
        let style = s(2010, pos.saturating_sub(1), 0) as usize;
        let quiet = lang
            .styles
            .iter()
            .any(|(r, ids)| matches!(r, Role::Comment | Role::Text) && ids.contains(&style));
        if !quiet {
            complete(h, lang, 3)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn line_operations() {
        let run = |id, s: &str| line_command(id, &split_lines(s), 4).join("|");
        assert_eq!(run(26, "b\r\na\nc"), "a|b|c");
        assert_eq!(run(27, "a\rb\ra"), "a|b");
        assert_eq!(run(310, "a\nc\nb"), "c|b|a");
        assert_eq!(run(311, "10 x\n9\nword\n-2.5"), "-2.5|9|10 x|word");
        assert_eq!(run(313, "a  \n\tb\t"), "a|\tb");
        assert_eq!(run(315, "a\n \n\nb"), "a|b");
        assert_eq!(run(316, "\ta\tb"), "    a   b");
        assert_eq!(run(317, "      a  b"), "\t  a  b");
        assert_eq!(run(318, "a\n   b\n\nc"), "a b c");
    }
    #[test]
    fn comments_toggle_back() {
        let src = ["  a", "", "    b"];
        let on = toggle_lines(&src, "//");
        assert_eq!(on, ["  // a", "", "  //   b"]);
        let on: Vec<_> = on.iter().map(String::as_str).collect();
        assert_eq!(toggle_lines(&on, "//"), src);
    }
    #[test]
    fn indentation_is_learned_from_the_file() {
        assert_eq!(indent_style(b"a\n    b\n    c\n\td"), Some(true));
        assert_eq!(indent_style(b"a\n\tb"), Some(false));
        assert_eq!(indent_style(b"plain\ntext"), None);
    }
    #[test]
    fn letter_case() {
        assert_eq!(title_case("hello WORLD don't"), "Hello World Don't");
        assert_eq!(swap_case("aBc é"), "AbC É");
    }
    #[test]
    fn known_hashes() {
        assert_eq!(
            digest(0, b"abc").unwrap(),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(
            digest(1, b"abc").unwrap(),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert!(digest(2, b"").unwrap().starts_with("e3b0c44298fc1c14"));
        assert_eq!(digest(3, b"").unwrap().len(), 128);
    }
}

/// The fast ways have to give the same result as the editor's own.
#[cfg(test)]
mod fast {
    use super::*;

    #[test]
    fn same_matches() {
        unsafe {
            let (_turn, doc) = Doc::blank();
            let mut dice = scan::Dice(99);
            let mut some = 0;
            for round in 0..4000 {
                let odd = round % 3 > 0;
                let text = dice.text(120, odd);
                let q = dice.text(4, odd);
                if q.is_empty() {
                    continue;
                }
                doc.get(2004);
                doc.s(2001, text.len(), text.as_ptr() as _);
                // Typing somewhere splits the buffer there.
                let place = |n: usize| doc.s(2417, n, 0) as usize;
                let at = place(dice.roll(doc.get(2006) + 1));
                doc.put(at, at, "a");
                let len = doc.get(2006);
                let mut ends = [0, len];
                if round % 2 == 0 {
                    ends = ends.map(|_| place(dice.roll(len + 1)));
                    ends.sort();
                }
                let [from, to] = ends;
                for flags in [0, 2, 4, 6] {
                    let (mut fast, mut slow) = (vec![], vec![]);
                    doc.matches(q.as_bytes(), flags, from, to, |a, b| {
                        fast.push((a, b));
                        true
                    });
                    doc.engine_matches(q.as_bytes(), flags, from, to, |a, b| {
                        slow.push((a, b));
                        true
                    });
                    assert_eq!(fast, slow, "{q:?} {flags} {from}..{to} in {text:?}");
                    let query = Query {
                        find: q.clone(),
                        case: flags & 4 != 0,
                        word: flags & 2 != 0,
                        ..Default::default()
                    };
                    let finder = Finder::new(&query).unwrap();
                    let next = |a, b, back| match doc.next(&finder, a, b, back, None) {
                        Next::Hit(a, b) => Some((a, b)),
                        _ => None,
                    };
                    assert_eq!(next(from, to, false), slow.first().copied());
                    assert_eq!(next(to, from, true), slow.last().copied());
                    some += slow.len();
                }
            }
            assert!(some > 5000, "{some}");
            DestroyWindow(doc.h);
        }
    }
    #[test]
    fn many_replacements() {
        unsafe {
            let (_turn, doc) = Doc::blank();
            let line = "one two\r\nThree é two\ntwo\rfour\n";
            let text = line.repeat(6000);
            doc.s(2001, text.len(), text.as_ptr() as _);
            doc.get(2175);
            // A large replacement keeps bookmarks, but undoing it doesn't.
            let mark = || {
                doc.s(2045, BOOKMARK, 0);
                for l in [3, 7000, 23_000] {
                    doc.s(2043, l, BOOKMARK as _);
                }
            };
            mark();
            let caret = 5000 * line.len() + line.find("four").unwrap();
            let read = || String::from_utf8(doc.slice(0, doc.get(2006))).unwrap();
            let next = |s: &str| {
                let at = doc.get(2008);
                doc.slice(at, at + s.len()) == s.as_bytes()
            };
            doc.s(2025, caret, 0);
            let query = |find: &str, regex| Query {
                find: find.into(),
                regex,
                replace: true,
                ..Default::default()
            };
            let all = |find: &str, with: &str, regex, parts: &[(usize, usize)]| {
                let query = query(find, regex);
                let finder = Finder::new(&query).unwrap();
                let with = query.template(&finder, with).unwrap();
                doc.replace_all(&finder, &with, parts)
            };
            let every = [(0, text.len())];
            assert_eq!(all("TWO", "number 2", false, &every), Some(18_000));
            assert_eq!(read(), text.replace("two", "number 2"));
            assert_eq!(doc.bookmarks(), [3, 7000, 23_000]);
            assert!(next("four"));
            doc.get(2176);
            assert_eq!(read(), text);
            assert_eq!(doc.get(2174), 0, "one step to undo");
            for (kind, end) in [(2, "\n"), (0, "\r\n"), (1, "\r")] {
                doc.s(2025, caret, 0);
                doc.line_ends(kind);
                let plain = text.replace("\r\n", "\n").replace('\r', "\n");
                assert_eq!(read(), plain.replace('\n', end));
                assert!(next("four"));
                doc.get(2176);
                assert_eq!(read(), text);
            }
            // A pattern with groups, everywhere and in one part.
            mark();
            assert_eq!(all("(t)w(o)", "$2-\\U$1", true, &every), Some(18_000));
            assert_eq!(read(), text.replace("two", "o-T"));
            assert_eq!(doc.bookmarks(), [3, 7000, 23_000]);
            doc.get(2176);
            let part = (line.len() * 2, line.len() * 4);
            doc.set_scope(&[part]);
            assert_eq!(all("^", "> ", true, &doc.scope()), Some(8));
            assert_eq!(doc.scope(), [(part.0, part.1 + 16)]);
            assert!(read()[part.0..].starts_with("> one two\r\n> Three"));
            doc.set_scope(&[]);
            assert!(doc.scope().is_empty());
            doc.get(2176);
            assert_eq!(read(), text);
            // Line breaks go, and the bookmarks stay with their text.
            mark();
            assert_eq!(all(r"one two\n", "", true, &every), Some(6000));
            assert_eq!(doc.bookmarks(), [2, 5250, 17_250]);
            doc.get(2176);
            assert_eq!(read(), text);
            // Capitals for a large plain selection.
            let plain = "Some Words 12\n".repeat(100_000);
            doc.get(2004);
            doc.s(2001, plain.len(), plain.as_ptr() as _);
            doc.s(2160, 0, plain.len() as _);
            assert!(doc.change_case(true));
            assert_eq!(read(), plain.to_uppercase());
            assert_eq!((doc.get(2143), doc.get(2145)), (0, plain.len()));
            doc.get(2176);
            assert_eq!(read(), plain);
            doc.s(2160, 0, 100);
            assert!(!doc.change_case(false));
            DestroyWindow(doc.h);
        }
    }
}
