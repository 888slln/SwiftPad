//! Shows CSV and TSV files in columns with lines between them. Only the drawing
//! changes, never the text. The engine draws it, and the widths come from here.
use super::*;

/// How much text at the start to measure. The rest is measured when it shows up.
const SAMPLE: usize = 512 * 1024;
/// A longer cell moves the rest of its row instead of widening the whole column.
const WIDEST: usize = 100;
const SHOW: u32 = 2990;

struct Table {
    h: HWND,
    separator: u8,
    /// The most characters in each column, and its width in pixels.
    columns: Vec<(usize, i32)>,
}
thread_local! {static TABLES: RefCell<Vec<Table>> = const { RefCell::new(vec![]) };}

/// What to call this type of file, if it can be shown as a table.
pub fn kind(path: Option<&Path>) -> Option<&'static str> {
    let ext = path?.extension()?.to_str()?;
    let is = |v: &str| ext.eq_ignore_ascii_case(v);
    match () {
        _ if is("csv") => Some("CSV"),
        _ if is("tsv") || is("tab") => Some("TSV"),
        _ => None,
    }
}
/// The cells of a line. The engine splits lines in the same way.
fn cells(line: &[u8], separator: u8) -> impl Iterator<Item = &[u8]> {
    let mut rest = Some(line);
    std::iter::from_fn(move || {
        let text = rest?;
        let quoted = text.first() == Some(&b'"');
        let mut open = false;
        let end = text.iter().position(|&b| {
            open ^= quoted && b == b'"';
            b == separator && !open
        });
        rest = end.map(|i| &text[i + 1..]);
        Some(&text[..end.unwrap_or(text.len())])
    })
}
fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(|&b| b == b'\n' || b == b'\r')
        .filter(|l| !l.is_empty())
}
/// The character that splits the first lines into the most columns.
fn separator(kind: &str, text: &[u8]) -> u8 {
    if kind == "TSV" {
        return b'\t';
    }
    let mut best = (0, b',');
    for s in *b",;\t|" {
        // The fewest in any line, so a comma in a sentence doesn't count.
        let count = lines(text).take(5).map(|l| cells(l, s).count() - 1).min();
        if count.unwrap_or(0) > best.0 {
            best = (count.unwrap_or(0), s);
        }
    }
    best.1
}
/// How many characters wide a cell is. Chinese, Japanese and Korean ones count twice.
fn length(cell: &[u8]) -> usize {
    if cell.is_ascii() {
        return cell.len();
    }
    let wide = |c: char| matches!(c as u32, 0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0x1f300..=0x1faff | 0x20000..=0x3fffd);
    let text = String::from_utf8_lossy(cell);
    text.chars().map(|c| 1 + wide(c) as usize).sum()
}
/// The widest cell of each column that is wider than before.
fn widest<'a>(text: &'a [u8], separator: u8, now: &[(usize, i32)]) -> Vec<(usize, &'a [u8])> {
    let mut found: Vec<(usize, &[u8])> = now.iter().map(|c| (c.0, &b""[..])).collect();
    for line in lines(text) {
        for (i, cell) in cells(line, separator).enumerate() {
            if i == found.len() {
                found.push((0, b""));
            }
            let best = &mut found[i];
            if cell.len() > best.0 {
                let n = length(cell);
                if n > best.0 && n <= WIDEST {
                    *best = (n, cell);
                }
            }
        }
    }
    found
}
unsafe fn slice<'a>(h: HWND, a: usize, b: usize) -> &'a [u8] {
    let p = send(h, 2643, a, (b - a) as _) as *const u8;
    if p.is_null() || b <= a {
        return &[];
    }
    std::slice::from_raw_parts(p, b - a)
}
/// The end of the measured start, which is a whole number of lines.
unsafe fn sample(h: HWND) -> usize {
    let len = send(h, 2006, 0, 0) as usize;
    if len <= SAMPLE {
        return len;
    }
    let line = send(h, 2166, SAMPLE, 0) as usize;
    match send(h, 2167, line, 0) as usize {
        0 => SAMPLE,
        n => n,
    }
}
impl Table {
    /// Widen the columns for this part of the text. Whether anything changed.
    unsafe fn measure(&mut self, a: usize, b: usize) -> bool {
        let text = slice(self.h, a, b);
        let mut changed = false;
        for (i, (n, cell)) in widest(text, self.separator, &self.columns)
            .into_iter()
            .enumerate()
        {
            if i == self.columns.len() {
                self.columns.push((0, 0));
                changed = true;
            }
            if n > self.columns[i].0 {
                // Without NUL, which would end the text here.
                let cell: Vec<u8> = cell.iter().copied().filter(|&b| b != 0).collect();
                let cell = CString::new(cell).unwrap_or_default();
                let width = send(self.h, 2276, 0, cell.as_ptr() as _) as i32;
                self.columns[i] = (n, width.max(self.columns[i].1));
                changed = true;
            }
        }
        changed
    }
    unsafe fn show(&self) {
        let color = UI.with(|u| {
            let dark = u.borrow().dark;
            if dark {
                0x454a5e
            } else {
                0xc3c9d8
            }
        });
        let pad = px(8);
        // The last column needs no end.
        let count = self.columns.len().saturating_sub(1);
        let mut v = vec![pad, rgb(color) as i32, count as i32];
        let mut x = 0;
        for c in &self.columns[..count] {
            x += c.1 + 2 * pad;
            v.push(x);
        }
        send(self.h, SHOW, self.separator as _, v.as_ptr() as _);
    }
    /// The lines on the screen.
    unsafe fn seen(&self) -> (usize, usize) {
        let s = |m, a| send(self.h, m, a, 0) as usize;
        let top = s(2152, 0);
        let a = s(2167, s(2221, top));
        let end = s(2221, top + s(2370, 0) + 1) + 1;
        let b = if end >= s(2154, 0) {
            s(2006, 0)
        } else {
            s(2167, end)
        };
        // One enormous line isn't a table.
        (a, b.clamp(a, a + SAMPLE))
    }
}
/// Show the editor's text as a table, or as plain text again.
pub unsafe fn dress(d: &Doc) {
    TABLES.with(|t| t.borrow_mut().retain(|t| t.h != d.h));
    let kind = kind(d.path.as_deref()).filter(|_| prefs::get().table);
    let Some(kind) = kind else {
        d.s(SHOW, 0, 0);
        return;
    };
    let end = sample(d.h);
    let mut t = Table {
        h: d.h,
        separator: separator(kind, slice(d.h, 0, end.min(65536))),
        columns: vec![],
    };
    t.measure(0, end);
    let (a, b) = t.seen();
    t.measure(a, b);
    // Wrapped lines have no columns.
    d.s(2268, 0, 0);
    t.show();
    TABLES.with(|v| v.borrow_mut().push(t));
}
/// The editor scrolled, its text changed or its size did.
pub unsafe fn update(h: HWND, edited: bool, zoomed: bool) {
    let taken = TABLES.with(|v| {
        let mut v = v.borrow_mut();
        let i = v.iter().position(|t| t.h == h)?;
        Some(v.swap_remove(i))
    });
    let Some(mut t) = taken else { return };
    // A small file is measured again, so its columns can also get narrower.
    let end = send(h, 2006, 0, 0) as usize;
    let old = t.columns.clone();
    if zoomed || edited && end <= SAMPLE / 4 {
        t.columns.clear();
        let end = sample(h);
        t.measure(0, end);
    }
    let (a, b) = t.seen();
    t.measure(a, b);
    if t.columns != old {
        t.show();
    }
    TABLES.with(|v| v.borrow_mut().push(t));
}
#[cfg(test)]
mod tests {
    use super::*;
    fn split(line: &str, s: u8) -> Vec<String> {
        let text = |c: &[u8]| String::from_utf8_lossy(c).into_owned();
        cells(line.as_bytes(), s).map(text).collect()
    }
    #[test]
    fn splits_lines() {
        assert_eq!(split("a,,c", b','), ["a", "", "c"]);
        assert_eq!(split("a,\"b,c\",d", b','), ["a", "\"b,c\"", "d"]);
        assert_eq!(split("\"a\"\",b\",c", b','), ["\"a\"\",b\"", "c"]);
        // A quote inside a cell is only text.
        assert_eq!(split("5\" pipe,x", b','), ["5\" pipe", "x"]);
        assert_eq!(split("", b','), [""]);
    }
    #[test]
    fn finds_the_separator() {
        assert_eq!(separator("CSV", b"a,b\n1,2"), b',');
        assert_eq!(separator("CSV", b"a;b;c\r\n1,5;2,5;3,5"), b';');
        assert_eq!(separator("CSV", b"a\tb\n1\t2"), b'\t');
        assert_eq!(separator("CSV", b"one\ntwo"), b',');
        assert_eq!(separator("TSV", b"a,b"), b'\t');
    }
    #[test]
    fn finds_the_widest_cells() {
        let v = widest("a,bbb\nccc,d,e".as_bytes(), b',', &[(1, 9)]);
        assert_eq!(v, [(3, &b"ccc"[..]), (3, b"bbb"), (1, b"e")]);
        assert_eq!(length("日本".as_bytes()), 4);
    }
}
