//! Text commands: line operations, comments, marks, completion and typing aids.
use super::*;
use lang::{Lang, Role};
use prefs::note;
use scan::Needle;
use std::collections::{BTreeSet, HashSet};

const SMALL: usize = 8 * 1024 * 1024;
const MARKED: usize = 8;
const REGEX: usize = 0xa00000;
/// More replacements than this are grouped, together with the text between them.
const MANY: usize = 10_000;
const NEAR: usize = 4096;
const PIECE: usize = 1024 * 1024;
const SAME: usize = 9;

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
/// The editor reads a regular expression up to a zero, whatever length it's told.
fn ended(q: &[u8]) -> Vec<u8> {
    [q, &[0]].concat()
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
    unsafe fn word(&self) -> Option<(usize, usize)> {
        let (a, b) = self.range();
        if a != b {
            return Some((a, b));
        }
        let x = self.s(2266, a, 1) as usize;
        let y = self.s(2267, a, 1) as usize;
        (x < y).then_some((x, y))
    }
    /// The next match between two positions, or the previous one if `to` comes first.
    pub unsafe fn look(
        &self,
        q: &[u8],
        flags: usize,
        from: usize,
        to: usize,
    ) -> Option<(usize, usize)> {
        let mut hit = None;
        if from <= to && flags & REGEX == 0 {
            self.matches(q, flags, from, to, |a, b| {
                hit = Some((a, b));
                false
            });
        } else {
            let q = ended(q);
            self.s(2198, flags, 0);
            self.s(2686, from, to as _);
            let a = self.s(2197, q.len() - 1, q.as_ptr() as _);
            hit = (a >= 0).then(|| (a as usize, self.get(2193)));
        }
        if let Some((a, b)) = hit {
            self.s(2686, a, b as _);
        }
        hit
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
        let q = ended(q);
        self.s(2198, flags, 0);
        let mut pos = from;
        while pos < to {
            self.s(2686, pos, to as _);
            let a = self.s(2197, q.len() - 1, q.as_ptr() as _);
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
    /// Replace every match as one step to undo.
    pub unsafe fn replace_all(&self, q: &[u8], flags: usize, with: &[u8]) -> usize {
        let mut hits = vec![];
        self.matches(q, flags, 0, self.get(2006), |a, b| {
            hits.push((a as u32, b as u32));
            true
        });
        self.swap(&hits, with);
        hits.len()
    }
    /// Replace all of `hits`, which are in order and don't overlap. The replacement
    /// must not add or remove lines.
    unsafe fn swap(&self, hits: &[(u32, u32)], with: &[u8]) {
        // One at a time keeps everything around them, but the editor does a lot of work
        // for each. When there are very many, rewrite the text around them as well.
        let many = hits.len() > MANY;
        let grow = |n: usize| n as isize * with.len() as isize;
        let moved = |p: usize| {
            // Where a position ends up: after the replacement if it was inside of one.
            let n = hits.partition_point(|h| (h.0 as usize) < p);
            let gone: usize = hits[..n].iter().map(|h| (h.1 - h.0) as usize).sum();
            let inside = n > 0 && hits[n - 1].1 as usize > p;
            let p = if inside { hits[n - 1].1 as usize } else { p };
            (p as isize - gone as isize + grow(n)) as usize
        };
        let keep = many.then(|| {
            (
                moved(self.get(2009)),
                moved(self.get(2008)),
                self.get(2152),
                self.bookmarks(),
            )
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
                self.put_bytes(at(a), at(b), with);
            } else {
                out.clear();
                let p = self.s(2643, at(a), (b - a) as _) as *const u8;
                let old = std::slice::from_raw_parts(p, b - a);
                let mut from = 0;
                for h in &hits[i..j] {
                    out.extend_from_slice(&old[from..h.0 as usize - a]);
                    out.extend_from_slice(with);
                    from = h.1 as usize - a;
                }
                self.put_bytes(at(a), at(b), &out);
            }
            let gone: usize = hits[i..j].iter().map(|h| (h.1 - h.0) as usize).sum();
            shift += grow(j - i) - gone as isize;
            i = j;
        }
        if let Some((anchor, caret, top, marks)) = keep {
            self.s(2045, 0, 0);
            for l in marks {
                self.s(2043, l, 0);
            }
            self.s(2026, anchor, 0);
            self.s(2141, caret, 0);
            self.s(2613, top, 0);
        }
        self.get(2079);
    }
    unsafe fn bookmarks(&self) -> Vec<usize> {
        let mut out = vec![];
        let mut line = self.s(2047, 0, 1);
        while line >= 0 {
            out.push(line as usize);
            line = self.s(2047, line as usize + 1, 1);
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
            self.swap(&hits, with)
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
    /// Light up the matching brace and other copies of the selected word.
    pub unsafe fn highlight(&self) {
        let len = self.get(2006);
        let caret = self.get(2008);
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
        let top = self.get(2152);
        let first = self.s(2221, top, 0) as usize;
        let last = self.s(2221, top + self.get(2370) + 1, 0) as usize;
        let from = self.s(2167, first, 0).max(0) as usize;
        let to = (self.s(2136, last, 0).max(0) as usize).min(from + 256 * 1024);
        self.s(2500, SAME, 0);
        self.s(2505, 0, len as _);
        let (a, b) = self.range();
        if b <= a || b - a > 200 || self.get(2570) != 1 {
            return;
        }
        let text = self.slice(a, b);
        if !text.iter().all(|&c| is_word(c)) || self.word_edges(a, b) != (a, b) {
            return;
        }
        // Match case and whole word, like a double-click in Notepad++.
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
    ] {
        d.s(2080, i, 7);
        d.s(2082, i, rgb(color) as _);
        d.s(2523, i, alpha);
        d.s(2558, i, 120);
        d.s(2510, i, 1);
    }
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
                        d.s(2044, l, 0);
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
                d.s(2045, 0, 0);
            }
            324 => {
                let line = d.s(2166, d.get(2008), 0);
                let mut l = if line > 0 {
                    d.s(2048, line as usize - 1, 1)
                } else {
                    -1
                };
                if l < 0 {
                    l = d.s(2048, d.get(2154), 1)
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
                note(format!("Copied  {s}"));
            }
            331..=333 => {
                d.s(2500, MARKED, 0);
                if id != 333 {
                    d.s(2505, 0, d.get(2006) as _);
                }
                if id == 332 {
                    return;
                }
                let (q, flags) = if self.mode == 10 || self.mode == 11 {
                    (value(self.bar[0]).into_bytes(), self.flags())
                } else if let Some((a, b)) = d.word() {
                    (d.slice(a, b), 4)
                } else {
                    return;
                };
                if q.is_empty() {
                    return;
                }
                let mut n = 0;
                // Calling the editor directly is quicker than sending a message to it.
                type Call = unsafe extern "C" fn(isize, u32, usize, isize) -> isize;
                let call: Option<Call> = transmute(d.s(2184, 0, 0));
                let (Some(call), editor) = (call, d.s(2185, 0, 0)) else {
                    return;
                };
                d.matches(&q, flags, 0, d.get(2006), |a, b| {
                    if id == 331 {
                        call(editor, 2504, a, (b - a) as _);
                    }
                    n += 1;
                    true
                });
                let verb = if id == 331 { " marked" } else { "" };
                note(format!("{n} match{}{verb}", if n == 1 { "" } else { "es" }));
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
            336 | 337 => {
                if let Some((a, b)) = d.word() {
                    d.s(2160, a, b as _);
                    let q = String::from_utf8_lossy(&d.slice(a, b)).into_owned();
                    self.make_bar();
                    title(self.bar[0], &q);
                    self.search(if id == 336 { 20 } else { 21 });
                }
            }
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
                note(format!("Copied {name} of {what}:  {s}"));
            }
            None => note(format!("{name} is unavailable")),
        }
    }
}
fn digest(kind: usize, data: &[u8]) -> Option<String> {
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
    if stem.first().is_none_or(|c| c.is_ascii_digit()) {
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
    if p.complete && !lang.lexer.is_empty() && ch < 0x110000 && (ch > 127 || is_word(ch as u8)) {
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

    unsafe fn blank() -> Doc {
        let dll = std::env::current_dir()
            .unwrap()
            .join("vendor/Scintilla.dll");
        assert!(!LoadLibraryW(wide(&dll).as_ptr()).is_null());
        let h = CreateWindowExW(
            0,
            w("Scintilla").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            800,
            600,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!h.is_null());
        let d = Doc::view(h, lang::plain());
        d.s(2037, 65001, 0);
        d
    }
    #[test]
    fn same_matches() {
        unsafe {
            let doc = blank();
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
                    let first = doc.look(q.as_bytes(), flags, from, to);
                    assert_eq!(first, slow.first().copied());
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
            let doc = blank();
            let line = "one two\r\nThree é two\ntwo\rfour\n";
            let text = line.repeat(6000);
            doc.s(2001, text.len(), text.as_ptr() as _);
            doc.get(2175);
            for l in [3, 7000, 23_000] {
                doc.s(2043, l, 0);
            }
            let caret = 5000 * line.len() + line.find("four").unwrap();
            let read = || String::from_utf8(doc.slice(0, doc.get(2006))).unwrap();
            let next = |s: &str| {
                let at = doc.get(2008);
                doc.slice(at, at + s.len()) == s.as_bytes()
            };
            doc.s(2025, caret, 0);
            assert_eq!(doc.replace_all(b"TWO", 0, b"number 2"), 18_000);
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
