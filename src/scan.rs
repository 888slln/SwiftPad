//! Fast search for plain text. It finds exactly what the editor's own search
//! finds, but looks at 16 characters at a time.
#[cfg(target_arch = "aarch64")]
use arm::*;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// The few instructions used here, for Arm processors.
#[cfg(target_arch = "aarch64")]
mod arm {
    use std::arch::aarch64::*;
    pub unsafe fn _mm_loadu_si128(p: *const u8) -> uint8x16_t {
        vld1q_u8(p)
    }
    pub unsafe fn _mm_set1_epi8(b: i8) -> uint8x16_t {
        vdupq_n_u8(b as u8)
    }
    pub unsafe fn _mm_cmpeq_epi8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
        vceqq_u8(a, b)
    }
    pub unsafe fn _mm_or_si128(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
        vorrq_u8(a, b)
    }
    pub unsafe fn _mm_and_si128(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
        vandq_u8(a, b)
    }
    /// The highest bit of each byte.
    pub unsafe fn _mm_movemask_epi8(a: uint8x16_t) -> i32 {
        const PLACE: [i8; 16] = [-7, -6, -5, -4, -3, -2, -1, 0, -7, -6, -5, -4, -3, -2, -1, 0];
        let high = vandq_u8(a, vdupq_n_u8(0x80));
        let bits = vshlq_u8(high, vld1q_s8(PLACE.as_ptr()));
        vaddv_u8(vget_low_u8(bits)) as i32 | (vaddv_u8(vget_high_u8(bits)) as i32) << 8
    }
}

/// Files are searched in pieces of about this size.
const STEP: usize = 256 * 1024;

