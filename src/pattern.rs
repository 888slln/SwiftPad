//! Regular expressions, and the text that takes the place of a match. A pattern is
//! tried line by line, and the time that takes only grows with the length of the line.
//! One that asks for line breaks goes through the whole text, with a limit on the work.
use super::scan::Needle;

/// The longest program a pattern may turn into, and how deep groups may go.
const MOST: usize = 20_000;
const DEEP: usize = 100;
/// Steps for one line when a pattern looks around or refers back to a group. Those are
/// the ones that can't be kept short in another way.
const STEPS: usize = 2_000_000;
/// Steps for a whole text, and how many ways to go on may wait at once.
const TOTAL: usize = 200_000_000;
const WAITING: usize = 4_000_000;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Digit,
    Word,
    Space,
}
fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}
impl Kind {
    fn has(self, c: char) -> bool {
        match self {
            Kind::Digit => c.is_ascii_digit(),
            Kind::Word => is_word(c),
            Kind::Space => c.is_whitespace(),
        }
    }
}
/// The same letter without its case. Only pairs of plain letters and pairs of other
/// letters belong together, as in the rest of the search.
fn fold(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    let mut low = c.to_lowercase();
    match (low.next(), low.next()) {
        (Some(l), None) if !l.is_ascii() => l,
        _ => c,
    }
}
#[derive(Clone, Default, Debug)]
struct Set {
    not: bool,
    ranges: Vec<(char, char)>,
    /// Classes such as `\w`, and whether they are turned around as in `\W`.
    kinds: Vec<(Kind, bool)>,
    /// The answers for ASCII, worked out once.
    ascii: u128,
}
impl Set {
    fn test(&self, c: char, case: bool) -> bool {
        let within = |c: char| self.ranges.iter().any(|r| r.0 <= c && c <= r.1);
        let hit = within(c)
            || self.kinds.iter().any(|k| k.0.has(c) != k.1)
            || !case && {
                let low = fold(c);
                let mut up = low.to_uppercase();
                within(low) || up.next().is_some_and(|u| up.next().is_none() && within(u))
            };
        hit != self.not
    }
    fn finish(mut self, case: bool) -> Self {
        for i in 0..128u8 {
            if self.test(i as char, case) {
                self.ascii |= 1 << i;
            }
        }
        self
    }
    fn has(&self, c: char, case: bool) -> bool {
        if c.is_ascii() {
            self.ascii >> c as u32 & 1 != 0
        } else {
            self.test(c, case)
        }
    }
}
#[derive(Clone, Debug)]
enum Node {
    Char(char),
    Any,
    Set(Set),
    /// Any kind of line break.
    Break,
    Begin,
    End,
    Edge(bool),
    Back(usize),
    All(Vec<Node>),
    Either(Vec<Node>),
    Group(Box<Node>, Option<usize>),
    Repeat(Box<Node>, usize, Option<usize>, bool),
    Ahead(Box<Node>, bool),
    Behind(Box<Node>, bool),
}
#[derive(Debug)]
enum Op {
    Char(char),
    Any,
    Set(Set),
    Break,
    Begin,
    End,
    Edge(bool),
    Back(usize),
    Save(usize),
    /// Try the first way, then the other. The last number tells the splits apart.
    Split(usize, usize, usize),
    Jump(usize),
    /// Remember where a round of a loop starts, and leave the loop when a round
    /// didn't get anywhere.
    Mark(usize),
    Moved(usize),
    /// The rest up to the matching `Found` has to fit here, or must not. Then go on
    /// at the given place.
    Ahead(bool, usize),
    /// The same for what comes before, which has to end at the place in a slot.
    Behind(bool, usize, usize),
    Until(usize),
    Found,
}
type Rest<'a> = std::iter::Peekable<std::str::Chars<'a>>;
/// At least and at most.
type Count = (usize, Option<usize>);
struct Parser<'a> {
    rest: Rest<'a>,
    groups: usize,
    depth: usize,
    case: bool,
    /// Groups that aren't closed yet, and whether anything refers back to one.
    open: Vec<usize>,
    back: bool,
    /// Whether it asks for a line break somewhere.
    across: bool,
}
type Parsed<T> = Result<T, String>;
const NOTHING: &str = "There's nothing to repeat before *, +, ? or {.";
impl<'a> Parser<'a> {
    fn take(&mut self, c: char) -> bool {
        self.rest.next_if_eq(&c).is_some()
    }
    fn either(&mut self) -> Parsed<Node> {
        self.depth += 1;
        if self.depth > DEEP {
            return Err("There are too many groups inside each other.".into());
        }
        let mut ways = vec![self.all()?];
        while self.take('|') {
            ways.push(self.all()?);
        }
        self.depth -= 1;
        Ok(if ways.len() == 1 {
            ways.remove(0)
        } else {
            Node::Either(ways)
        })
    }
    fn all(&mut self) -> Parsed<Node> {
        let mut parts = vec![];
        while let Some(&c) = self.rest.peek() {
            if matches!(c, '|' | ')') {
                break;
            }
            self.rest.next();
            let mut part = self.one(c)?;
            let place = matches!(
                part,
                Node::Begin | Node::End | Node::Edge(_) | Node::Ahead(..) | Node::Behind(..)
            );
            // More than one count is fine: `a{2}{3}` is six of them.
            let mut counts = 0;
            while let Some((min, max)) = self.times() {
                counts += 1;
                if place || counts > DEEP {
                    return Err(NOTHING.into());
                }
                if max.is_some_and(|m| m < min) {
                    return Err("In { } the smaller number comes first.".into());
                }
                let greedy = !self.take('?');
                part = Node::Repeat(Box::new(part), min, max, greedy);
            }
            parts.push(part);
        }
        Ok(Node::All(parts))
    }
    /// How often the part before may come, if that is given.
    fn times(&mut self) -> Option<Count> {
        let count = match self.rest.peek()? {
            '*' => (0, None),
            '+' => (1, None),
            '?' => (0, Some(1)),
            '{' => {
                let mut rest = self.rest.clone();
                rest.next();
                let (count, rest) = Self::braces(rest)?;
                self.rest = rest;
                return Some(count);
            }
            _ => return None,
        };
        self.rest.next();
        Some(count)
    }
    /// What `{2}`, `{2,}` or `{2,5}` says, and the pattern after it. The { is already
    /// behind `from`. None for anything else, which is ordinary text.
    fn braces(mut from: Rest<'a>) -> Option<(Count, Rest<'a>)> {
        let number = |rest: &mut Rest| {
            let mut n = None;
            while let Some(d) = rest.peek().and_then(|c| c.to_digit(10)) {
                n = Some((n.unwrap_or(0) * 10 + d as usize).min(MOST));
                rest.next();
            }
            n
        };
        let min = number(&mut from)?;
        let max = if from.next_if_eq(&',').is_some() {
            number(&mut from)
        } else {
            Some(min)
        };
        from.next_if_eq(&'}')?;
        Some(((min, max), from))
    }
    fn one(&mut self, c: char) -> Parsed<Node> {
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Begin,
            '$' => Node::End,
            '(' => self.group()?,
            '[' => Node::Set(self.set()?),
            '\\' => self.escape()?,
            '*' | '+' | '?' => return Err(NOTHING.into()),
            '{' if Self::braces(self.rest.clone()).is_some() => return Err(NOTHING.into()),
            c => Node::Char(c),
        })
    }
    fn group(&mut self) -> Parsed<Node> {
        let mut number = None;
        let mut around = None;
        if self.take('?') {
            let behind = self.take('<');
            around = match self.rest.next() {
                Some(':') if !behind => None,
                Some('=') => Some((behind, true)),
                Some('!') => Some((behind, false)),
                _ => return Err("After (? comes one of :, =, !, <= or <!.".into()),
            };
        } else {
            self.groups += 1;
            number = Some(self.groups);
            self.open.push(self.groups);
        }
        let inside = Box::new(self.either()?);
        if !self.take(')') {
            return Err("A ( has no closing ).".into());
        }
        if number.is_some() {
            self.open.pop();
        }
        Ok(match around {
            Some((true, want)) => Node::Behind(inside, want),
            Some((false, want)) => Node::Ahead(inside, want),
            None => Node::Group(inside, number),
        })
    }
    fn code(&mut self, digits: usize) -> Parsed<char> {
        let mut n = 0;
        for _ in 0..digits {
            let d = self.rest.next().and_then(|c| c.to_digit(16));
            n = n * 16 + d.ok_or("\\x needs 2 and \\u needs 4 hexadecimal digits.")?;
        }
        char::from_u32(n).ok_or("That \\u number isn't a character.".into())
    }
    /// A character after a backslash that means one other character.
    fn plain(&mut self, c: char) -> Parsed<char> {
        Ok(match c {
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            'f' => '\x0c',
            'v' => '\x0b',
            '0' => '\0',
            'x' => self.code(2)?,
            'u' => self.code(4)?,
            c if c.is_ascii_alphanumeric() => {
                return Err(format!("\\{c} has no meaning here."));
            }
            c => c,
        })
    }
    fn kind(c: char) -> Option<(Kind, bool)> {
        let kind = match c.to_ascii_lowercase() {
            'd' => Kind::Digit,
            'w' => Kind::Word,
            's' => Kind::Space,
            _ => return None,
        };
        Some((kind, c.is_ascii_uppercase()))
    }
    fn escape(&mut self) -> Parsed<Node> {
        let c = self
            .rest
            .next()
            .ok_or("The \\ at the end needs a character after it.")?;
        if let Some(kind) = Self::kind(c) {
            let set = Set {
                kinds: vec![kind],
                ..Default::default()
            };
            return Ok(Node::Set(set.finish(self.case)));
        }
        Ok(match c {
            'b' => Node::Edge(true),
            'B' => Node::Edge(false),
            'n' | 'R' => {
                self.across = true;
                Node::Break
            }
            'h' => {
                let set = Set {
                    ranges: vec![('\t', '\t'), (' ', ' ')],
                    ..Default::default()
                };
                Node::Set(set.finish(self.case))
            }
            '1'..='9' => {
                let n = c as usize - '0' as usize;
                if n > self.groups || self.open.contains(&n) {
                    return Err(format!("There's no group {n} before \\{n}."));
                }
                self.back = true;
                Node::Back(n)
            }
            c => {
                self.across |= c == 'r';
                Node::Char(self.plain(c)?)
            }
        })
    }
    fn set(&mut self) -> Parsed<Set> {
        const OPEN: &str = "A [ has no closing ].";
        let mut set = Set {
            not: self.take('^'),
            ..Default::default()
        };
        loop {
            let c = self.rest.next().ok_or(OPEN)?;
            if c == ']' {
                let line = |r: &(char, char)| r.0 == '\n';
                if set.ranges.iter().any(line) {
                    set.ranges.push(('\r', '\r'));
                    self.across |= !set.not;
                }
                return Ok(set.finish(self.case));
            }
            let Some(from) = self.member(c, &mut set)? else {
                continue;
            };
            // A dash at the end is only a dash.
            let mut ahead = self.rest.clone();
            if ahead.next() != Some('-') || matches!(ahead.next(), None | Some(']')) {
                set.ranges.push((from, from));
                continue;
            }
            self.rest.next();
            let c = self.rest.next().ok_or(OPEN)?;
            match self.member(c, &mut set)? {
                Some(to) if from <= to => set.ranges.push((from, to)),
                Some(_) => {
                    return Err("A range such as a-z starts with the lower character.".into())
                }
                None => return Err("A range such as a-z needs one character on each side.".into()),
            }
        }
    }
    /// One character inside [ ]. None if it was a whole class.
    fn member(&mut self, c: char, set: &mut Set) -> Parsed<Option<char>> {
        if c == '[' && self.rest.peek() == Some(&':') {
            let name: String = self
                .rest
                .clone()
                .skip(1)
                .take_while(|&c| c != ':')
                .collect();
            let mut after = self.rest.clone().skip(name.chars().count() + 2);
            if after.next() == Some(']') {
                let ranges: &[(char, char)] = match name.as_str() {
                    "digit" => &[('0', '9')],
                    "xdigit" => &[('0', '9'), ('a', 'f'), ('A', 'F')],
                    "blank" => &[(' ', ' '), ('\t', '\t')],
                    "punct" => &[('!', '/'), (':', '@'), ('[', '`'), ('{', '~')],
                    "lower" => &[('a', 'z')],
                    "upper" => &[('A', 'Z')],
                    "alpha" => &[('a', 'z'), ('A', 'Z')],
                    "alnum" => &[('0', '9'), ('a', 'z'), ('A', 'Z')],
                    "space" => {
                        set.kinds.push((Kind::Space, false));
                        &[]
                    }
                    _ => return Err(format!("[:{name}:] isn't a known class.")),
                };
                set.ranges.extend(ranges);
                self.rest
                    .by_ref()
                    .take(name.chars().count() + 3)
                    .for_each(drop);
                return Ok(None);
            }
        }
        if c != '\\' {
            return Ok(Some(c));
        }
        let c = self.rest.next().ok_or("A [ has no closing ].")?;
        if let Some(kind) = Self::kind(c) {
            set.kinds.push(kind);
            return Ok(None);
        }
        if c == 'b' {
            return Ok(Some('\x08'));
        }
        self.plain(c).map(Some)
    }
}
/// The first bytes a match can start with. False when it could also be empty.
fn starts(node: &Node, case: bool, to: &mut [bool; 256]) -> bool {
    let mut add = |c: char| {
        if c.is_ascii() {
            to[c as usize] = true;
            if !case {
                to[c.to_ascii_lowercase() as usize] = true;
                to[c.to_ascii_uppercase() as usize] = true;
            }
        } else {
            to[128..].fill(true);
        }
    };
    match node {
        Node::Char(c) => add(*c),
        Node::Break => ['\r', '\n'].into_iter().for_each(add),
        Node::Any | Node::Back(_) | Node::Ahead(..) | Node::Behind(..) => {
            to.fill(true);
            return matches!(node, Node::Any);
        }
        Node::Set(s) => {
            for i in 0..128u8 {
                to[i as usize] |= s.has(i as char, case);
            }
            to[128..].fill(true);
        }
        Node::Begin | Node::End | Node::Edge(_) => return false,
        Node::All(parts) => return parts.iter().any(|p| starts(p, case, to)),
        Node::Either(ways) => {
            // All of them count, so this can't stop at the first.
            return ways.iter().filter(|w| !starts(w, case, to)).count() == 0;
        }
        Node::Group(inside, _) => return starts(inside, case, to),
        Node::Repeat(inside, min, max, _) => {
            return *max != Some(0) && starts(inside, case, to) && *min > 0;
        }
    }
    true
}
/// The longest plain text that is part of every match.
fn literal(node: &Node, case: bool, run: &mut String, best: &mut String) {
    let end = |run: &mut String, best: &mut String| {
        if run.len() > best.len() {
            best.clone_from(run);
        }
        run.clear();
    };
    match node {
        Node::Char(c) if c.is_ascii() || case => run.push(*c),
        Node::Begin | Node::End | Node::Edge(_) => {}
        Node::All(parts) => parts.iter().for_each(|p| literal(p, case, run, best)),
        Node::Group(inside, _) => literal(inside, case, run, best),
        Node::Repeat(inside, min, ..) if *min > 0 => {
            // Once for certain, but more may follow.
            literal(inside, case, run, best);
            end(run, best);
        }
        _ => end(run, best),
    }
}
pub struct Pattern {
    ops: Vec<Op>,
    case: bool,
    /// Whether it goes through the text as a whole instead of line by line, and
    /// whether a dot fits a line break then.
    pub across: bool,
    dot: bool,
    /// How many groups it has, and whether to note where they are.
    pub groups: usize,
    pub note: bool,
    splits: usize,
    /// Places to remember: two for each group, then one for each loop.
    slots: usize,
    /// Parts written so far, also empty ones.
    size: usize,
    /// Whether a line can be searched without going over the same place twice.
    simple: bool,
    first: Option<Box<[bool; 256]>>,
    needle: Option<Needle>,
}
/// What a search needs while it runs. Kept from line to line.
#[derive(Default)]
pub struct Room {
    seen: Vec<u64>,
    todo: Vec<Todo>,
    slots: Vec<usize>,
    steps: usize,
    /// Set when a search took too long and stopped.
    pub gave_up: bool,
}
enum Todo {
    Go(usize, usize),
    /// Put back what a slot was before.
    Back(usize, usize),
}
const NONE: usize = usize::MAX;
/// One match, and what its groups hold.
#[derive(Clone, Copy)]
pub struct Found<'a> {
    pub a: usize,
    pub b: usize,
    /// The text that was searched, where it starts, and the places in it.
    text: &'a str,
    start: usize,
    slots: &'a [usize],
}
impl<'a> Found<'a> {
    pub fn new(a: usize, b: usize, text: &'a str) -> Self {
        let slots = &[];
        Self {
            a,
            b,
            text,
            start: a,
            slots,
        }
    }
    /// Whether it says nothing about groups.
    pub fn is_plain(&self) -> bool {
        self.slots.is_empty()
    }
    /// The same match in a longer text that starts `by` earlier.
    pub fn moved(self, by: usize) -> Self {
        Self {
            a: self.a + by,
            b: self.b + by,
            start: self.start + by,
            ..self
        }
    }
    /// Group 0 is the whole match.
    fn group(&self, n: usize) -> &'a str {
        if n == 0 {
            let (a, b) = (self.a - self.start, self.b - self.start);
            return self.text.get(a..b).unwrap_or("");
        }
        match self.slots.get(n * 2..n * 2 + 2) {
            Some(&[a, b]) if a != NONE && b != NONE => &self.text[a..b],
            _ => "",
        }
    }
}
struct Text<'a>(&'a str);
impl Text<'_> {
    fn at(&self, i: usize) -> Option<(char, usize)> {
        let b = *self.0.as_bytes().get(i)?;
        if b < 128 {
            return Some((b as char, i + 1));
        }
        let c = self.0[i..].chars().next()?;
        Some((c, i + c.len_utf8()))
    }
    /// Whether a line starts here, and whether one ends here.
    fn begins(&self, i: usize) -> bool {
        let b = self.0.as_bytes();
        i == 0 || b[i - 1] == b'\n' || b[i - 1] == b'\r' && b.get(i) != Some(&b'\n')
    }
    fn ends(&self, i: usize) -> bool {
        let b = self.0.as_bytes();
        match b.get(i) {
            Some(b'\n') => i == 0 || b[i - 1] != b'\r',
            c => matches!(c, None | Some(b'\r')),
        }
    }
    fn edge(&self, i: usize) -> bool {
        let before = self.0[..i].chars().next_back().is_some_and(is_word);
        before != self.at(i).is_some_and(|c| is_word(c.0))
    }
}
impl Pattern {
    /// The error is a sentence for the user.
    pub fn new(text: &str, case: bool, dot: bool) -> Result<Self, String> {
        let (node, p) = Self::parse(text, case)?;
        let across = p.across || dot;
        let mut new = Self {
            ops: vec![],
            case,
            across,
            dot,
            groups: p.groups,
            note: false,
            splits: 0,
            slots: (p.groups + 1) * 2,
            size: 0,
            simple: !p.back && !across,
            first: None,
            needle: None,
        };
        new.emit(&node)?;
        new.ops.push(Op::Found);
        let mut first = Box::new([false; 256]);
        if starts(&node, case, &mut first) && !first.iter().all(|b| *b) {
            new.first = Some(first);
        }
        let (mut run, mut best) = Default::default();
        literal(&Node::All(vec![node, Node::Any]), case, &mut run, &mut best);
        new.needle = Needle::new(best.as_bytes(), case, false);
        Ok(new)
    }
    fn parse(text: &str, case: bool) -> Parsed<(Node, Parser<'_>)> {
        let mut p = Parser {
            rest: text.chars().peekable(),
            groups: 0,
            depth: 0,
            case,
            open: vec![],
            back: false,
            across: false,
        };
        let node = p.either()?;
        if p.rest.next().is_some() {
            return Err("A ) has no ( before it.".into());
        }
        Ok((node, p))
    }
    fn split(&mut self) -> usize {
        self.splits += 1;
        self.ops.push(Op::Split(0, 0, self.splits - 1));
        self.ops.len() - 1
    }
    /// Fill in a split: into the loop at `inside`, or on after it.
    fn choose(&mut self, at: usize, inside: usize, after: usize, greedy: bool) {
        if let Op::Split(a, b, _) = &mut self.ops[at] {
            (*a, *b) = if greedy {
                (inside, after)
            } else {
                (after, inside)
            };
        }
    }
    fn emit(&mut self, node: &Node) -> Parsed<()> {
        self.size += 1;
        if self.size > MOST {
            return Err("This pattern is too long.".into());
        }
        match node {
            Node::Char(c) => {
                let c = if self.case { *c } else { fold(*c) };
                self.ops.push(Op::Char(c))
            }
            Node::Any => self.ops.push(Op::Any),
            Node::Break => self.ops.push(Op::Break),
            Node::Set(s) => self.ops.push(Op::Set(s.clone())),
            Node::Begin => self.ops.push(Op::Begin),
            Node::End => self.ops.push(Op::End),
            Node::Edge(want) => self.ops.push(Op::Edge(*want)),
            Node::Back(n) => self.ops.push(Op::Back(*n)),
            Node::All(parts) => {
                for p in parts {
                    self.emit(p)?
                }
            }
            Node::Either(ways) => {
                let mut ends = vec![];
                for (i, way) in ways.iter().enumerate() {
                    if i + 1 == ways.len() {
                        self.emit(way)?;
                        break;
                    }
                    let at = self.split();
                    self.emit(way)?;
                    ends.push(self.ops.len());
                    self.ops.push(Op::Jump(0));
                    self.choose(at, at + 1, self.ops.len(), true);
                }
                let end = self.ops.len();
                ends.into_iter().for_each(|i| self.ops[i] = Op::Jump(end));
            }
            Node::Group(inside, number) => {
                if let Some(n) = number {
                    self.ops.push(Op::Save(n * 2));
                }
                self.emit(inside)?;
                if let Some(n) = number {
                    self.ops.push(Op::Save(n * 2 + 1));
                }
            }
            Node::Repeat(inside, min, max, greedy) => {
                for _ in 0..*min {
                    self.emit(inside)?;
                }
                let slot = self.slots;
                self.slots += 1;
                let mut ends = vec![];
                for _ in 0..max.map_or(1, |m| m - min) {
                    let at = self.split();
                    self.ops.push(Op::Mark(slot));
                    self.emit(inside)?;
                    self.ops.push(Op::Moved(slot));
                    if max.is_none() {
                        self.ops.push(Op::Jump(at));
                    }
                    ends.push(at);
                }
                let end = self.ops.len();
                ends.into_iter()
                    .for_each(|at| self.choose(at, at + 1, end, *greedy));
            }
            Node::Ahead(inside, want) => {
                self.simple = false;
                let at = self.ops.len();
                self.ops.push(Op::Ahead(*want, 0));
                self.emit(inside)?;
                self.ops.push(Op::Found);
                self.ops[at] = Op::Ahead(*want, self.ops.len());
            }
            Node::Behind(inside, want) => {
                self.simple = false;
                let slot = self.slots;
                self.slots += 1;
                let at = self.ops.len();
                self.ops.push(Op::Found);
                self.emit(inside)?;
                self.ops.push(Op::Until(slot));
                self.ops.push(Op::Found);
                self.ops[at] = Op::Behind(*want, slot, self.ops.len());
            }
        }
        Ok(())
    }
    /// Visit every match that starts at `from` or later, until `f` returns false. The
    /// text has to start and end at the edge of a line. After a line break at its end
    /// there is no line to look at.
    pub fn each(&self, text: &str, from: usize, room: &mut Room, f: &mut dyn FnMut(Found) -> bool) {
        let bytes = text.as_bytes();
        room.gave_up = false;
        if self.across {
            room.steps = STEPS.max((bytes.len() * 16).min(TOTAL));
            self.line(text, 0, from, room, f);
            return;
        }
        let edge = |b: &u8| matches!(b, b'\n' | b'\r');
        let before = |i: usize| bytes[..i].iter().rposition(edge).map_or(0, |i| i + 1);
        let mut from = from;
        let mut at = before(from.min(bytes.len()));
        while at < bytes.len() {
            // Every match contains this text, so go straight to it.
            if let Some(n) = &self.needle {
                match n.find(bytes, at.max(from)) {
                    Some(hit) => at += bytes[at..hit].iter().rposition(edge).map_or(0, |i| i + 1),
                    None => return,
                }
            }
            let end = super::scan::line_end(&bytes[at..]).map_or(bytes.len(), |i| at + i);
            if !self.line(&text[at..end], at, from.saturating_sub(at), room, f) {
                return;
            }
            at = end + 1 + bytes[end..].starts_with(b"\r\n") as usize;
            from = 0;
        }
    }
    /// The same for a single line that starts at `start`.
    fn line(
        &self,
        line: &str,
        start: usize,
        mut pos: usize,
        room: &mut Room,
        f: &mut dyn FnMut(Found) -> bool,
    ) -> bool {
        // Nothing is found right behind a match, only after another character.
        let mut last = NONE;
        self.ready(line, room);
        while let Some((a, b)) = self.find(line, pos, room) {
            let over = self.across && a == line.len() && line.ends_with(['\r', '\n']);
            if a == b && over {
                break;
            }
            let found = Found {
                a: start + a,
                b: start + b,
                text: line,
                start,
                slots: &room.slots,
            };
            if !(a == b && a == last) && !f(found) {
                return false;
            }
            last = b;
            pos = b;
            if a == b {
                match line[b..].chars().next() {
                    Some(c) => pos += c.len_utf8(),
                    None => break,
                }
            }
            self.ready(line, room);
        }
        !(self.across && room.gave_up)
    }
    fn ready(&self, line: &str, room: &mut Room) {
        if self.across {
            return;
        }
        room.steps = STEPS;
        if self.simple {
            room.seen.clear();
            room.seen
                .resize((self.splits * (line.len() + 1)).div_ceil(64), 0);
        }
    }
    /// The first match in a line from `from` on.
    fn find(&self, line: &str, from: usize, room: &mut Room) -> Option<(usize, usize)> {
        let text = Text(line);
        let bytes = line.as_bytes();
        let mut at = from;
        loop {
            if let Some(first) = &self.first {
                at += bytes[at..].iter().position(|b| first[*b as usize])?;
            }
            if line.is_char_boundary(at) {
                room.slots.clear();
                room.slots.resize(self.slots, NONE);
                room.todo.clear();
                if let Some(end) = self.run(&text, 0, at, room) {
                    return Some((at, end));
                }
                if room.steps == 0 {
                    room.gave_up = true;
                    return None;
                }
            }
            at += 1;
            if at > bytes.len() {
                return None;
            }
        }
    }
    /// Follow the program from one place. Returns where it ends when it fits.
    fn run(&self, text: &Text, op: usize, at: usize, room: &mut Room) -> Option<usize> {
        let base = room.todo.len();
        room.todo.push(Todo::Go(op, at));
        while room.todo.len() > base {
            let (mut op, mut at) = match room.todo.pop()? {
                Todo::Go(op, at) => (op, at),
                Todo::Back(slot, old) => {
                    room.slots[slot] = old;
                    continue;
                }
            };
            loop {
                match &self.ops[op] {
                    Op::Char(want) => match text.at(at) {
                        Some((c, next)) if c == *want || !self.case && fold(c) == *want => {
                            at = next
                        }
                        _ => break,
                    },
                    Op::Any => match text.at(at) {
                        Some((c, next)) if self.dot || !matches!(c, '\n' | '\r') => at = next,
                        _ => break,
                    },
                    Op::Break => match text.0.as_bytes()[at..] {
                        [b'\r', b'\n', ..] => at += 2,
                        [b'\r' | b'\n', ..] => at += 1,
                        _ => break,
                    },
                    Op::Set(s) => match text.at(at) {
                        Some((c, next)) if s.has(c, self.case) => at = next,
                        _ => break,
                    },
                    Op::Begin if text.begins(at) => {}
                    Op::End if text.ends(at) => {}
                    Op::Begin | Op::End => break,
                    Op::Edge(want) => {
                        if text.edge(at) != *want {
                            break;
                        }
                    }
                    Op::Back(n) => {
                        let (a, b) = (room.slots[n * 2], room.slots[n * 2 + 1]);
                        if a == NONE || b == NONE {
                            break;
                        }
                        let mut i = a;
                        while i < b {
                            let (Some((x, next)), Some((y, on))) = (text.at(i), text.at(at)) else {
                                break;
                            };
                            if x != y && (self.case || fold(x) != fold(y)) {
                                break;
                            }
                            (i, at) = (next, on);
                        }
                        if i < b {
                            break;
                        }
                    }
                    Op::Save(slot) | Op::Mark(slot) => {
                        // A simple pattern doesn't need these to find a match.
                        if self.note || !self.simple {
                            room.todo.push(Todo::Back(*slot, room.slots[*slot]));
                            room.slots[*slot] = at;
                        }
                    }
                    Op::Moved(slot) => {
                        if !self.simple && room.slots[*slot] == at {
                            break;
                        }
                    }
                    Op::Split(a, b, n) => {
                        if self.simple {
                            let bit = n * (text.0.len() + 1) + at;
                            if room.seen[bit / 64] >> (bit % 64) & 1 != 0 {
                                break;
                            }
                            room.seen[bit / 64] |= 1 << (bit % 64);
                        } else {
                            room.steps = room.steps.saturating_sub(1);
                            if room.steps == 0 || room.todo.len() > WAITING {
                                room.steps = 0;
                                room.todo.truncate(base);
                                return None;
                            }
                        }
                        room.todo.push(Todo::Go(*b, at));
                        op = *a;
                        continue;
                    }
                    Op::Jump(to) => {
                        op = *to;
                        continue;
                    }
                    Op::Ahead(want, on) => {
                        if self.run(text, op + 1, at, room).is_some() != *want {
                            break;
                        }
                        op = *on;
                        continue;
                    }
                    Op::Behind(want, slot, on) => {
                        room.slots[*slot] = at;
                        let mut from = Some(at);
                        let mut fits = false;
                        while let (Some(i), false) = (from, fits || room.steps == 0) {
                            room.steps = room.steps.saturating_sub(1);
                            fits = self.run(text, op + 1, i, room).is_some();
                            from = text.0[..i].char_indices().next_back().map(|c| c.0);
                        }
                        if room.steps == 0 {
                            room.todo.truncate(base);
                            return None;
                        }
                        if fits != *want {
                            break;
                        }
                        op = *on;
                        continue;
                    }
                    Op::Until(slot) => {
                        if room.slots[*slot] != at {
                            break;
                        }
                    }
                    Op::Found => {
                        room.todo.truncate(base);
                        return Some(at);
                    }
                }
                op += 1;
            }
        }
        None
    }
}
/// A text as a pattern that finds just that text.
pub fn escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\r' => out += "\\r",
            '\n' => out += "\\n",
            '\t' => out += "\\t",
            c => {
                if "\\^$.|?*+()[]{}".contains(c) {
                    out.push('\\')
                }
                out.push(c)
            }
        }
    }
    out
}
/// The character that starts with a backslash at the start of `text`, and the length
/// of what stands for it. None if it only stands for itself.
fn escaped(text: &str) -> Option<(char, usize)> {
    let code = |n: usize| {
        let digits = text.get(2..2 + n)?;
        let all = digits.bytes().all(|b| b.is_ascii_hexdigit());
        let c = char::from_u32(u32::from_str_radix(digits, 16).ok()?)?;
        all.then_some((c, 2 + n))
    };
    Some(match text.strip_prefix('\\')?.chars().next()? {
        'n' => ('\n', 2),
        'r' => ('\r', 2),
        't' => ('\t', 2),
        '0' => ('\0', 2),
        '\\' => ('\\', 2),
        'x' => return code(2),
        'u' => return code(4),
        _ => return None,
    })
}
/// Text with `\n`, `\t` and the like, as the characters they stand for.
pub fn unescape(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(c) = rest.chars().next() {
        let (c, n) = escaped(rest).unwrap_or((c, c.len_utf8()));
        out.push(c);
        rest = &rest[n..];
    }
    out
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Letters {
    AsIs,
    Upper,
    Lower,
}
#[derive(Debug, PartialEq)]
enum Part {
    Text(String),
    /// A line break of the kind that the text has.
    Break,
    Group(usize),
    /// From here on, or only for the next letter.
    Letters(Letters, bool),
}
/// What takes the place of a match.
#[derive(Debug)]
pub struct Template {
    parts: Vec<Part>,
    /// Write it in capitals where the match was.
    pub capitals: bool,
}
impl Template {
    pub fn text(text: &str) -> Self {
        let mut new = Self {
            parts: vec![],
            capitals: false,
        };
        text.chars().for_each(|c| new.push(c));
        new
    }
    fn push(&mut self, c: char) {
        match (self.parts.last_mut(), c) {
            (Some(Part::Text(s)), '\n') if s.ends_with('\r') => s.push(c),
            (_, '\n') => self.parts.push(Part::Break),
            (Some(Part::Text(s)), c) => s.push(c),
            (_, c) => self.parts.push(Part::Text(c.into())),
        }
    }
    /// With `$1` or `\1` for groups, and `\U`, `\L`, `\u` and `\l` to change letters up
    /// to `\E`. `groups` is how many the pattern has.
    pub fn groups(text: &str, groups: usize) -> Result<Self, String> {
        let mut new = Self::text("");
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let after = &rest[c.len_utf8()..];
            let next = after.chars().next();
            let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
            // The number of a group and how long all of this is.
            let mut group = None;
            let braces = after.strip_prefix('{').filter(|_| c == '$');
            if let Some(inside) = braces {
                let n = digits(inside);
                if n > 0 && inside[n..].starts_with('}') {
                    group = Some((&inside[..n], n + 3));
                }
            } else if matches!(c, '$' | '\\') {
                // Two digits only if there are that many groups.
                let most = digits(after).min(if c == '$' { 2 } else { 1 });
                let known = |n: &usize| after[..*n].parse().is_ok_and(|g: usize| g <= groups);
                let n = (1..=most).rev().find(known).unwrap_or(most.min(1));
                group = (n > 0).then(|| (&after[..n], n + 1));
            }
            if let Some((number, n)) = group {
                match number.parse() {
                    Ok(g) if g <= groups => new.parts.push(Part::Group(g)),
                    _ => return Err(format!("The pattern has no group {number}.")),
                }
                rest = &rest[n..];
                continue;
            }
            let letters = match next {
                Some('U') => Some((Letters::Upper, false)),
                Some('L') => Some((Letters::Lower, false)),
                Some('E') => Some((Letters::AsIs, false)),
                Some('u') if escaped(rest).is_none() => Some((Letters::Upper, true)),
                Some('l') => Some((Letters::Lower, true)),
                _ => None,
            };
            let mut n = 2;
            match (c, next, letters) {
                ('\\', _, Some((letters, once))) => new.parts.push(Part::Letters(letters, once)),
                ('$', Some('&'), _) => new.parts.push(Part::Group(0)),
                ('$', Some('$'), _) => new.push('$'),
                _ => {
                    let (c, len) = escaped(rest).unwrap_or((c, c.len_utf8()));
                    new.push(c);
                    n = len;
                }
            }
            rest = &rest[n..];
        }
        Ok(new)
    }
    /// The text, if it is the same for every match.
    pub fn fixed(&self) -> Option<&str> {
        match self.parts.as_slice() {
            _ if self.capitals => None,
            [] => Some(""),
            [Part::Text(s)] => Some(s),
            _ => None,
        }
    }
    /// Add the text for one match to `out`. `line` is the line break to use.
    pub fn write(&self, found: &Found, line: &str, out: &mut String) {
        let start = out.len();
        let (mut all, mut one) = (Letters::AsIs, Letters::AsIs);
        for part in &self.parts {
            let text = match part {
                Part::Text(s) => s,
                Part::Break => line,
                Part::Group(n) => found.group(*n),
                Part::Letters(letters, true) => {
                    one = *letters;
                    continue;
                }
                Part::Letters(letters, false) => {
                    (all, one) = (*letters, Letters::AsIs);
                    continue;
                }
            };
            let first = text.chars().next().map_or(0, char::len_utf8);
            let (first, rest) = text.split_at(if one == Letters::AsIs { 0 } else { first });
            add(first, one, out);
            add(rest, all, out);
            if !text.is_empty() {
                one = Letters::AsIs
            }
        }
        if !self.capitals {
            return;
        }
        let old = found.group(0);
        let mut letters = old.chars().filter(|c| c.is_lowercase() || c.is_uppercase());
        let Some(true) = letters.next().map(char::is_uppercase) else {
            return;
        };
        let new = out.split_off(start);
        let first = new.chars().next().map_or(0, char::len_utf8);
        // One capital on its own could be either. Most often a word starts with it.
        let whole =
            old.chars().filter(|c| c.is_uppercase()).count() > 1 && letters.all(char::is_uppercase);
        let (first, rest) = new.split_at(if whole { new.len() } else { first });
        add(first, Letters::Upper, out);
        out.push_str(rest);
    }
}
fn add(text: &str, letters: Letters, out: &mut String) {
    match letters {
        Letters::AsIs => out.push_str(text),
        Letters::Upper => out.extend(text.chars().flat_map(char::to_uppercase)),
        Letters::Lower => out.extend(text.chars().flat_map(char::to_lowercase)),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Dice;

    fn all(p: &str, case: bool, text: &str) -> Vec<String> {
        let mut out = vec![];
        let p = Pattern::new(p, case, false).unwrap();
        p.each(text, 0, &mut Room::default(), &mut |m| {
            if m.a < m.b {
                out.push(text[m.a..m.b].to_owned())
            }
            true
        });
        out
    }
    /// Replace every match, also the empty ones.
    fn swap(find: &str, dot: bool, with: &str, text: &str) -> String {
        let mut p = Pattern::new(find, true, dot).unwrap();
        p.note = true;
        let with = Template::groups(with, p.groups).unwrap();
        let (mut out, mut at) = (String::new(), 0);
        let mut room = Room::default();
        p.each(text, 0, &mut room, &mut |m| {
            out += &text[at..m.a];
            with.write(&m, "\r\n", &mut out);
            at = m.b;
            true
        });
        assert!(!room.gave_up);
        out + &text[at..]
    }
    #[test]
    fn across_lines() {
        let text = "one\r\ntwo\nthree\r\n\r\nfour\r\n";
        assert_eq!(all(r"\w+\n\w+", true, text), ["one\r\ntwo"]);
        assert_eq!(all(r"\n\n", true, text), ["\r\n\r\n"]);
        assert_eq!(all(r"e\r\n", true, text), ["e\r\n", "e\r\n"]);
        assert_eq!(all(r"^t.*$\R^t", true, text), ["two\nt"]);
        assert_eq!(all(r"[\n]+", true, "a\r\n\nb"), ["\r\n\n"]);
        assert_eq!(all(r"o[^\n]*", true, text), ["one", "o", "our"]);
        assert_eq!(swap("e.*f", true, "-", text), "on-our\r\n");
        assert_eq!(
            swap("e.*?t", true, "-", text),
            "on-wo\nthree\r\n\r\nfour\r\n"
        );
        // Old Mac line breaks.
        assert_eq!(swap(r"\n", false, ",", "a\rb\r"), "a,b,");
        // Too much work ends on its own.
        let mut room = Room::default();
        let p = Pattern::new(r"(x+)+\ny", true, false).unwrap();
        p.each(&"x".repeat(5000), 0, &mut room, &mut |_| true);
        assert!(room.gave_up);
    }
    #[test]
    fn looks_behind() {
        assert_eq!(all(r"(?<=\$)\d+", true, "$12 34 $5\n"), ["12", "5"]);
        assert_eq!(all(r"(?<!\$|\d)\d+", true, "$12 34 $5\n"), ["34"]);
        assert_eq!(all(r"(?<=(a|bc)+)x", true, "ax bcax cx\n"), ["x", "x"]);
        assert_eq!(all(r"\h+(?=b)", true, "a \tb c\n"), [" \t"]);
    }
    #[test]
    fn empty_places() {
        assert_eq!(swap("^", false, "# ", "a\r\n\r\nb"), "# a\r\n# \r\n# b");
        assert_eq!(swap("$", false, ";", "a\r\nb\r\n"), "a;\r\nb;\r\n");
        assert_eq!(swap("$", true, ";", "a\r\nb\r\n"), "a;\r\nb;\r\n");
        assert_eq!(swap("x*", false, "-", "axxb"), "-a-b-");
        assert_eq!(swap(r"\b", false, "|", "é ab"), "|é| |ab|");
    }
    #[test]
    fn groups_and_letters() {
        let swap = |find, with, text| swap(find, false, with, text);
        assert_eq!(
            swap(r"(\w+) (\w+)", "$2 \\1", "one two, three four"),
            "two one, four three"
        );
        assert_eq!(swap(r"(a)|(b)", "[$1$2]", "ab"), "[a][b]");
        assert_eq!(swap(r"(\w)(\w*)", r"\U$1\E$2", "one é"), "One É");
        assert_eq!(swap(r"\w+", r"\u$&", "one two"), "One Two");
        assert_eq!(swap(r"\w+", r"\L\u$0!\E_X", "oNE"), "One!_X");
        assert_eq!(swap("(a)", "$10 ${1}0 $$1 \\\\1", "a"), "a0 a0 $1 \\1");
        assert_eq!(swap(",", r"\n\t", "a,b"), "a\r\n\tb");
        assert_eq!(swap("(x+)y|x", "<$1>", "xxy x"), "<xx> <>");
        assert_eq!(swap("(?:(a)|b)*", "$1", "ab"), "a");
        assert!(Template::groups("$2", 1).is_err());
        let mut keep = Template::text("two");
        keep.capitals = true;
        for (old, new) in [
            ("one", "two"),
            ("One", "Two"),
            ("ONE", "TWO"),
            ("I", "Two"),
            ("1", "two"),
        ] {
            let mut out = String::new();
            keep.write(&Found::new(5, 5 + old.len(), old), "\n", &mut out);
            assert_eq!(out, new, "{old}");
        }
    }
    #[test]
    fn typed_characters() {
        assert_eq!(
            unescape(r"a\tb\n\x41\u00e9\\n\q\x4"),
            "a\tb\nA\u{e9}\\n\\q\\x4"
        );
        let odd = "a.b*(c)[d]{e}|$^+?\\ \t\r\n";
        let p = Pattern::new(&escape(odd), true, false).unwrap();
        let mut hits = vec![];
        p.each(odd, 0, &mut Room::default(), &mut |m| {
            hits.push((m.a, m.b));
            true
        });
        assert_eq!(hits, [(0, odd.len())]);
    }
    #[test]
    fn finds_the_usual_things() {
        let code = "fn one() {\r\n    let x = 12; // note\r\n}\r\nfn Two(a: u8) {}\n";
        assert_eq!(all(r"fn \w+\(", true, code), ["fn one(", "fn Two("]);
        assert_eq!(all(r"^\s*let .*;", true, code), ["    let x = 12;"]);
        assert_eq!(all(r"\btwo\b", false, code), ["Two"]);
        assert_eq!(all(r"\d+$|}$", true, code), ["}", "}"]);
        assert_eq!(all(r"a{2,3}?b|(c)\1", true, "aaab cc ab\n"), ["aaab", "cc"]);
        assert_eq!(all(r"\w+(?=\()", true, code), ["one", "Two"]);
        assert_eq!(all(r"x(?!1)\d", true, "x1 x2\n"), ["x2"]);
        assert_eq!(all(r"[^a-c\s]+", true, "abcd ef\n"), ["d", "ef"]);
        assert_eq!(all("STRASSE|É.", false, "strasse éa\n"), ["strasse", "éa"]);
        assert_eq!(
            all(r#"{"a": [0-9]+}"#, true, "{\"a\": 5}\n"),
            ["{\"a\": 5}"]
        );
        assert_eq!(all("x*", true, "axxb\n"), ["xx"]);
        assert_eq!(all(r"[[:digit:]_]+\u0041", true, "1_A\n"), ["1_A"]);
        assert!(all("$", true, "abc\n").is_empty());
    }
    #[test]
    fn says_what_is_wrong() {
        for p in [
            "(",
            ")",
            "[a",
            "*a",
            "a{3,1}",
            "\\",
            "\\q",
            "[z-a]",
            "(?<a>b)",
            "\\1",
            "(a)\\2",
            "(a\\1)",
            "{2}",
            "a|{1,}",
            "a{20000}{20000}",
            "(?:){9999}{9999}{9999}",
            "^*",
            "(?=a)*",
            "\\u12",
        ] {
            assert!(Pattern::new(p, true, false).is_err(), "{p}");
        }
        assert!(Pattern::new(&"(".repeat(5000), true, false).is_err());
    }
    #[test]
    fn hard_patterns_finish() {
        let line = "x".repeat(200_000) + "\n";
        for p in [
            "(x+x+)+y",
            "(x*)*y",
            "(x|x)*y",
            "(a?){50}x{50}y",
            "((x*)*)*y",
        ] {
            assert!(all(p, true, &line).is_empty(), "{p}");
        }
        assert_eq!(all(".*x", true, &line).len(), 1);
        // These can take long, so they stop at some point.
        assert!(all(r"(x+)+\1y", true, &line).is_empty());
        assert!(all(r"(?=(x+)+y)x", true, &line).is_empty());
    }
    fn empty(node: &Node) -> bool {
        match node {
            Node::Char(_) | Node::Any | Node::Set(_) => false,
            Node::All(parts) => parts.iter().all(empty),
            Node::Either(ways) => ways.iter().any(empty),
            Node::Group(inside, _) => empty(inside),
            Node::Repeat(inside, min, ..) => *min == 0 || empty(inside),
            _ => true,
        }
    }
    /// Repeats something that can be empty. The editor goes its own way there, and
    /// takes very long.
    fn hollow(node: &Node) -> bool {
        match node {
            Node::All(parts) | Node::Either(parts) => parts.iter().any(hollow),
            Node::Group(inside, _) | Node::Ahead(inside, _) => hollow(inside),
            Node::Repeat(inside, ..) => empty(inside) || hollow(inside),
            _ => false,
        }
    }
    /// Random patterns find the same as the editor's own search.
    #[test]
    #[cfg_attr(
        target_arch = "aarch64",
        ignore = "the editor for Arm is built with another C++ library, whose own search doesn't know é as a letter"
    )]
    fn agrees_with_the_editor() {
        use crate::*;
        let parts = [
            "a", "b", "A", "é", ".", "\\w", "\\s", "\\d", "[ab]", "[^a]", "[a-c_]", "\\b", "^",
            "$", "(", "(?:", ")", ")", "|", "*", "+", "?", "*?", "+?", "{2}", "{1,2}", " ", "_",
            "1", "(?=", "\\W", "\\1", "(?!",
        ];
        unsafe {
            let (_turn, d) = Doc::blank();
            let mut dice = Dice(11);
            let (mut same, mut found) = (0, 0);
            let mut refused = vec![];
            for _ in 0..30_000 {
                let q: String = (0..1 + dice.roll(7))
                    .map(|_| parts[dice.roll(parts.len())])
                    .collect();
                let case = dice.roll(2) == 0;
                let Ok(p) = Pattern::new(&q, case, false) else {
                    continue;
                };
                if hollow(&Pattern::parse(&q, case).unwrap().0) {
                    continue;
                }
                // The editor doesn't know that É is a capital é.
                let kinds = if case { 11 } else { 10 };
                let text: String = (0..dice.roll(14))
                    .map(|_| {
                        ["a", "b", "A", "B", "é", " ", "_", "1", "c", "ab", "É"][dice.roll(kinds)]
                    })
                    .collect();
                d.s(2181, 0, CString::new(text.as_str()).unwrap().as_ptr() as _);
                d.s(2198, 0xa00000 | if case { 4 } else { 0 }, 0);
                d.s(2686, 0, text.len() as _);
                let z = CString::new(q.as_str()).unwrap();
                d.s(2382, 0, 0);
                let a = d.s(2197, q.len(), z.as_ptr() as _);
                if d.get(2383) != 0 {
                    // The editor doesn't take this pattern.
                    refused.push(q);
                    continue;
                }
                let theirs = (a >= 0).then(|| (a as usize, d.get(2193)));
                let mut room = Room::default();
                p.ready(&text, &mut room);
                let ours = p.find(&text, 0, &mut room);
                assert_eq!(ours, theirs, "{q:?} in {text:?}, case {case}");
                same += 1;
                found += ours.is_some() as usize;
                // The shortcuts must not miss anything.
                let mut each = None;
                p.each(&text, 0, &mut room, &mut |m| {
                    each = Some((m.a, m.b));
                    false
                });
                if !text.is_empty() {
                    assert_eq!(each, ours, "{q:?} in {text:?}, case {case}");
                }
            }
            assert!(same > 5000 && found > 2000, "{same} {found}");
            assert!(refused.is_empty(), "{refused:?}");
            DestroyWindow(d.h);
        }
    }
}
