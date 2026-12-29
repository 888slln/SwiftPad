//! Column editor: put the same text, or counting numbers, on many lines at once.
use super::*;
use prefs::note;

/// Replace columns `left..right` of one line. Short lines are filled with spaces
/// and a tab that is cut in two becomes spaces, so the columns stay aligned.
fn put(line: &str, left: usize, right: usize, text: &str, tab: usize) -> String {
    let mut out = String::with_capacity(line.len() + left + text.len());
    let mut tail = String::new();
    let mut col = 0;
    for c in line.chars() {
        let next = if c == '\t' {
            (col / tab + 1) * tab
        } else {
            col + 1
        };
        if next <= left {
            out.push(c)
        } else if col >= right && col >= left {
            tail.push(c)
        } else if c == '\t' {
            for i in col..next {
                if i < left {
                    out.push(' ')
                } else if i >= right {
                    tail.push(' ')
                }
            }
        }
        col = next;
    }
    out.extend(std::iter::repeat_n(' ', left.saturating_sub(col)));
    // Number padding is pointless at the end of a line.
    out += &if tail.is_empty() {
        text.trim_end_matches(PAD).to_owned()
    } else {
        text.replace(PAD, " ")
    };
    out + &tail
}
/// Marks padding until it is known whether the line continues after it.
const PAD: char = '\u{fdd0}';
fn numbers(start: i64, step: i64, count: usize, zeros: bool) -> Option<Vec<String>> {
    let last = step
        .checked_mul(i64::try_from(count.saturating_sub(1)).ok()?)?
        .checked_add(start)?;
    let digits = |n: i64| n.unsigned_abs().to_string().len();
    let width = digits(start).max(digits(last));
    let all: Vec<String> = (0..count as i64)
        .map(|i| {
            let n = start + step * i;
            let sign = if n < 0 { "-" } else { "" };
            if zeros {
                format!("{sign}{:0width$}", n.unsigned_abs())
            } else {
                n.to_string()
            }
        })
        .collect();
    let longest = all.iter().map(|s| s.len()).max().unwrap_or(0);
    Some(
        all.into_iter()
            .map(|s| {
                let gap = longest - s.len();
                s + &PAD.to_string().repeat(gap)
            })
            .collect(),
    )
}
impl App {
    pub unsafe fn column(&mut self, count: bool) {
        let d = self.d();
        if d.page.is_some() || d.get(2140) != 0 {
            note("This document is read-only");
            return;
        }
        let tab = d.get(2121).max(1);
        // Selected columns for every line, or the caret column for the rest of the file.
        let mut spans: Vec<(usize, usize)> = vec![];
        let first;
        if d.get(2372) != 0 {
            let n = d.get(2570);
            let at = |i: usize| d.s(2166, d.s(2585, i, 0) as _, 0) as usize;
            first = at(0).min(at(n - 1));
            let down = at(0) <= at(n - 1);
            let mut rows = vec![];
            for i in 0..n {
                let i = if down { i } else { n - 1 - i };
                let a = d.s(2585, i, 0) as usize;
                let b = d.s(2587, i, 0) as usize;
                let end = d.s(2136, d.s(2166, a, 0) as _, 0) as usize;
                rows.push((
                    (d.s(2129, a, 0) + d.s(2726, i, 0)) as usize,
                    (d.s(2129, b, 0) + d.s(2727, i, 0)) as usize,
                    a == end,
                ));
            }
            // Lines too short to reach the selection join its left edge.
            let left = rows.iter().map(|r| r.0).max().unwrap_or(0);
            spans.extend(
                rows.iter()
                    .map(|r| if r.2 { (left, left) } else { (r.0, r.1) }),
            );
        } else {
            let (a, b) = (d.get(2143), d.get(2145));
            let line = |p: usize| d.s(2166, p, 0) as usize;
            first = line(a);
            let mut last = line(b);
            if a == b {
                last = d.get(2154) - 1;
                // Leave the empty line after the final line break alone.
                if last > first && d.s(2167, last, 0) as usize == d.get(2006) {
                    last -= 1
                }
            } else if last > first && d.s(2167, last, 0) as usize == b {
                last -= 1
            }
            let left = d.s(2129, a, 0) as usize;
            // Text selected within a single line is replaced.
            let right = if last == first && a != b {
                d.s(2129, b, 0) as usize
            } else {
                left
            };
            spans.resize(last - first + 1, (left, right));
        }
        let items = if count {
            let field = |i: usize| value(self.bar[i]).trim().parse::<i64>().ok();
            let (Some(start), Some(step)) = (field(12), field(13)) else {
                note("Start and step must be whole numbers");
                return;
            };
            let zeros = chrome::checked(self.bar[14]);
            match numbers(start, step, spans.len(), zeros) {
                Some(v) => v,
                None => {
                    note("These numbers are too large");
                    return;
                }
            }
        } else {
            let text = value(self.bar[0]);
            if text.is_empty() {
                note("Type the text to insert first");
                return;
            }
            vec![text; spans.len()]
        };
        let last = first + spans.len() - 1;
        let start = d.s(2167, first, 0) as usize;
        let end = d.s(2136, last, 0) as usize;
        let bytes = d.slice(start, end);
        let Ok(text) = std::str::from_utf8(&bytes) else {
            note("This only works with valid UTF-8 text");
            return;
        };
        let mut out = String::with_capacity(text.len() + spans.len() * 4);
        for (i, (&(l, r), item)) in spans.iter().zip(&items).enumerate() {
            let line = first + i;
            let a = d.s(2167, line, 0) as usize - start;
            let b = d.s(2136, line, 0) as usize - start;
            out += &put(&text[a..b], l, r, item, tab);
            if line < last {
                // Keep each line's own line break.
                out += &text[b..d.s(2167, line + 1, 0) as usize - start]
            }
        }
        d.s(2078, 0, 0);
        d.s(2686, start, end as _);
        d.s(2194, out.len(), out.as_ptr() as _);
        d.s(2079, 0, 0);
        // Put the caret after the first insertion, ready to continue.
        let width = items[0].trim_end_matches(PAD).chars().count();
        let caret = d.s(2456, first, (spans[0].0 + width) as _);
        d.s(2025, caret as _, 0);
        let n = spans.len();
        note(format!(
            "Changed {} line{}",
            group(n),
            if n == 1 { "" } else { "s" }
        ));
        self.command(67, 0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn columns_stay_aligned() {
        assert_eq!(put("abcd", 2, 2, "-", 4), "ab-cd");
        assert_eq!(put("abcd", 1, 3, "-", 4), "a-d");
        assert_eq!(put("a", 3, 3, "x", 4), "a  x");
        assert_eq!(put("", 2, 5, "x", 4), "  x");
        assert_eq!(put("é字c", 2, 2, "|", 4), "é字|c");
        assert_eq!(put("\tb", 4, 4, "|", 4), "\t|b");
        assert_eq!(put("\tb", 2, 2, "|", 4), "  |  b");
        assert_eq!(put("\tb", 1, 3, "|", 4), " | b");
        assert_eq!(put("abc", 0, 0, "", 4), "abc");
    }
    #[test]
    fn counting() {
        let n = numbers(8, 1, 3, false).unwrap();
        assert_eq!(put("ab", 0, 0, &n[0], 4), "8 ab");
        assert_eq!(put("ab", 0, 0, &n[2], 4), "10ab");
        assert_eq!(put("ab", 2, 2, &n[0], 4), "ab8");
        assert_eq!(numbers(8, 1, 3, true).unwrap()[..2], ["08", "09"]);
        assert_eq!(numbers(-1, 1, 2, true).unwrap()[0], "-1");
        assert!(numbers(i64::MAX, 1, 2, false).is_none());
    }
}
