//! Finds what differs between two texts, and lays the lines out so that the same
//! ones end up next to each other.
use std::{
    collections::HashMap,
    hash::{BuildHasherDefault, Hasher},
    ops::Range,
};

/// The most edits looked for between two texts without a single line in common that
/// appears once. Beyond that, the whole part counts as changed.
const EDITS: usize = 1500;
/// The most pairs of lines compared to find out which line became which.
const PAIRS: usize = 10_000;
/// Longer lines are only compared from both ends.
const LONG: usize = 4000;

#[derive(Default)]
struct Quick(u64);
impl Hasher for Quick {
    fn write(&mut self, b: &[u8]) {
        for part in b.chunks(8) {
            let mut v = [0; 8];
            v[..part.len()].copy_from_slice(part);
            self.0 =
                (self.0.rotate_left(5) ^ u64::from_le_bytes(v)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
}
/// Gives the same text the same number.
#[derive(Default)]
struct Names<'a> {
    known: HashMap<std::borrow::Cow<'a, [u8]>, u32, BuildHasherDefault<Quick>>,
}
impl<'a> Names<'a> {
    fn get(&mut self, b: &'a [u8], spaces: bool) -> u32 {
        let next = self.known.len() as u32;
        let is_space = |b: &u8| matches!(b, b' ' | b'\t');
        let key = if spaces && b.iter().any(is_space) {
            b.iter()
                .copied()
                .filter(|b| !is_space(b))
                .collect::<Vec<_>>()
                .into()
        } else {
            b.into()
        };
        *self.known.entry(key).or_insert(next)
    }
}
/// A run that is the same: where it starts in both, and its length.
type Same = (usize, usize, usize);

/// What two lists have in common, in order. `ids` is above every number in them.
fn align(a: &[u32], b: &[u32], ids: usize) -> Vec<Same> {
    let mut out = vec![];
    // How often each number comes up in the current part, and where last.
    let mut seen = vec![(0u32, 0u32, 0u32); ids];
    let mut todo = vec![(0..a.len(), 0..b.len())];
    while let Some((mut x, mut y)) = todo.pop() {
        let n = a[x.clone()]
            .iter()
            .zip(&b[y.clone()])
            .take_while(|v| v.0 == v.1)
            .count();
        if n > 0 {
            out.push((x.start, y.start, n));
            x.start += n;
            y.start += n;
        }
        let ends = a[x.clone()].iter().rev().zip(b[y.clone()].iter().rev());
        let n = ends.take_while(|v| v.0 == v.1).count();
        if n > 0 {
            x.end -= n;
            y.end -= n;
            out.push((x.end, y.end, n));
        }
        if x.is_empty() || y.is_empty() {
            continue;
        }
        for &id in &a[x.clone()] {
            seen[id as usize].0 += 1
        }
        for j in y.clone() {
            let s = &mut seen[b[j] as usize];
            s.1 += 1;
            s.2 = j as u32;
        }
        // Lines that both have exactly once can hardly be a coincidence.
        let once: Vec<_> = x
            .clone()
            .filter_map(|i| {
                let s = seen[a[i] as usize];
                (s.0 == 1 && s.1 == 1).then_some((i, s.2 as usize))
            })
            .collect();
        for &id in a[x.clone()].iter().chain(&b[y.clone()]) {
            seen[id as usize] = (0, 0, 0)
        }
        if once.is_empty() {
            shortest(&a[x.clone()], &b[y.clone()], |i, j, n| {
                out.push((x.start + i, y.start + j, n))
            });
            continue;
        }
        for (i, j) in rising(&once) {
            // The parts around it find how far it goes on being the same.
            todo.push((x.start..i, y.start..j));
            (x.start, y.start) = (i, j);
        }
        todo.push((x, y));
    }
    out.sort_unstable();
    out
}
/// The longest choice of pairs in which both numbers rise.
fn rising(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut ends: Vec<usize> = vec![];
    let mut before = vec![usize::MAX; pairs.len()];
    for (k, p) in pairs.iter().enumerate() {
        let at = ends.partition_point(|&e| pairs[e].1 < p.1);
        if at > 0 {
            before[k] = ends[at - 1]
        }
        if at == ends.len() {
            ends.push(k)
        } else {
            ends[at] = k
        }
    }
    let mut out = vec![];
    let mut k = ends.last().copied().unwrap_or(usize::MAX);
    while k != usize::MAX {
        out.push(pairs[k]);
        k = before[k];
    }
    out.reverse();
    out
}
/// The fewest edits from `a` to `b`, after Myers. Finds nothing if it takes too many.
fn shortest(a: &[u32], b: &[u32], mut f: impl FnMut(usize, usize, usize)) {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let most = EDITS.min(a.len() + b.len()) as isize;
    // The furthest place on each diagonal, for every number of edits.
    let mut steps: Vec<Vec<i32>> = vec![];
    let mut far = vec![0i32; most as usize * 2 + 3];
    let mid = most + 1;
    let mut done = false;
    'search: for d in 0..=most {
        for k in (-d..=d).step_by(2) {
            let at = (mid + k) as usize;
            let down = k == -d || k != d && far[at - 1] < far[at + 1];
            let mut x = if down { far[at + 1] } else { far[at - 1] + 1 } as isize;
            while x < n && x - k < m && a[x as usize] == b[(x - k) as usize] {
                x += 1
            }
            far[at] = x as i32;
            if x >= n && x - k >= m {
                done = true;
                steps.push(far[(mid - d) as usize..=(mid + d) as usize].to_vec());
                break 'search;
            }
        }
        steps.push(far[(mid - d) as usize..=(mid + d) as usize].to_vec());
    }
    if !done {
        return;
    }
    let (mut x, mut y) = (n, m);
    for d in (0..steps.len() as isize).rev() {
        let k = x - y;
        let (from, back) = if d == 0 {
            (0, 0)
        } else {
            let last = &steps[d as usize - 1];
            let get = |k: isize| last.get((k + d - 1) as usize).copied().unwrap_or(-1) as isize;
            let down = k == -d || k != d && get(k - 1) < get(k + 1);
            if down {
                (get(k + 1), k + 1)
            } else {
                (get(k - 1) + 1, k - 1)
            }
        };
        if x > from {
            f(from as usize, (from - k) as usize, (x - from) as usize)
        }
        if d > 0 {
            x = if back > k { from } else { from - 1 };
            y = x - back;
        }
    }
}
/// The lines of a text without their ends. There's one more than there are ends.
pub fn lines(text: &[u8]) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(n) = crate::scan::line_end(&text[at..]) {
        out.push(at..at + n);
        at += n + if text[at + n..].starts_with(b"\r\n") {
            2
        } else {
            1
        };
    }
    out.push(at..text.len());
    out
}
/// Words, runs of space and single signs.
fn words(line: &[u8]) -> Vec<Range<usize>> {
    let kind = |b: u8| match b {
        b'_' | 0x80.. => 1,
        b if b.is_ascii_alphanumeric() => 1,
        b' ' | b'\t' => 2,
        _ => 0,
    };
    let mut out: Vec<Range<usize>> = vec![];
    let mut last = 0;
    for (i, &b) in line.iter().enumerate() {
        let k = kind(b);
        match out.last_mut() {
            Some(r) if k == last && k != 0 => r.end = i + 1,
            _ => out.push(i..i + 1),
        }
        last = k
    }
    out
}
/// One of the two texts.
#[derive(Debug, Default, PartialEq)]
pub struct Side {
    /// Empty rows above the first line.
    pub lead: usize,
    /// Empty rows after a line.
    pub gaps: Vec<(usize, usize)>,
    /// Lines that only this side has, and lines that differ from the one beside them.
    pub only: Vec<usize>,
    pub changed: Vec<usize>,
    /// Where exactly those differ, as positions and lengths in the text.
    pub words: Vec<(usize, usize)>,
}
impl Side {
    /// Add empty rows before the line `at`.
    fn space(&mut self, at: usize, rows: usize) {
        if rows == 0 {
            return;
        }
        if at == 0 {
            self.lead += rows;
            return;
        }
        match self.gaps.last_mut() {
            Some(g) if g.0 == at - 1 => g.1 += rows,
            _ => self.gaps.push((at - 1, rows)),
        }
    }
}
/// Rows that differ, and the lines of both sides that are in them.
#[derive(Debug, PartialEq)]
pub struct Spot {
    pub row: usize,
    pub rows: usize,
    pub lines: [Range<usize>; 2],
}
#[derive(Debug, Default, PartialEq)]
pub struct Diff {
    pub sides: [Side; 2],
    pub spots: Vec<Spot>,
    pub rows: usize,
}
struct Text<'a> {
    text: &'a [u8],
    lines: Vec<Range<usize>>,
}
impl<'a> Text<'a> {
    fn new(text: &'a [u8]) -> Self {
        Self {
            text,
            lines: lines(text),
        }
    }
    fn line(&self, i: usize) -> &'a [u8] {
        &self.text[self.lines[i].clone()]
    }
}
/// The words of a line in a form that is quick to compare: number and weight.
fn weights(line: &[u8]) -> (Vec<(u64, u32)>, u32) {
    let mut v: Vec<(u64, u32)> = words(&line[..line.len().min(LONG)])
        .into_iter()
        .filter(|w| !matches!(line[w.start], b' ' | b'\t'))
        .map(|w| {
            let mut h = Quick::default();
            h.write(&line[w.clone()]);
            // A sign says less than a word.
            let n = if w.len() == 1 && !line[w.start].is_ascii_alphanumeric() {
                1
            } else {
                1 + w.len() as u32
            };
            (h.finish(), n)
        })
        .collect();
    v.sort_unstable();
    let all = v.iter().map(|w| w.1).sum();
    (v, all)
}
/// How much two lines have in common, from 0 to 1000.
fn alike(a: &(Vec<(u64, u32)>, u32), b: &(Vec<(u64, u32)>, u32)) -> u32 {
    let (mut i, mut j, mut same) = (0, 0, 0);
    while let (Some(x), Some(y)) = (a.0.get(i), b.0.get(j)) {
        match x.cmp(y) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                same += x.1;
                i += 1;
                j += 1
            }
        }
    }
    let all = a.1 + b.1;
    if all == 0 {
        0
    } else {
        same * 2000 / all
    }
}
const ALIKE: u32 = 450;
/// Which changed line became which.
fn pairs(a: &Text, b: &Text, x: Range<usize>, y: Range<usize>) -> Vec<(usize, usize)> {
    let (n, m) = (x.len(), y.len());
    if n == 0 || m == 0 {
        return vec![];
    }
    if n * m > PAIRS {
        // Too many to try, so only look straight across.
        return x
            .zip(y)
            .filter(|&(i, j)| alike(&weights(a.line(i)), &weights(b.line(j))) >= ALIKE)
            .collect();
    }
    let left: Vec<_> = x.clone().map(|i| weights(a.line(i))).collect();
    let right: Vec<_> = y.clone().map(|j| weights(b.line(j))).collect();
    // The best total from each pair of lines on.
    let mut best = vec![0u32; (n + 1) * (m + 1)];
    let mut score = vec![0u32; n * m];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let s = alike(&left[i], &right[j]);
            let s = if s >= ALIKE { s } else { 0 };
            score[i * m + j] = s;
            let mut v = best[at(i + 1, j)].max(best[at(i, j + 1)]);
            if s > 0 {
                v = v.max(best[at(i + 1, j + 1)] + s)
            }
            best[at(i, j)] = v;
        }
    }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < n && j < m {
        let s = score[i * m + j];
        if s > 0 && best[at(i, j)] == best[at(i + 1, j + 1)] + s {
            out.push((x.start + i, y.start + j));
            i += 1;
            j += 1;
        } else if best[at(i, j)] == best[at(i + 1, j)] {
            i += 1
        } else {
            j += 1
        }
    }
    out
}
/// The parts of two lines that differ.
fn inside(a: &[u8], b: &[u8], spaces: bool) -> [Vec<Range<usize>>; 2] {
    let start = a.iter().zip(b).take_while(|v| v.0 == v.1).count();
    if a.len().max(b.len()) > LONG {
        // Never in the middle of a character.
        let edge = |t: &[u8], mut i: usize| {
            while i > 0 && t.get(i).is_some_and(|b| b & 0xc0 == 0x80) {
                i -= 1
            }
            i
        };
        let start = edge(a, start);
        let ends = a[start..].iter().rev().zip(b[start..].iter().rev());
        let end = ends.take_while(|v| v.0 == v.1).count();
        let part = |t: &[u8]| {
            let mut end = t.len() - end;
            while t.get(end).is_some_and(|b| b & 0xc0 == 0x80) {
                end += 1
            }
            if start < end {
                vec![start..end]
            } else {
                vec![]
            }
        };
        return [part(a), part(b)];
    }
    let (x, y) = (words(a), words(b));
    let mut names = Names::default();
    let left: Vec<_> = x.iter().map(|w| names.get(&a[w.clone()], spaces)).collect();
    let right: Vec<_> = y.iter().map(|w| names.get(&b[w.clone()], spaces)).collect();
    let mut hit = [vec![true; x.len()], vec![true; y.len()]];
    for (i, j, n) in align(&left, &right, names.known.len()) {
        hit[0][i..i + n].fill(false);
        hit[1][j..j + n].fill(false);
    }
    let join = |t: &[u8], words: &[Range<usize>], hit: &[bool]| {
        let mut out: Vec<Range<usize>> = vec![];
        let mut gap = false;
        for (w, &hit) in words.iter().zip(hit) {
            let blank = matches!(t[w.start], b' ' | b'\t');
            if !hit || spaces && blank {
                // Only one space between two changed words doesn't split them.
                gap |= !blank || w.len() > 1;
                continue;
            }
            match out.last_mut() {
                Some(r) if !gap => r.end = w.end,
                _ => out.push(w.clone()),
            }
            gap = false;
        }
        out
    };
    [join(a, &x, &hit[0]), join(b, &y, &hit[1])]
}
/// How far in the text is after the boundary before a line, with a bit less for an empty
/// line next to it. A block looks best with the lowest total at both of its ends.
fn depth(t: &Text, at: usize) -> usize {
    let blank = |i: usize| t.line(i).iter().all(u8::is_ascii_whitespace);
    let n = t.lines.len();
    let next = (at..n.min(at + 5)).find(|&i| !blank(i));
    let indent = next.map_or(0, |i| {
        let spaces = t.line(i).iter().take_while(|b| matches!(b, b' ' | b'\t'));
        spaces.map(|&b| if b == b'\t' { 4 } else { 1 }).sum()
    });
    let gap = at > 0 && blank(at - 1) || at < n && blank(at);
    indent * 2 + !gap as usize
}
/// New lines can often be placed in more than one way, such as from the end of one
/// function to the end of the next. Choose the one that a person would.
fn settle(same: &mut Vec<Same>, sides: [(&Text, &[u32]); 2]) {
    same.dedup_by(|next, last| {
        let joined = (last.0 + last.2, last.1 + last.2) == (next.0, next.1);
        if joined {
            last.2 += next.2
        }
        joined
    });
    let ends = sides.map(|s| s.1.len());
    for i in 1..same.len() {
        let (last, next) = (same[i - 1], same[i]);
        let gaps = [last.0 + last.2..next.0, last.1 + last.2..next.1];
        let k = match gaps.each_ref().map(|g| g.is_empty()) {
            [false, true] => 0,
            [true, false] => 1,
            _ => continue,
        };
        let (text, ids) = sides[k];
        let Range { start, end } = gaps[k];
        // Without using up the lines in between, unless there's nothing beyond them.
        let up = if (last.0, last.1) == (0, 0) {
            last.2
        } else {
            last.2 - 1
        };
        let whole = (next.0 + next.2, next.1 + next.2) == (ends[0], ends[1]);
        let down = if whole {
            next.2
        } else {
            next.2.saturating_sub(1)
        };
        let up = (0..up.min(100))
            .take_while(|&n| ids[start - 1 - n] == ids[end - 1 - n])
            .count();
        let down = (0..down.min(100))
            .take_while(|&n| ids[start + n] == ids[end + n])
            .count();
        let best = (start - up..=start + down)
            .rev()
            .min_by_key(|&s| depth(text, s) + depth(text, s + end - start))
            .unwrap_or(start);
        if best < start {
            let n = start - best;
            same[i - 1].2 -= n;
            same[i] = (next.0 - n, next.1 - n, next.2 + n);
        } else {
            let n = best - start;
            same[i - 1].2 += n;
            same[i] = (next.0 + n, next.1 + n, next.2 - n);
        }
    }
    same.retain(|s| s.2 > 0);
}
/// Compare two texts. With `spaces`, only different spaces and tabs don't count.
pub fn diff(a: &[u8], b: &[u8], spaces: bool) -> Diff {
    let (a, b) = (Text::new(a), Text::new(b));
    let mut names = Names::default();
    let left: Vec<_> = (0..a.lines.len())
        .map(|i| names.get(a.line(i), spaces))
        .collect();
    let right: Vec<_> = (0..b.lines.len())
        .map(|i| names.get(b.line(i), spaces))
        .collect();
    let ids = names.known.len();
    drop(names);
    let mut same = align(&left, &right, ids);
    settle(&mut same, [(&a, &left), (&b, &right)]);
    same.push((left.len(), right.len(), 0));
    let mut out = Diff::default();
    let (mut i, mut j) = (0, 0);
    for (x, y, n) in same {
        if x > i || y > j {
            let row = out.rows;
            let (first, other) = (i, j);
            let mut twins = pairs(&a, &b, i..x, j..y);
            twins.push((x, y));
            for (p, q) in twins {
                // Lines without a counterpart share rows as far as they go.
                let (l, r) = (p - i, q - j);
                out.sides[0].only.extend(i..p);
                out.sides[1].only.extend(j..q);
                out.sides[0].space(p, r.saturating_sub(l));
                out.sides[1].space(q, l.saturating_sub(r));
                out.rows += l.max(r);
                (i, j) = (p, q);
                if p < x && q < y {
                    out.sides[0].changed.push(p);
                    out.sides[1].changed.push(q);
                    let [l, r] = inside(a.line(p), b.line(q), spaces);
                    for (k, from, parts) in [(0, a.lines[p].start, l), (1, b.lines[q].start, r)] {
                        let parts = parts.into_iter().map(|r| (from + r.start, r.len()));
                        out.sides[k].words.extend(parts);
                    }
                    out.rows += 1;
                    i += 1;
                    j += 1;
                }
            }
            out.spots.push(Spot {
                row,
                rows: out.rows - row,
                lines: [first..x, other..y],
            });
        }
        out.rows += n;
        (i, j) = (x + n, y + n);
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Dice;

    /// Draw both sides row by row: `=` same, `-` only left, `+` only right, `*`
    /// changed, `.` empty.
    fn draw(a: &str, b: &str, spaces: bool) -> String {
        let d = diff(a.as_bytes(), b.as_bytes(), spaces);
        let sides = [a, b].map(|t| lines(t.as_bytes()).len());
        let mut columns = vec![];
        let mut numbers = vec![];
        for (k, side) in d.sides.iter().enumerate() {
            let mut rows = vec!['.'; side.lead];
            let mut number = vec![0; side.lead];
            for i in 0..sides[k] {
                rows.push(if side.only.contains(&i) {
                    ['-', '+'][k]
                } else if side.changed.contains(&i) {
                    '*'
                } else {
                    '='
                });
                let gap = side.gaps.iter().filter(|g| g.0 == i).map(|g| g.1).sum();
                rows.extend(vec!['.'; gap]);
                number.push(i);
                number.resize(rows.len(), 0);
            }
            assert_eq!(rows.len(), d.rows, "{a:?} {b:?}");
            columns.push(rows);
            numbers.push(number);
        }
        let rows: Vec<String> = (0..d.rows)
            .map(|i| [columns[0][i], columns[1][i]].iter().collect())
            .collect();
        let line = |k: usize, i: usize| {
            let t = [a, b][k];
            let line = t[lines(t.as_bytes())[numbers[k][i]].clone()].to_owned();
            if spaces {
                line.replace([' ', '\t'], "")
            } else {
                line
            }
        };
        for (i, r) in rows.iter().enumerate() {
            match r.as_str() {
                "==" => assert_eq!(line(0, i), line(1, i), "{a:?} {b:?}"),
                "**" | "-." | ".+" | "-+" => {}
                _ => panic!("{r} in {a:?} {b:?}"),
            }
        }
        for s in &d.spots {
            assert!(rows[s.row..s.row + s.rows].iter().all(|r| r != "=="));
        }
        rows.join(" ")
    }
    #[test]
    fn lays_out_rows() {
        assert_eq!(draw("a\nb\nc", "a\nb\nc", false), "== == ==");
        assert_eq!(draw("b\nc", "a\nb\nc", false), ".+ == ==");
        assert_eq!(draw("a\nb\nc\nd", "a\nd", false), "== -. -. ==");
        assert_eq!(
            draw("a\nlet x = 1;\nb", "a\nlet x = 2;\nb", false),
            "== ** =="
        );
        assert_eq!(draw("a\nqq ww\nb", "a\nzz\nb", false), "== -+ ==");
        assert_eq!(
            draw("a\nnew text\nlet x = 1;\nb", "a\nlet x = 2;\nb", false),
            "== -. ** =="
        );
        assert_eq!(draw("a \tb\nc", "a b\nc ", false), "** **");
        assert_eq!(draw("a \tb\nc", "a b\nc ", true), "== ==");
        assert_eq!(draw("a\r\nb\r\n", "a\nb\n", false), "== == ==");
        assert_eq!(draw("", "", false), "==");
        assert_eq!(draw("", "a\n", false), ".+ ==");
        assert_eq!(draw("a", "a\n", false), "== .+");
    }
    #[test]
    fn a_new_function_stays_in_one_piece() {
        let a = "fn a() {\n    one();\n}\n\nfn c() {\n    one();\n}\n";
        let b = "fn a() {\n    one();\n}\n\nfn b() {\n    one();\n}\n\nfn c() {\n    one();\n}\n";
        assert_eq!(diff(a.as_bytes(), b.as_bytes(), false).spots.len(), 1);
        let a = "class A {\n  one() {\n    x\n  }\n}\n";
        let b = "class A {\n  one() {\n    x\n  }\n\n  two() {\n    y\n  }\n}\n";
        assert_eq!(draw(a, b, false), "== == == == .+ .+ .+ .+ == ==");
        assert_eq!(draw(b, a, false), "== == == == -. -. -. -. == ==");
        assert_eq!(
            draw("a\nb\n\nc\n", "a\nb\n\nnew\n\nc\n", false),
            "== == == .+ .+ == =="
        );
        assert_eq!(draw("a\na\na", "a\na", false), "== == -.");
    }
    #[test]
    fn marks_the_words() {
        let show = |a: &str, b: &str, spaces: bool| {
            let d = diff(a.as_bytes(), b.as_bytes(), spaces);
            let get = |k: usize, t: &str| {
                let w: Vec<_> = d.sides[k]
                    .words
                    .iter()
                    .map(|w| t[w.0..w.0 + w.1].to_owned())
                    .collect();
                w.join("|")
            };
            (get(0, a), get(1, b))
        };
        let two = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(
            show("x\nlet size = 10;", "x\nlet width = 10;", false),
            two("size", "width")
        );
        assert_eq!(
            show("let a = foo(b, c);", "let a = foo(b);", false),
            two(", c", "")
        );
        assert_eq!(
            show("one two three four", "one 2 3 four", false),
            two("two three", "2 3")
        );
        assert_eq!(show("größe = 1", "größe = 2", false), two("1", "2"));
        assert_eq!(show("if  a == b {", "if a == c {", true), two("b", "c"));
        let long = "word ".repeat(2000);
        let (a, b) = (format!("{long}é{long}"), format!("{long}è{long}"));
        assert_eq!(show(&a, &b, false), two("é", "è"));
    }
    /// Checked against a slow and simple way to find the most lines in common.
    #[test]
    fn random_texts() {
        let mut dice = Dice(21);
        for round in 0..3000 {
            let kinds = 2 + dice.roll(12);
            let mut make = |n: usize| {
                (0..dice.roll(n))
                    .map(|_| dice.roll(kinds) as u32)
                    .collect::<Vec<_>>()
            };
            let (a, b) = (make(30), make(30));
            let same = align(&a, &b, kinds);
            let (mut x, mut y) = (0, 0);
            for &(i, j, n) in &same {
                assert!(i >= x && j >= y && n > 0);
                assert_eq!(a[i..i + n], b[j..j + n]);
                (x, y) = (i + n, j + n);
            }
            let mut most = vec![vec![0; b.len() + 1]; a.len() + 1];
            for i in 0..a.len() {
                for j in 0..b.len() {
                    most[i + 1][j + 1] = if a[i] == b[j] {
                        most[i][j] + 1
                    } else {
                        most[i][j + 1].max(most[i + 1][j])
                    };
                }
            }
            let mut count = 0;
            shortest(&a, &b, |i, j, n| {
                assert_eq!(a[i..i + n], b[j..j + n]);
                count += n
            });
            assert_eq!(count, most[a.len()][b.len()], "{a:?} {b:?}");
            let mut text = |ids: &[u32]| {
                let words = [
                    "let a = 1;",
                    "let a = 2;",
                    "",
                    "}",
                    "let b = 1;",
                    "x",
                    "  x",
                    "é",
                    "è",
                    "fn y()",
                    "fn z()",
                    "}",
                    "(",
                    ")",
                ];
                ids.iter()
                    .map(|&i| words[i as usize].to_owned() + ["\n", "\r\n"][dice.roll(2)])
                    .collect::<String>()
            };
            draw(&text(&a), &text(&b), round % 2 == 0);
        }
    }
    #[test]
    fn large_texts() {
        let a: String = (0..200_000)
            .map(|i| format!("line {} of many\n", i % 5000))
            .collect();
        let b = a.replace("line 77 of", "row 77 of");
        let start = std::time::Instant::now();
        let d = diff(a.as_bytes(), b.as_bytes(), false);
        assert_eq!(d.spots.len(), 40);
        // Nothing in common at all.
        let c: String = (0..100_000).map(|i| format!("{i}\n")).collect();
        let e: String = (0..100_000).map(|i| format!("x{i}\n")).collect();
        assert_eq!(diff(c.as_bytes(), e.as_bytes(), false).spots.len(), 1);
        // The same few lines over and over in another order.
        let f: String = (0..60_000)
            .map(|i| ["a\n", "b\n", "c\n"][i * 7 % 3])
            .collect();
        let g: String = (0..60_000)
            .map(|i| ["a\n", "b\n", "c\n"][i / 5 % 3])
            .collect();
        diff(f.as_bytes(), g.as_bytes(), false);
        assert!(start.elapsed().as_secs() < 20);
    }
}