pub struct Needle {
    text: Vec<u8>,
    /// 0x20 for letters when capitals don't matter, otherwise 0.
    fold: Vec<u8>,
    word: bool,
    /// The needle can be compared byte by byte in any UTF-8 text.
    exact: bool,
}
/// Classes the editor uses to tell where a word starts and ends.
fn class(b: u8) -> u8 {
    match b {
        b'\r' | b'\n' => 0,
        0..=b' ' => 1,
        _ if b.is_ascii_alphanumeric() || b == b'_' => 2,
        _ => 3,
    }
}
fn edge(inside: u8, outside: u8) -> bool {
    class(inside) > 1 && class(inside) != class(outside)
}
/// How far the text is plain ASCII.
pub fn ascii(text: &[u8]) -> usize {
    // Every 64-bit processor has these instructions.
    let mut i = 0;
    unsafe {
        while i + 16 <= text.len() {
            let bits = _mm_movemask_epi8(_mm_loadu_si128(text.as_ptr().add(i).cast()));
            if bits != 0 {
                return i + bits.trailing_zeros() as usize;
            }
            i += 16;
        }
    }
    text[i..]
        .iter()
        .position(|&b| b >= 0x80)
        .map_or(text.len(), |n| i + n)
}
/// Where the next line break is.
pub fn line_end(text: &[u8]) -> Option<usize> {
    let mut i = 0;
    unsafe {
        let (cr, lf) = (_mm_set1_epi8(13), _mm_set1_epi8(10));
        while i + 16 <= text.len() {
            let x = _mm_loadu_si128(text.as_ptr().add(i).cast());
            let x = _mm_or_si128(_mm_cmpeq_epi8(x, cr), _mm_cmpeq_epi8(x, lf));
            let bits = _mm_movemask_epi8(x);
            if bits != 0 {
                return Some(i + bits.trailing_zeros() as usize);
            }
            i += 16;
        }
    }
    let rest = text[i..].iter().position(|b| matches!(b, b'\r' | b'\n'))?;
    Some(i + rest)
}
/// How many line breaks there are. Windows ones count once.
pub fn breaks(text: &[u8]) -> usize {
    let (mut i, mut n) = (0, 0);
    unsafe {
        let (cr, lf) = (_mm_set1_epi8(13), _mm_set1_epi8(10));
        while i + 17 <= text.len() {
            let x = _mm_loadu_si128(text.as_ptr().add(i).cast());
            let y = _mm_loadu_si128(text.as_ptr().add(i + 1).cast());
            let cr = _mm_movemask_epi8(_mm_cmpeq_epi8(x, cr));
            let after = _mm_movemask_epi8(_mm_cmpeq_epi8(y, lf));
            let lf = _mm_movemask_epi8(_mm_cmpeq_epi8(x, lf));
            n += (lf | cr & !after).count_ones() as usize;
            i += 16;
        }
    }
    let rest = &text[i..];
    n + (0..rest.len())
        .filter(|&i| rest[i] == b'\n' || rest[i] == b'\r' && rest.get(i + 1) != Some(&b'\n'))
        .count()
}
impl Needle {
    /// None when only the editor's own search can look for this text.
    pub fn new(text: &[u8], case: bool, word: bool) -> Option<Self> {
        let plain = text.is_ascii();
        if text.is_empty() || text.contains(&b'\n') || text.contains(&b'\r') {
            return None;
        }
        if !plain && (!case || word) {
            return None;
        }
        let fold: Vec<u8> = text
            .iter()
            .map(|b| {
                if !case && b.is_ascii_alphabetic() {
                    0x20
                } else {
                    0
                }
            })
            .collect();
        Some(Self {
            text: text.iter().zip(&fold).map(|(b, f)| b | f).collect(),
            exact: case && !word,
            fold,
            word,
        })
    }
    fn same(&self, at: &[u8]) -> bool {
        self.text
            .iter()
            .zip(&self.fold)
            .zip(at)
            .all(|((t, f), b)| b | f == *t)
    }
    fn fits(&self, text: &[u8], at: usize) -> bool {
        let end = at + self.text.len();
        self.same(&text[at..end])
            && (!self.word
                || edge(text[at], if at > 0 { text[at - 1] } else { b' ' })
                    && edge(text[end - 1], *text.get(end).unwrap_or(&b' ')))
    }
    /// The first match that starts at or after `from`.
    pub fn find(&self, text: &[u8], from: usize) -> Option<usize> {
        let n = self.text.len();
        let stop = (text.len() + 1).checked_sub(n)?;
        let mut i = from;
        unsafe {
            let set = |b: u8| _mm_set1_epi8(b as i8);
            let (a, fa) = (set(self.text[0]), set(self.fold[0]));
            let (z, fz) = (set(self.text[n - 1]), set(self.fold[n - 1]));
            // Compare the first and the last character in 16 places at once.
            while i + 16 <= stop {
                let p = text.as_ptr().add(i);
                let x = _mm_loadu_si128(p.cast());
                let y = _mm_loadu_si128(p.add(n - 1).cast());
                let x = _mm_cmpeq_epi8(_mm_or_si128(x, fa), a);
                let y = _mm_cmpeq_epi8(_mm_or_si128(y, fz), z);
                let mut bits = _mm_movemask_epi8(_mm_and_si128(x, y)) as u32;
                while bits != 0 {
                    let at = i + bits.trailing_zeros() as usize;
                    if self.fits(text, at) {
                        return Some(at);
                    }
                    bits &= bits - 1;
                }
                i += 16;
            }
        }
        (i..stop).find(|&at| self.fits(text, at))
    }
    pub fn len(&self) -> usize {
        self.text.len()
    }
    /// Visit the matches in `text` in order until `f` returns false. `text` has to
    /// start and end at the edge of a line. Lines this can't compare by itself, such
    /// as `é` when capitals don't matter, go to `other`, which returns false to stop.
    pub fn each(
        &self,
        text: &[u8],
        mut f: impl FnMut(usize) -> bool,
        mut other: impl FnMut(usize, usize) -> bool,
    ) {
        let line = |b: &u8| matches!(b, b'\n' | b'\r');
        let mut at = 0;
        let mut step = STEP;
        while at < text.len() {
            // Take whole lines, up to the first one that isn't plain ASCII.
            let mut end = text.len();
            let mut odd = false;
            if !self.exact {
                let part = at.saturating_add(step).min(end);
                let n = at + ascii(&text[at..part]);
                odd = n < part;
                if n < end {
                    end = text[at..n]
                        .iter()
                        .rposition(line)
                        .map_or(at, |i| at + i + 1);
                }
            }
            if !odd && end == at {
                // One line is longer than the piece.
                step *= 2;
                continue;
            }
            let mut pos = at;
            while let Some(hit) = self.find(&text[..end], pos) {
                if !f(hit) {
                    return;
                }
                pos = hit + self.len();
            }
            if !odd {
                at = end;
                step = STEP;
                continue;
            }
            // Go on until there is some plain text again, then to the end of that line.
            let mut stop = end;
            loop {
                let part = (stop + 4096).min(text.len());
                let n = stop + ascii(&text[stop..part]);
                if n == part {
                    break;
                }
                stop = n + 1;
            }
            stop = stop.max(end + 1);
            stop = text[stop..]
                .iter()
                .position(line)
                .map_or(text.len(), |i| stop + i + 1);
            if !other(end, stop) {
                return;
            }
            at = stop;
        }
    }
}

