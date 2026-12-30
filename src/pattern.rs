//! Regular expressions for searching many files. They find what the editor's own
//! search finds within a line, but the time they take only grows with the length of
//! the line, so no pattern can bring a search to a standstill.
use super::scan::Needle;

/// The longest program a pattern may turn into, and how deep groups may go.
const MOST: usize = 20_000;
const DEEP: usize = 100;
/// Steps for one line when a pattern looks ahead or refers back to a group. Those are
/// the ones that can't be kept short in another way.
const STEPS: usize = 2_000_000;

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
    Begin,
    End,
    Edge(bool),
    Back(usize),
    All(Vec<Node>),
    Either(Vec<Node>),
    Group(Box<Node>, Option<usize>),
    Repeat(Box<Node>, usize, Option<usize>, bool),
    Ahead(Box<Node>, bool),
}
#[derive(Debug)]
enum Op {
    Char(char),
    Any,
    Set(Set),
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
                Node::Begin | Node::End | Node::Edge(_) | Node::Ahead(..)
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
        let mut ahead = None;
        if self.take('?') {
            match self.rest.next() {
                Some(':') => {}
                Some('=') => ahead = Some(true),
                Some('!') => ahead = Some(false),
                _ => return Err("A group can start with (?:, (?= or (?! only.".into()),
            }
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
        Ok(match ahead {
            Some(want) => Node::Ahead(inside, want),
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
            '1'..='9' => {
                let n = c as usize - '0' as usize;
                if n > self.groups || self.open.contains(&n) {
                    return Err(format!("There's no group {n} before \\{n}."));
                }
                self.back = true;
                Node::Back(n)
            }
            c => Node::Char(self.plain(c)?),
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
        Node::Any | Node::Back(_) | Node::Ahead(..) => {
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
}
enum Todo {
    Go(usize, usize),
    /// Put back what a slot was before.
    Back(usize, usize),
}
const NONE: usize = usize::MAX;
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
    fn edge(&self, i: usize) -> bool {
        let before = self.0[..i].chars().next_back().is_some_and(is_word);
        before != self.at(i).is_some_and(|c| is_word(c.0))
    }
}
impl Pattern {
    /// The error is a sentence for the user.
    pub fn new(text: &str, case: bool) -> Result<Self, String> {
        let (node, groups, back) = Self::parse(text, case)?;
        let mut new = Self {
            ops: vec![],
            case,
            splits: 0,
            slots: (groups + 1) * 2,
            size: 0,
            simple: !back,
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
    /// The pattern, how many groups it has and whether it refers to one of them.
    fn parse(text: &str, case: bool) -> Parsed<(Node, usize, bool)> {
        let mut p = Parser {
            rest: text.chars().peekable(),
            groups: 0,
            depth: 0,
            case,
            open: vec![],
            back: false,
        };
        let node = p.either()?;
        if p.rest.next().is_some() {
            return Err("A ) has no ( before it.".into());
        }
        Ok((node, p.groups, p.back))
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
        }
        Ok(())
    }
    /// Visit every match that isn't empty, line by line, until `f` returns false.
    /// `text` has to start and end at the edge of a line.
    pub fn each(&self, text: &str, room: &mut Room, mut f: impl FnMut(usize, usize) -> bool) {
        let bytes = text.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            // Every match contains this text, so go straight to it.
            let from = match &self.needle {
                Some(n) => match n.find(bytes, at) {
                    Some(hit) => hit,
                    None => return,
                },
                None => at,
            };
            let line = |b: &u8| matches!(b, b'\n' | b'\r');
            let start = bytes[at..from]
                .iter()
                .rposition(line)
                .map_or(at, |i| at + i + 1);
            let end = super::scan::line_end(&bytes[from..]).map_or(bytes.len(), |i| from + i);
            let whole = &text[start..end];
            let mut pos = 0;
            self.ready(whole, room);
            while let Some((a, b)) = self.find(whole, pos, room) {
                if a == b {
                    // Nothing was found here, so look one character further on.
                    pos = whole[b..].chars().next().map_or(NONE, |c| b + c.len_utf8());
                    if pos == NONE {
                        break;
                    }
                    self.ready(whole, room);
                    continue;
                }
                if !f(start + a, start + b) {
                    return;
                }
                pos = b;
                self.ready(whole, room);
            }
            at = end + 1;
        }
    }
    fn ready(&self, line: &str, room: &mut Room) {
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
                        Some((_, next)) => at = next,
                        None => break,
                    },
                    Op::Set(s) => match text.at(at) {
                        Some((c, next)) if s.has(c, self.case) => at = next,
                        _ => break,
                    },
                    Op::Begin if at == 0 => {}
                    Op::End if at == text.0.len() => {}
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
                        // Only patterns that aren't simple ever look at these.
                        if !self.simple {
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
                            if room.steps == 0 {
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
#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Dice;

    fn all(p: &str, case: bool, text: &str) -> Vec<String> {
        let mut out = vec![];
        let p = Pattern::new(p, case).unwrap();
        p.each(text, &mut Room::default(), |a, b| {
            out.push(text[a..b].to_owned());
            true
        });
        out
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
            assert!(Pattern::new(p, true).is_err(), "{p}");
        }
        assert!(Pattern::new(&"(".repeat(5000), true).is_err());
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
    fn agrees_with_the_editor() {
        use crate::*;
        let parts = [
            "a", "b", "A", "é", ".", "\\w", "\\s", "\\d", "[ab]", "[^a]", "[a-c_]", "\\b", "^",
            "$", "(", "(?:", ")", ")", "|", "*", "+", "?", "*?", "+?", "{2}", "{1,2}", " ", "_",
            "1", "(?=", "\\W", "\\1", "(?!",
        ];
        unsafe {
            let dll = std::env::current_dir()
                .unwrap()
                .join("vendor/Scintilla.dll");
            assert!(!LoadLibraryW(wide(&dll).as_ptr()).is_null());
            let h = CreateWindowExW(
                0,
                w("Scintilla").as_ptr(),
                null(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            let d = Doc::view(h, lang::plain());
            d.s(2037, 65001, 0);
            let mut dice = Dice(11);
            let (mut same, mut found) = (0, 0);
            let mut refused = vec![];
            for _ in 0..30_000 {
                let q: String = (0..1 + dice.roll(7))
                    .map(|_| parts[dice.roll(parts.len())])
                    .collect();
                let case = dice.roll(2) == 0;
                let Ok(p) = Pattern::new(&q, case) else {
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
                p.each(&text, &mut room, |a, b| {
                    each = Some((a, b));
                    false
                });
                if ours.is_some_and(|v| v.0 < v.1) {
                    assert_eq!(each, ours, "{q:?} in {text:?}, case {case}");
                }
            }
            assert!(same > 5000 && found > 2000, "{same} {found}");
            assert!(refused.is_empty(), "{refused:?}");
            DestroyWindow(h);
        }
    }
}
