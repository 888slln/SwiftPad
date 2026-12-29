//! Keeps track of what changed in a text since a copy of it was stored, so that
//! only those parts have to be written while someone is typing.
use std::ops::Range;

const HEAD: &str = "SwiftPad edits 1";
/// With more changed places than this, storing the whole text again is simpler.
const MOST: usize = 2000;

/// `now` in the text took the place of `was` in the copy.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    now: Range<usize>,
    was: Range<usize>,
}
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    /// Length of the copy.
    len: usize,
    parts: Vec<Part>,
    /// There were too many to follow.
    lost: bool,
}
impl Changes {
    pub fn since(len: usize) -> Self {
        Self {
            len,
            ..Default::default()
        }
    }
    /// Where a place that didn't change is in the copy. `i` parts are before it.
    fn before(&self, at: usize, i: usize) -> usize {
        match i.checked_sub(1).map(|i| &self.parts[i]) {
            Some(p) => at - p.now.end + p.was.end,
            None => at,
        }
    }
    fn check(&mut self) {
        if self.parts.len() > MOST {
            self.lost = true;
            self.parts = vec![];
        }
    }
    pub fn insert(&mut self, at: usize, n: usize) {
        if self.lost {
            return;
        }
        let i = self.parts.partition_point(|p| p.now.end < at);
        if self.parts.get(i).is_some_and(|p| p.now.start <= at) {
            self.parts[i].now.end += n;
        } else {
            let was = self.before(at, i);
            let part = Part {
                now: at..at + n,
                was: was..was,
            };
            self.parts.insert(i, part);
        }
        for p in &mut self.parts[i + 1..] {
            p.now = p.now.start + n..p.now.end + n;
        }
        self.check();
    }
    pub fn delete(&mut self, at: usize, n: usize) {
        if self.lost {
            return;
        }
        let end = at + n;
        let i = self.parts.partition_point(|p| p.now.end < at);
        let j = i + self.parts[i..].partition_point(|p| p.now.start <= end);
        // Everything it touches becomes one part.
        let (first, last) = match self.parts[i..j] {
            [] => (None, None),
            [ref a, .., ref b] => (Some(a), Some(b)),
            [ref a] => (Some(a), Some(a)),
        };
        let (start, was) = match first.filter(|p| p.now.start <= at) {
            Some(p) => (p.now.start, p.was.start),
            None => (at, self.before(at, i)),
        };
        let (end, was_end) = match last.filter(|p| p.now.end >= end) {
            Some(p) => (p.now.end, p.was.end),
            None => (end, self.before(end, j)),
        };
        let part = Part {
            now: start..end - n,
            was: was..was_end,
        };
        self.parts.splice(i..j, [part]);
        for p in &mut self.parts[i + 1..] {
            p.now = p.now.start - n..p.now.end - n;
        }
        self.check();
    }
    /// About how much there is to write. None if it isn't known.
    pub fn size(&self) -> Option<usize> {
        let sum = self.parts.iter().map(|p| p.now.len() + 24).sum();
        (!self.lost).then_some(sum)
    }
    pub fn write(&self, mut text: impl FnMut(Range<usize>, &mut Vec<u8>)) -> Vec<u8> {
        let mut out = format!("{HEAD}\t{}\t{}\n", self.len, self.parts.len()).into_bytes();
        for p in &self.parts {
            out.extend(format!("{}\t{}\t{}\n", p.was.start, p.was.end, p.now.len()).bytes());
            text(p.now.clone(), &mut out);
        }
        out.extend(b"end\n");
        out
    }
    /// Put stored changes into the copy they belong to. None if they don't fit.
    pub fn apply(copy: &[u8], file: &[u8]) -> Option<(Vec<u8>, Self)> {
        let mut rest = file;
        let mut line = || {
            let n = rest.iter().take(100).position(|&b| b == b'\n')?;
            let (line, more) = rest.split_at(n);
            rest = &more[1..];
            std::str::from_utf8(line).ok()
        };
        let mut head = line()?.split('\t');
        if head.next() != Some(HEAD) || head.next()?.parse() != Ok(copy.len()) {
            return None;
        }
        let count: usize = head.next()?.parse().ok()?;
        let mut out = Vec::with_capacity(copy.len() + file.len());
        let mut changes = Self::since(copy.len());
        let mut at = 0;
        for _ in 0..count {
            let (line, more) = rest.split_at(rest.iter().take(100).position(|&b| b == b'\n')?);
            let v: Vec<usize> = std::str::from_utf8(line)
                .ok()?
                .split('\t')
                .map_while(|n| n.parse().ok())
                .collect();
            let [start, end, n] = v[..] else { return None };
            if start < at || end < start || end > copy.len() || n > more.len() - 1 {
                return None;
            }
            out.extend(&copy[at..start]);
            let from = out.len();
            out.extend(&more[1..1 + n]);
            changes.parts.push(Part {
                now: from..out.len(),
                was: start..end,
            });
            rest = &more[1 + n..];
            at = end;
        }
        if rest != b"end\n" {
            return None;
        }
        out.extend(&copy[at..]);
        Some((out, changes))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Dice;

    #[test]
    fn stored_changes_give_the_same_text() {
        let mut dice = Dice(5);
        for _ in 0..3000 {
            let copy: Vec<u8> = (0..dice.roll(80))
                .map(|_| b'a' + dice.roll(20) as u8)
                .collect();
            let mut text = copy.clone();
            let mut changes = Changes::since(copy.len());
            for _ in 0..dice.roll(25) {
                let at = dice.roll(text.len() + 1);
                if dice.roll(2) == 0 {
                    let new: Vec<u8> = (0..1 + dice.roll(6))
                        .map(|_| b'0' + dice.roll(10) as u8)
                        .collect();
                    text.splice(at..at, new.iter().copied());
                    changes.insert(at, new.len());
                } else {
                    let n = dice.roll(text.len() - at + 1).min(12);
                    text.drain(at..at + n);
                    changes.delete(at, n);
                }
                let file = changes.write(|r, out| out.extend(&text[r]));
                let (same, again) = Changes::apply(&copy, &file).unwrap();
                assert_eq!(same, text);
                assert_eq!(again, changes);
                // A file that was cut short isn't used.
                assert_eq!(Changes::apply(&copy, &file[..dice.roll(file.len())]), None);
            }
            assert!(changes.size().unwrap() < 26 * 32);
        }
        assert_eq!(
            Changes::apply(b"other", b"SwiftPad edits 1\t4\t0\nend\n"),
            None
        );
    }
    #[test]
    fn too_many_places() {
        let mut changes = Changes::since(100_000);
        for i in 0..MOST {
            changes.insert(i * 10, 1);
        }
        assert!(changes.size().is_some());
        changes.insert(99_000, 1);
        assert_eq!(changes.size(), None);
    }
}