/// Small and repeatable, so a failure can be looked at again.
#[cfg(test)]
pub struct Dice(pub u64);
#[cfg(test)]
impl Dice {
    pub fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    pub fn text(&mut self, most: usize, odd: bool) -> String {
        let parts = [
            "a", "b", "A", "B", "ab", "aB", " ", "_", ".", "\t", "\n", "\r\n", "\r", "s", "K", "é",
            "\u{212a}", "ſ", "ß", "漢", "🌳", "É",
        ];
        let kinds = if odd { parts.len() } else { 15 };
        (0..self.roll(most))
            .map(|_| parts[self.roll(kinds)])
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_a_plain_search_finds() {
        let mut dice = Dice(7);
        for _ in 0..20_000 {
            let text = dice.text(90, true);
            let q = dice.text(5, true);
            let Some(n) = Needle::new(q.as_bytes(), true, false) else {
                continue;
            };
            let from = dice.roll(text.len() + 2);
            let want = (from..(text.len() + 1).saturating_sub(q.len()))
                .find(|&i| text.as_bytes()[i..].starts_with(q.as_bytes()));
            assert_eq!(n.find(text.as_bytes(), from), want, "{q:?} in {text:?}");
        }
        assert_eq!(ascii(&[b'x'; 100]), 100);
        assert_eq!(ascii("0123456789abcdefghé".as_bytes()), 18);
        assert_eq!(line_end(b"0123456789abcdefgh\r\n"), Some(18));
        assert_eq!(line_end(b"none"), None);
        for _ in 0..5000 {
            let text = dice.text(90, true);
            let want = text.replace("\r\n", "\n").matches(['\r', '\n']).count();
            assert_eq!(breaks(text.as_bytes()), want, "{text:?}");
        }
    }
    #[test]
    fn long_text_is_covered_completely() {
        // Pieces end between lines, and odd lines are passed on exactly once.
        for line in ["word here\n", "word é here\n", "wo\nword\r\nplain\n"] {
            let text = line.repeat(3 * STEP / line.len());
            let n = Needle::new(b"WORD", false, true).unwrap();
            let (mut hits, mut seen) = (0, 0);
            n.each(
                text.as_bytes(),
                |_| {
                    hits += 1;
                    true
                },
                |a, b| {
                    seen += text[a..b].matches("word").count();
                    true
                },
            );
            assert_eq!(hits + seen, text.matches("word").count());
        }
        let long = "word ".repeat(STEP);
        let n = Needle::new(b"word", false, false).unwrap();
        let mut hits = 0;
        n.each(
            long.as_bytes(),
            |_| {
                hits += 1;
                true
            },
            |_, _| panic!("plain text"),
        );
        assert_eq!(hits, STEP);
    }
}
