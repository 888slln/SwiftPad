//! Function list: a small scanner that finds functions, types and headings.
//! It reads names, not grammar, so unusual code may be missed but never harmed.
use super::*;

/// Larger documents are not listed, to keep typing smooth.
const MOST: usize = 4 * 1024 * 1024;
/// A declaration longer than this is data, not a function heading.
const HEAD: usize = 4000;

#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    pub name: String,
    pub line: usize,
    pub depth: usize,
    /// A type, section or heading instead of a function.
    pub group: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Block {
    Type,
    Func,
    /// Namespace-like block without a name.
    Open,
    Code,
}
#[derive(Clone)]
struct Frame {
    kind: Block,
    named: bool,
    paren: i32,
    start: usize,
}
#[derive(Default)]
struct Found {
    /// Name, position within the header, and whether it is a type.
    names: Vec<(String, usize, bool)>,
    block: Option<Block>,
}

fn word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 128
}
fn show(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > 120 {
        s.chars().take(119).chain(['…']).collect()
    } else {
        s
    }
}
/// Start and end of every line, without its line break.
fn lines(b: &[u8]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let (mut i, mut start) = (0, 0);
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            out.push((start, i));
            if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                i += 1
            }
            start = i + 1;
        }
        i += 1;
    }
    out.push((start, b.len()));
    out
}
fn find(b: &[u8], from: usize, what: &[u8]) -> Option<usize> {
    b.get(from..)?
        .windows(what.len())
        .position(|w| w == what)
        .map(|i| from + i)
}
fn eol(b: &[u8], from: usize) -> usize {
    b[from..]
        .iter()
        .position(|&c| c == b'\n' || c == b'\r')
        .map_or(b.len(), |i| from + i)
}
/// Replace comments and quoted text with spaces, keeping every position.
fn mask(lang: &str, b: &[u8]) -> Vec<u8> {
    let any = |set: &[&str]| set.contains(&lang);
    let script = any(&["JavaScript", "TypeScript"]);
    let slash = script
        || any(&[
            "C", "C#", "C++", "Go", "Java", "Kotlin", "PHP", "Rust", "Swift", "Pascal",
        ]);
    let block = slash && lang != "Pascal" || any(&["CSS", "SQL"]);
    let hash = any(&[
        "Python",
        "Ruby",
        "Shell",
        "PowerShell",
        "Perl",
        "PHP",
        "CMake",
        "R",
    ]);
    let dash = any(&["Lua", "SQL"]);
    let escape = match lang {
        "PowerShell" => b'`',
        "Pascal" | "SQL" | "Visual Basic" => 0,
        _ => b'\\',
    };
    let mut out = b.to_vec();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let rest = &b[i..];
        let prev = if i > 0 { b[i - 1] } else { b'\n' };
        let past = |at: Option<usize>, n: usize| at.map_or(b.len(), |v| v + n);
        let end = if slash && rest.starts_with(b"//")
            || dash && rest.starts_with(b"--") && !rest.starts_with(b"--[[")
            || hash && c == b'#' && prev.is_ascii_whitespace() && !rest.starts_with(b"#[")
            || hash && c == b'#' && matches!(lang, "Python" | "R")
            || lang == "Visual Basic" && c == b'\''
        {
            eol(b, i)
        } else if block && rest.starts_with(b"/*") {
            if lang == "Rust" || lang == "Swift" || lang == "Kotlin" {
                let (mut depth, mut j) = (1, i + 2);
                while depth > 0 && j < b.len() {
                    if b[j..].starts_with(b"*/") {
                        depth -= 1;
                        j += 2
                    } else if b[j..].starts_with(b"/*") {
                        depth += 1;
                        j += 2
                    } else {
                        j += 1
                    }
                }
                j
            } else {
                past(find(b, i + 2, b"*/"), 2)
            }
        } else if lang == "PowerShell" && rest.starts_with(b"<#") {
            past(find(b, i + 2, b"#>"), 2)
        } else if lang == "Lua" && (rest.starts_with(b"--[[") || rest.starts_with(b"[[")) {
            past(find(b, i + 2, b"]]"), 2)
        } else if lang == "Ruby" && rest.starts_with(b"=begin") && prev == b'\n' {
            past(find(b, i, b"\n=end"), 5)
        } else if lang == "Pascal" && c == b'{' {
            past(find(b, i, b"}"), 1)
        } else if lang == "Pascal" && rest.starts_with(b"(*") {
            past(find(b, i + 2, b"*)"), 2)
        } else if lang == "PowerShell" && (rest.starts_with(b"@\"") || rest.starts_with(b"@'")) {
            past(find(b, i + 2, &[b'\n', b[i + 1], b'@']), 3)
        } else if lang == "Rust" && (c == b'r' && !word_byte(prev) || rest.starts_with(b"br")) {
            let from = i + if c == b'b' { 2 } else { 1 };
            let n = b[from..].iter().take_while(|&&c| c == b'#').count();
            if b.get(from + n) == Some(&b'"') {
                let mut close = vec![b'#'; n + 1];
                close[0] = b'"';
                past(find(b, from + n + 1, &close), n + 1)
            } else {
                i
            }
        } else if lang == "C++" && rest.starts_with(b"R\"") {
            match find(b, i + 2, b"(").filter(|v| v - i < 20) {
                Some(open) => {
                    let mut close = vec![b')'];
                    close.extend_from_slice(&b[i + 2..open]);
                    close.push(b'"');
                    past(find(b, open, &close), close.len())
                }
                None => i,
            }
        } else if lang == "C#" && c == b'"' && (prev == b'@' || i > 1 && &b[i - 2..i] == b"@$") {
            let mut j = i + 1;
            while j < b.len() && (b[j] != b'"' || b.get(j + 1) == Some(&b'"')) {
                j += if b[j] == b'"' { 2 } else { 1 }
            }
            (j + 1).min(b.len())
        } else if (c == b'"' || c == b'\'')
            && rest.starts_with(&[c; 3])
            && any(&["Python", "Kotlin", "Swift", "Java", "C#"])
        {
            past(find(b, i + 3, &[c; 3]), 3)
        } else if lang == "Rust" && c == b'\'' {
            // A character, or else a lifetime.
            let n = if rest.get(1) == Some(&b'\\') { 12 } else { 5 };
            let from = i + if n == 12 { 3 } else { 2 };
            match find(&b[..b.len().min(i + n + 1)], from, b"'") {
                Some(j) if n == 12 || !b[i + 1..j].iter().any(|c| *c < 128) || j == i + 2 => j + 1,
                _ => i,
            }
        } else if c == b'\''
            && prev.is_ascii_digit()
            && any(&["C", "C++"])
            && rest.get(1).is_some_and(|c| c.is_ascii_alphanumeric())
        {
            i
        } else if c == b'"' || c == b'\'' || c == b'`' && (script || lang == "Go") {
            let long = c == b'`' || lang == "Rust" || lang == "SQL";
            let escape = if c == b'`' && lang == "Go" { 0 } else { escape };
            let mut j = i + 1;
            while j < b.len() && b[j] != c && (long || !matches!(b[j], b'\n' | b'\r')) {
                // An escaped line break continues a string in most languages.
                j += if escape != 0 && b[j] == escape { 2 } else { 1 };
            }
            if j < b.len() && b[j] == c {
                j + 1
            } else {
                j.min(b.len())
            }
        } else if script && c == b'/' {
            // A regular expression can only follow an operator or bracket.
            let end = out[..i]
                .iter()
                .rposition(|c| !c.is_ascii_whitespace())
                .map_or(0, |n| n + 1);
            let after = end == 0
                || b"(,=:[!&|?{;".contains(&out[end - 1])
                || out[..end].ends_with(b"return");
            if after {
                let (stop, mut j, mut set) = (eol(b, i), i + 1, false);
                while j < stop && (b[j] != b'/' || set) {
                    match b[j] {
                        b'\\' => j += 1,
                        b'[' => set = true,
                        b']' => set = false,
                        _ => {}
                    }
                    j += 1
                }
                if j < stop {
                    j + 1
                } else {
                    i
                }
            } else {
                i
            }
        } else if escape != 0 && c == escape && !slash {
            i = (i + 2).min(b.len());
            continue;
        } else {
            i
        };
        for v in &mut out[i..end] {
            if *v != b'\n' && *v != b'\r' {
                *v = b' '
            }
        }
        i = end.max(i + 1);
    }
    out
}
/// Words outside brackets, with their positions.
fn words(h: &[u8]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let (mut depth, mut i) = (0, 0);
    while i < h.len() {
        match h[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = (depth - 1).max(0),
            c if word_byte(c) => {
                let start = i;
                while i < h.len() && word_byte(h[i]) {
                    i += 1
                }
                if depth == 0 {
                    out.push((start, i));
                }
                continue;
            }
            _ => {}
        }
        i += 1
    }
    out
}
/// Outermost ( ) groups.
fn groups(h: &[u8]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut stack = vec![];
    for (i, &c) in h.iter().enumerate() {
        match c {
            b'(' | b'[' | b'{' => stack.push(i),
            b')' | b']' | b'}' => {
                if let Some(start) = stack.pop() {
                    if stack.is_empty() && c == b')' {
                        out.push((start, i))
                    }
                }
            }
            _ => {}
        }
    }
    out
}
/// First position outside brackets where the test passes.
fn outside(h: &[u8], test: impl Fn(usize) -> bool) -> Option<usize> {
    let mut depth = 0;
    for (i, &c) in h.iter().enumerate() {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = (depth - 1).max(0),
            _ if depth == 0 && test(i) => return Some(i),
            _ => {}
        }
    }
    None
}
fn single(h: &[u8], i: usize, c: u8) -> bool {
    h[i] == c && (i == 0 || h[i - 1] != c) && h.get(i + 1) != Some(&c)
}
fn assigns(h: &[u8]) -> Option<usize> {
    outside(h, |i| {
        single(h, i, b'=')
            && h.get(i + 1) != Some(&b'>')
            && (i == 0 || !b"!<>=".contains(&h[i - 1]))
    })
}
/// The word that ends just before `end`, skipping spaces and <...>.
fn before(h: &[u8], mut end: usize) -> Option<(usize, usize)> {
    let trim = |mut end: usize| {
        while end > 0 && h[end - 1].is_ascii_whitespace() {
            end -= 1
        }
        end
    };
    end = trim(end);
    if end > 0 && h[end - 1] == b'>' {
        let mut depth = 0;
        while end > 0 {
            end -= 1;
            match h[end] {
                b'>' => depth += 1,
                b'<' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        end = trim(end);
    }
    let start = h[..end]
        .iter()
        .rposition(|&c| !word_byte(c))
        .map_or(0, |i| i + 1);
    (start < end && !h[start].is_ascii_digit()).then_some((start, end))
}
const CONTROL: &[&[u8]] = &[
    b"if",
    b"for",
    b"foreach",
    b"while",
    b"switch",
    b"catch",
    b"with",
    b"return",
    b"using",
    b"lock",
    b"fixed",
    b"synchronized",
    b"else",
    b"do",
    b"try",
    b"sizeof",
    b"function",
    b"typeof",
    b"await",
    b"new",
    b"throw",
    b"super",
    b"__attribute__",
    b"__declspec",
    b"alignas",
    b"decltype",
    b"noexcept",
    b"requires",
    b"explicit",
];
fn c_like(lang: &str) -> bool {
    matches!(lang, "C" | "C++" | "C#" | "Java")
}
/// Functions written as `type name(...)`.
fn c_function(lang: &str, h: &[u8]) -> Option<(String, usize)> {
    // Skip a label such as `public:` in front of the declaration.
    if let Some(at) = outside(h, |i| single(h, i, b':')).filter(|_| lang == "C++") {
        if groups(&h[..at]).is_empty() {
            return c_function(lang, &h[at + 1..]).map(|(name, i)| (name, at + 1 + i));
        }
    }
    let cut = outside(h, |i| single(h, i, b':') || h[i..].starts_with(b"=>")).unwrap_or(h.len());
    let h = &h[..cut];
    let all = words(h);
    let groups = groups(h);
    if lang == "C++" {
        if let Some(&(a, _)) = all.iter().find(|w| &h[w.0..w.1] == b"operator") {
            let end = groups.last().filter(|g| g.0 > a)?.0;
            return Some((show(&h[a..end]), a));
        }
    }
    if assigns(h).is_some() {
        return None;
    }
    for &(open, close) in groups.iter().rev() {
        let Some((mut a, b)) = before(h, open) else {
            continue;
        };
        if CONTROL.contains(&&h[a..b]) {
            continue;
        }
        let first = all.first() == Some(&(a, b));
        let upper = |b: &[u8]| b.iter().all(|c| !c.is_ascii_lowercase());
        // Test macros such as TEST(Suite, Name) are only useful with arguments.
        if first && matches!(lang, "C" | "C++") && upper(&h[a..b]) {
            return Some((show(&h[a..=close]), a));
        }
        // Qualified names and destructors: Type::name, ~Type.
        while a > 0 && (h[a - 1] == b':' || h[a - 1] == b'~' || word_byte(h[a - 1])) {
            a -= 1
        }
        while h[a] == b':' {
            a += 1
        }
        return Some((show(&h[a..b]), a));
    }
    None
}
fn c_header(lang: &str, h: &[u8], inside: bool, end: u8) -> Found {
    // Template parameters look like types and assignments.
    let mut h = h.to_vec();
    while let Some(at) = find(&h, 0, b"template") {
        h[at..at + 8].fill(b' ');
        let Some(open) = h[at + 8..]
            .iter()
            .position(|c| !c.is_ascii_whitespace())
            .map(|i| at + 8 + i)
            .filter(|&i| h[i] == b'<')
        else {
            continue;
        };
        let mut depth = 0;
        for c in &mut h[open..] {
            match *c {
                b'<' => depth += 1,
                b'>' => depth -= 1,
                _ => {}
            }
            *c = b' ';
            if depth == 0 {
                break;
            }
        }
    }
    let h = &h[..];
    let all = words(h);
    let native = matches!(lang, "C" | "C++");
    let func = || {
        inside
            .then(|| c_function(lang, h))
            .flatten()
            .map(|(name, at)| Found {
                names: vec![(name, at, false)],
                block: Some(Block::Func),
            })
    };
    if end == b';' {
        // Expression-bodied members, and namespaces that cover the whole file.
        let arrow = outside(h, |i| h[i..].starts_with(b"=>")).is_some();
        let space = all.first().is_some_and(|w| &h[w.0..w.1] == b"namespace");
        if lang != "C#" || !arrow && !space {
            return Found::default();
        }
        if arrow {
            return func().unwrap_or_default();
        }
    }
    if native {
        if let Some(found) = func() {
            return found;
        }
    }
    let kinds: &[&[u8]] = if native {
        &[b"class", b"struct", b"union", b"enum", b"namespace"]
    } else {
        &[
            b"class",
            b"interface",
            b"enum",
            b"struct",
            b"record",
            b"namespace",
        ]
    };
    let stop = all
        .iter()
        .find(|w| &h[w.0..w.1] == b"where")
        .map_or(h.len(), |w| w.0);
    if let Some(&(_, from)) = all
        .iter()
        .find(|w| w.0 < stop && kinds.contains(&&h[w.0..w.1]))
    {
        if assigns(h).is_none() {
            let rest = &h[from..stop];
            let cut =
                outside(rest, |i| single(rest, i, b':') || rest[i] == b'<').unwrap_or(rest.len());
            let cut = words(rest)
                .iter()
                .find(|w| {
                    matches!(
                        &rest[w.0..w.1],
                        b"extends" | b"implements" | b"final" | b"permits"
                    )
                })
                .map_or(cut, |w| w.0.min(cut));
            let cut = if native {
                cut
            } else {
                rest.iter().position(|&c| c == b'(').unwrap_or(cut).min(cut)
            };
            if let Some((a, b)) = before(rest, cut) {
                let mut a = a;
                while a > 0
                    && (rest[a - 1] == b'.' || rest[a - 1] == b':' || word_byte(rest[a - 1]))
                {
                    a -= 1
                }
                if !kinds.contains(&&rest[a..b]) {
                    return Found {
                        names: vec![(show(&rest[a..b]), from + a, true)],
                        block: Some(Block::Type),
                    };
                }
            }
            return Found {
                names: vec![],
                block: Some(Block::Open),
            };
        }
    }
    if all.len() == 1 && &h[all[0].0..all[0].1] == b"extern" {
        return Found {
            names: vec![],
            block: Some(Block::Open),
        };
    }
    func().unwrap_or_default()
}
/// Languages that announce functions with a keyword.
fn keyword_header(lang: &str, h: &[u8], inside: bool) -> Found {
    let (funcs, kinds): (&[&[u8]], &[&[u8]]) = match lang {
        "Rust" => (&[b"fn"], &[b"struct", b"enum", b"trait", b"union", b"mod"]),
        "Go" => (&[b"func"], &[b"type"]),
        "Kotlin" => (&[b"fun"], &[b"class", b"interface", b"object"]),
        "Swift" => (
            &[b"func"],
            &[
                b"class",
                b"struct",
                b"enum",
                b"protocol",
                b"extension",
                b"actor",
            ],
        ),
        "PHP" => (&[b"function"], &[b"class", b"interface", b"trait", b"enum"]),
        _ => (
            &[b"function"],
            &[b"class", b"interface", b"enum", b"namespace"],
        ),
    };
    let mut out = Found::default();
    let all = words(h);
    for (i, &(a, b)) in all.iter().enumerate() {
        let word = &h[a..b];
        let func = funcs.contains(&word);
        if !func && !kinds.contains(&word) || a > 0 && b".:".contains(&h[a - 1]) {
            continue;
        }
        if lang == "Rust" && word == b"mod" && h[b..].iter().all(|&c| c != b' ') {
            continue;
        }
        let mut from = b;
        let mut owner = String::new();
        if lang == "Go" && func {
            let open = from
                + h[from..]
                    .iter()
                    .take_while(|c| c.is_ascii_whitespace())
                    .count();
            if h.get(open) == Some(&b'(') {
                let Some(&(_, close)) = groups(h).iter().find(|g| g.0 == open) else {
                    continue;
                };
                let inner = &h[open + 1..close];
                let cut = inner.iter().position(|&c| c == b'[').unwrap_or(inner.len());
                if let Some((a, b)) = before(inner, cut) {
                    owner = show(&inner[a..b]) + "."
                }
                from = close + 1;
            }
        }
        // Only spaces, or a generator or reference mark, before the name.
        let gap = h[from..]
            .iter()
            .take_while(|&&c| c.is_ascii_whitespace() || c == b'*' || c == b'&')
            .count();
        from += gap;
        let mut name =
            all.iter().find(|w| w.0 == from).copied().filter(|w| {
                !matches!(&h[w.0..w.1], b"extends" | b"implements" | b"for" | b"where")
            });
        if lang == "Kotlin" && func {
            // fun <T> List<T>.name(
            let open = h[from..].iter().position(|&c| c == b'(');
            name = open.and_then(|n| before(h, from + n));
        }
        match name {
            Some((a, b)) if !h[a].is_ascii_digit() => {
                let mut b = b;
                while !func && h.get(b) == Some(&b'.') && lang != "Go" {
                    b += 1 + h[b + 1..].iter().take_while(|&&c| word_byte(c)).count()
                }
                out.names.push((owner + &show(&h[a..b]), a, !func));
                out.block = Some(if func { Block::Func } else { Block::Type });
            }
            _ if !func && i + 1 >= all.len() => out.block = Some(Block::Open),
            _ => {}
        }
    }
    if out.block.is_some() {
        return out;
    }
    if lang == "Rust" {
        let lead: &[&[u8]] = &[b"unsafe", b"default", b"const"];
        let first = all.iter().find(|w| !lead.contains(&&h[w.0..w.1]));
        if let Some(&(a, _)) = first.filter(|w| &h[w.0..w.1] == b"impl") {
            let end = all
                .iter()
                .find(|w| &h[w.0..w.1] == b"where")
                .map_or(h.len(), |w| w.0);
            out.names.push((show(&h[a..end]), a, true));
            out.block = Some(Block::Type);
        }
        return out;
    }
    if lang == "Swift" && inside {
        if let Some(&(a, b)) = all
            .iter()
            .rfind(|w| matches!(&h[w.0..w.1], b"init" | b"deinit" | b"subscript"))
        {
            out.names.push((show(&h[a..b]), a, false));
            out.block = Some(Block::Func);
        }
        return out;
    }
    if matches!(lang, "JavaScript" | "TypeScript") {
        if let Some((name, at)) = script_function(h) {
            out.names.push((name, at, false));
            out.block = Some(Block::Func);
        }
    }
    out
}
/// Methods, and functions stored in a variable or property.
fn script_function(h: &[u8]) -> Option<(String, usize)> {
    let end = h.len()
        - h.iter()
            .rev()
            .take_while(|c| c.is_ascii_whitespace())
            .count();
    let h = &h[..end];
    // Statements may end without a semicolon, so use the last whole line.
    let (mut from, mut comma, mut depth) = (0, 0, 0);
    for (i, &c) in h.iter().enumerate() {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = (depth - 1).max(0),
            b'\n' | b'\r' if depth == 0 => {
                from = i + 1;
                comma = i + 1
            }
            b',' if depth == 0 => comma = i + 1,
            _ => {}
        }
    }
    let attempt = |from: usize| -> Option<(String, usize)> {
        let l = &h[from..];
        let all = words(l);
        let stored = l.ends_with(b"=>") || all.iter().any(|w| &l[w.0..w.1] == b"function");
        if stored {
            let end = assigns(l).or_else(|| outside(l, |i| l[i] == b':'))?;
            let end = outside(&l[..end], |i| l[i] == b':').unwrap_or(end);
            let (a, b) = before(l, end)?;
            return Some((show(&l[a..b]), from + a));
        }
        let (open, close) = *groups(l).first()?;
        let (a, b) = before(l, open)?;
        let lead: &[&[u8]] = &[
            b"async",
            b"get",
            b"set",
            b"static",
            b"public",
            b"private",
            b"protected",
            b"override",
            b"readonly",
            b"abstract",
            b"export",
            b"default",
        ];
        let plain = l[..a]
            .iter()
            .all(|&c| c.is_ascii_whitespace() || word_byte(c) || c == b'*' || c == b'#');
        let tail = l[close + 1..].iter().find(|c| !c.is_ascii_whitespace());
        (plain
            && all
                .iter()
                .take_while(|w| w.0 < a)
                .all(|w| lead.contains(&&l[w.0..w.1]))
            && !CONTROL.contains(&&l[a..b])
            && tail.is_none_or(|&c| c == b':'))
        .then(|| (show(&l[a..b]), from + a))
    };
    attempt(from).or_else(|| attempt(comma))
}
/// Languages that use braces.
fn braces(lang: &str, text: &[u8]) -> Vec<(usize, Symbol)> {
    let mut m = mask(lang, text);
    let native = matches!(lang, "C" | "C++" | "C#");
    let css = lang == "CSS";
    let mut out = vec![];
    let mut frames: Vec<Frame> = vec![];
    let mut saved: Vec<(Vec<Frame>, i32, usize)> = vec![];
    let (mut paren, mut start, mut i) = (0, 0, 0);
    let mut fresh = true;
    while i <= m.len() {
        let c = m.get(i).copied().unwrap_or(0);
        if fresh && native && c == b'#' {
            // Every branch of a conditional starts from the same nesting.
            let mut end = eol(&m, i);
            while end > i && m[end - 1] == b'\\' && end < m.len() {
                let next = end + if m[end..].starts_with(b"\r\n") { 2 } else { 1 };
                end = eol(&m, next.min(m.len()));
            }
            let word = words(&m[i..end]).first().map(|w| i + w.0..i + w.1);
            match word.map(|w| m[w].to_vec()).as_deref() {
                Some(b"if" | b"ifdef" | b"ifndef") => saved.push((frames.clone(), paren, start)),
                Some(b"else" | b"elif" | b"elifdef" | b"elifndef") => {
                    if let Some(v) = saved.last() {
                        (frames, paren, _) = v.clone();
                        start = i;
                    }
                }
                Some(b"endif") => {
                    saved.pop();
                }
                _ => {}
            }
            for v in &mut m[i..end] {
                if *v != b'\n' && *v != b'\r' {
                    *v = b' '
                }
            }
            i = end.max(i + 1);
            continue;
        }
        fresh = c == b'\n' || c == b'\r' || fresh && (c == b' ' || c == b'\t');
        match c {
            b'(' | b'[' => paren += 1,
            b')' | b']' => paren = (paren - 1).max(0),
            b'{' | b';' | b'}' | 0 => {
                let from = start.max(i.saturating_sub(HEAD));
                let depth = frames.iter().filter(|f| f.named).count();
                let inside = !matches!(
                    frames.last().map(|f| f.kind),
                    Some(Block::Func | Block::Code)
                );
                let wanted = match c {
                    b'{' => true,
                    b';' => matches!(lang, "Rust" | "C#" | "Kotlin" | "Swift" | "Go"),
                    _ => matches!(lang, "Kotlin" | "Swift" | "Go"),
                };
                let mut found = Found::default();
                if paren == 0 && wanted && from < i.min(m.len()) {
                    let h = &m[from..i];
                    if css {
                        let lead = h.iter().take_while(|c| c.is_ascii_whitespace()).count();
                        let name = show(&text[from + lead..i]);
                        let step = name.starts_with(|c: char| c.is_ascii_digit())
                            || name == "from"
                            || name == "to";
                        if !name.is_empty() && !step {
                            let group = name.starts_with('@');
                            found.names.push((name, lead, group));
                            found.block = Some(Block::Type);
                        }
                    } else if c_like(lang) {
                        found = c_header(lang, h, inside, c)
                    } else {
                        found = keyword_header(lang, h, inside);
                        if lang == "Rust" && c == b';' {
                            found.names.retain(|n| !h[..n.1].ends_with(b"mod "));
                        }
                    }
                }
                let named = !found.names.is_empty();
                for (name, at, group) in found.names {
                    out.push((
                        from + at,
                        Symbol {
                            name,
                            line: 0,
                            depth,
                            group,
                        },
                    ));
                }
                if c == b'{' {
                    frames.push(Frame {
                        kind: found.block.unwrap_or(Block::Code),
                        named,
                        paren,
                        start,
                    });
                    paren = 0;
                    start = i + 1;
                } else if c == b'}' {
                    start = i + 1;
                    paren = 0;
                    if let Some(f) = frames.pop() {
                        // Braces inside ( ) belong to the surrounding header.
                        if f.paren > 0 {
                            start = f.start
                        }
                        paren = f.paren;
                    }
                } else if paren == 0 {
                    start = i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}
/// Languages where one line is enough to recognise a name.
fn by_line(lang: &str, text: &[u8]) -> Vec<Symbol> {
    let plain = matches!(lang, "Markdown" | "INI" | "TOML" | "Makefile" | "Batch");
    let masked = if plain {
        text.to_vec()
    } else {
        mask(lang, text)
    };
    let indented = matches!(lang, "Python" | "Ruby" | "PowerShell");
    let mut out: Vec<Symbol> = vec![];
    let mut open: Vec<usize> = vec![];
    let mut fence = false;
    for (line, (a, b)) in lines(text).into_iter().enumerate() {
        let l = &masked[a..b.min(a + HEAD)];
        let lead = l.iter().take_while(|c| c.is_ascii_whitespace()).count();
        let t = &l[lead..];
        if t.is_empty() {
            continue;
        }
        let mut push = |name: String, depth: usize, group: bool| {
            if !name.is_empty() {
                out.push(Symbol {
                    name,
                    line,
                    depth,
                    group,
                })
            }
        };
        match lang {
            "Markdown" => {
                if t.starts_with(b"```") || t.starts_with(b"~~~") {
                    fence = !fence
                }
                let n = t.iter().take_while(|&&c| c == b'#').count();
                if !fence && lead < 4 && (1..=6).contains(&n) && t.get(n) == Some(&b' ') {
                    let name = show(&t[n..]);
                    push(name.trim_end_matches('#').trim().into(), n - 1, n == 1);
                }
                continue;
            }
            "INI" | "TOML" => {
                if t[0] == b'[' {
                    if let Some(end) = t.iter().rposition(|&c| c == b']') {
                        let name = String::from_utf8_lossy(&t[..end]);
                        push(show(name.trim_matches(['[', ']']).as_bytes()), 0, true);
                    }
                }
                continue;
            }
            "Makefile" => {
                let end = t.iter().position(|&c| c == b':');
                if let Some(end) = end.filter(|_| lead == 0 && t[0] != b'.' && t[0] != b'#') {
                    let next = &t[end..];
                    if !next.starts_with(b":=")
                        && !next.starts_with(b"::=")
                        && !t[..end].contains(&b'=')
                    {
                        push(show(&t[..end]), 0, false)
                    }
                }
                continue;
            }
            "Batch" => {
                if t[0] == b':' && t.get(1).is_some_and(|&c| word_byte(c)) {
                    let end = t.iter().position(|c| c.is_ascii_whitespace());
                    push(show(&t[1..end.unwrap_or(t.len())]), 0, false)
                }
                continue;
            }
            _ => {}
        }
        // Words, treating the punctuation used inside names as part of them.
        let split = |t: &[u8]| -> Vec<String> {
            let extra: &[u8] = match lang {
                "Lua" => b".:",
                "Ruby" => b".:?!=",
                "PowerShell" => b"-:",
                "Perl" => b":",
                "Shell" => b"-.:",
                "SQL" => b".`\"[]#",
                "R" | "Pascal" => b".",
                _ => b"",
            };
            t.split(|&c| !word_byte(c) && !extra.contains(&c))
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .collect()
        };
        let w = split(t);
        if w.is_empty() {
            continue;
        }
        let low: Vec<_> = w.iter().map(|s| s.to_ascii_lowercase()).collect();
        // Skip modifiers, then expect one of the keywords, then the name.
        let after = |skip: &[&str], keys: &[&str], groups: &[&str], exact: bool| {
            let list = if exact { &w } else { &low };
            let i = list.iter().position(|s| !skip.contains(&s.as_str()))?;
            let key = list[i].as_str();
            let group = groups.contains(&key);
            (group || keys.contains(&key))
                .then(|| w.get(i + 1).cloned().map(|n| (n, group)))
                .flatten()
        };
        let called = t.contains(&b'(');
        let found = match lang {
            "Python" => after(&["async"], &["def"], &["class"], true),
            "Ruby" => after(&[], &["def"], &["class", "module"], true),
            "Perl" => after(&[], &["sub"], &["package"], true),
            "CMake" => after(&[], &["function", "macro"], &[], false),
            "PowerShell" => after(&[], &["function", "filter"], &["class", "enum"], false),
            "Visual Basic" => after(
                &[
                    "public",
                    "private",
                    "protected",
                    "friend",
                    "shared",
                    "overrides",
                    "overridable",
                    "mustoverride",
                    "overloads",
                    "partial",
                    "async",
                    "default",
                    "readonly",
                    "static",
                    "notinheritable",
                    "mustinherit",
                ],
                &["sub", "function", "property"],
                &[
                    "class",
                    "module",
                    "structure",
                    "interface",
                    "enum",
                    "namespace",
                ],
                false,
            ),
            "Pascal" => after(
                &["class"],
                &[
                    "procedure",
                    "function",
                    "constructor",
                    "destructor",
                    "operator",
                ],
                &["unit", "program", "library"],
                false,
            ),
            "Shell" if low[0] == "function" => w.get(1).cloned().map(|n| (n, false)),
            "Shell" => {
                let end = w[0].len();
                let rest: Vec<_> = t[end.min(t.len())..]
                    .iter()
                    .filter(|c| !c.is_ascii_whitespace())
                    .take(2)
                    .collect();
                (t.starts_with(w[0].as_bytes()) && rest == [&b'(', &b')'])
                    .then(|| (w[0].clone(), false))
            }
            "Lua" | "R" => {
                let at = w.iter().position(|s| s == "function");
                match at {
                    Some(0) if lang == "Lua" => w.get(1).cloned(),
                    Some(1) if w[0] == "local" => w.get(2).cloned(),
                    Some(i) if i > 0 && called => {
                        // name = function( but not call(function(
                        let mark = find(t, 0, b"function").unwrap_or(0);
                        let before = show(&t[..mark]);
                        (before.ends_with('=') || before.ends_with("<-")).then(|| w[i - 1].clone())
                    }
                    _ => None,
                }
                .map(|n| (n, false))
            }
            "SQL" if low[0] == "create" || low[0] == "alter" => {
                let kinds = [
                    "table",
                    "view",
                    "function",
                    "procedure",
                    "proc",
                    "trigger",
                    "index",
                    "type",
                    "schema",
                    "sequence",
                ];
                low.iter()
                    .take(6)
                    .position(|s| kinds.contains(&s.as_str()))
                    .and_then(|i| {
                        let next = low[i + 1..]
                            .iter()
                            .position(|s| {
                                !matches!(s.as_str(), "if" | "not" | "exists" | "concurrently")
                            })
                            .map(|n| i + 1 + n)?;
                        // Quoted names were blanked, so read the original text.
                        let _ = next;
                        let raw = split(&text[a + lead..b.min(a + HEAD)]);
                        let name = raw.get(next)?.clone();
                        Some((format!("{} {name}", low[i]), low[i] == "table"))
                    })
            }
            _ => None,
        };
        let Some((name, group)) = found else { continue };
        let mut depth = 0;
        if indented {
            open.retain(|&n| n < lead);
            depth = open.len();
            open.push(lead);
        }
        push(name, depth, group);
    }
    out
}
/// Everything worth listing, or None when the language has no such names.
pub fn symbols(lang: &str, text: &[u8]) -> Option<Vec<Symbol>> {
    match lang {
        "Plain text" | "Diff" | "HTML" | "JSON" | "XML" | "YAML" => None,
        "C" | "C#" | "C++" | "CSS" | "Go" | "Java" | "JavaScript" | "Kotlin" | "PHP" | "Rust"
        | "Swift" | "TypeScript" => {
            let mut found = braces(lang, text);
            found.sort_by_key(|v| v.0);
            let starts = lines(text);
            Some(
                found
                    .into_iter()
                    .map(|(at, mut s)| {
                        s.line = starts.partition_point(|l| l.0 <= at).saturating_sub(1);
                        s
                    })
                    .collect(),
            )
        }
        _ => Some(by_line(lang, text)),
    }
}

/// Text version, document and language that the list was built from.
pub type Look = (isize, &'static str, usize);
#[derive(Default)]
pub struct Outline {
    pub list: std::cell::OnceCell<HWND>,
    look: Look,
    /// Last state seen, and for how many ticks it has been unchanged.
    seen: Look,
    still: u8,
}
thread_local! {static EDITS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
pub fn edited() {
    EDITS.set(EDITS.get().wrapping_add(1))
}
impl App {
    /// Keep the list on the current document, waiting for a pause in typing.
    pub unsafe fn sync_outline(&mut self) {
        if !prefs::get().outline {
            return;
        }
        let d = self.d();
        let now = (d.s(2357, 0, 0), d.lang.name, EDITS.get());
        let o = &mut self.outline;
        if now != o.seen {
            o.seen = now;
            o.still = 0;
        }
        o.still = o.still.saturating_add(1);
        let other = (now.0, now.1) != (o.look.0, o.look.1);
        if now != o.look && (other || o.still > 5) {
            o.look = now;
            self.build_outline();
        }
        let line = self.d().s(2166, self.d().get(2008), 0) as usize;
        let at = UI.with(|u| {
            u.borrow()
                .skin
                .symbols
                .partition_point(|s| s.line <= line)
                .wrapping_sub(1) as isize
        });
        let list = self.symbol_list();
        if send(list, LB_GETCURSEL, 0, 0) != at {
            send(list, LB_SETCURSEL, at as usize, 0);
        }
    }
    unsafe fn build_outline(&mut self) {
        let d = self.d();
        let (found, about) = if d.page.is_some() || d.get(2006) > MOST {
            (vec![], "This file is too large to list")
        } else {
            match symbols(d.lang.name, &d.slice(0, d.get(2006))) {
                None => (vec![], "Nothing to list in this language"),
                Some(v) if v.is_empty() => (v, "Nothing found in this file"),
                Some(v) => (v, ""),
            }
        };
        let list = self.symbol_list();
        let same = UI.with(|u| {
            let s = &mut u.borrow_mut().skin;
            let same = s.symbols.len() == found.len();
            s.symbols = found;
            s.about = about;
            same
        });
        // Keep the scroll position while the number of entries stays the same.
        if !same {
            let count = UI.with(|u| u.borrow().skin.symbols.len());
            let top = send(list, LB_GETTOPINDEX, 0, 0);
            SendMessageW(list, WM_SETREDRAW, 0, 0);
            send(list, LB_SETCOUNT, count, 0);
            send(list, LB_SETTOPINDEX, top.max(0) as usize, 0);
            SendMessageW(list, WM_SETREDRAW, 1, 0);
        }
        ShowWindow(list, if about.is_empty() { SW_SHOWNA } else { SW_HIDE });
        redraw(list);
        InvalidateRect(self.h, null(), 0);
    }
    /// Go to the entry picked in the list.
    pub unsafe fn jump_symbol(&self) {
        let i = send(self.symbol_list(), LB_GETCURSEL, 0, 0) as usize;
        let line = UI.with(|u| u.borrow().skin.symbols.get(i).map(|s| s.line));
        let Some(line) = line else { return };
        let d = self.d();
        d.s(2232, line, 0);
        d.s(2024, line, 0);
        let row = d.s(2220, line, 0);
        d.s(2613, (row - 3).max(0) as usize, 0);
        SetFocus(d.h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// "depth:name@line" for every symbol.
    fn list(lang: &str, text: &str) -> String {
        symbols(lang, text.as_bytes())
            .unwrap()
            .iter()
            .map(|s| format!("{}:{}@{}", s.depth, s.name, s.line + 1))
            .collect::<Vec<_>>()
            .join("|")
    }
    #[test]
    fn rust() {
        let s = "use a::{b,c};\nstruct A;\npub struct B<'a>{x:&'a str}\nimpl<'a> B<'a> {\n  pub(crate) fn new(f: impl Fn(i32)) -> Self where Self: Sized {\n    let q='{'; let s=\"}}fn no() {\"; if x { y }\n  }\n}\n// fn gone() {}\ntrait T { fn need(&self); }\n#[cfg(test)]\nmod tests {\n  #[test]\n  fn it() { let r=r#\"\"{\"#; }\n}\nfn main() {}\n";
        assert_eq!(
            list("Rust", s),
            "0:A@2|0:B@3|0:impl<'a> B<'a>@4|1:new@5|0:T@10|1:need@10|0:tests@12|1:it@14|0:main@16"
        );
    }
    #[test]
    fn c_family() {
        let s = "#include <a.h>\n#define X(a) {\ntypedef struct { int a; } P;\nstruct Q { int a; };\nstatic int arr[] = { 1, 2 };\nint add(int a,\n        int b)\n{\n  if (a) { return b; }\n  for (;;) { go(); }\n}\nstruct Q *make(void) { return 0; }\n#ifdef W\nint one(int a) {\n#else\nint two(int a) {\n#endif\n  return 1;\n}\nint last(void) {}\n";
        assert_eq!(
            list("C", s),
            "0:Q@4|0:add@6|0:make@12|0:one@14|0:two@16|0:last@20"
        );
        let s = "namespace a::b {\ntemplate<class T = int> class Box final : public Base {\n public:\n  Box(int v) : x(v), y{2} { }\n  ~Box() { }\n  bool operator==(const Box& o) const { return true; }\n  int n{5};\n};\n}\nvoid a::Box::run(std::vector<int> v) noexcept(true) { auto f = [](int q) { return q; }; }\nTEST(Suite, Works) { }\nextern \"C\" { void plain() { } }\n";
        assert_eq!(list("C++", s), "0:a::b@1|1:Box@2|2:Box@4|2:~Box@5|2:operator==@6|0:a::Box::run@10|0:TEST(Suite, Works)@11|0:plain@12");
    }
    #[test]
    fn managed() {
        let s = "namespace My.App;\n[Serializable]\npublic class Shop<T> : Base where T : class {\n  public int Count { get; set; }\n  public Shop(int a) : base(a) { }\n  [Route(\"x\")] public async Task<int> Go<K>(K a) { foreach (var x in y) { } }\n  int Twice(int a) => a * 2;\n  string p = @\"c:\\\";\n}\nrecord Point(int X) { }\n";
        assert_eq!(
            list("C#", s),
            "0:My.App@1|0:Shop@3|1:Shop@5|1:Go@6|1:Twice@7|0:Point@10"
        );
        let s = "package a;\npublic class A extends B implements C {\n  @Override public void run() throws X, Y {\n    new Thread() { };\n    switch (a) { }\n  }\n  private static <T> List<T> of(T... a) { return null; }\n}\ninterface Z { int size(); }\n";
        assert_eq!(list("Java", s), "0:A@2|1:run@3|1:of@7|0:Z@9");
    }
    #[test]
    fn script() {
        let s = "import {a} from 'b'\nexport default function main({x, y}) {\n  if (x) { }\n}\nconst go = async (a, {b}) => {\n  run(() => { })\n}\nclass Cart extends Base {\n  #n = 1\n  constructor(a) { super(a) }\n  static async load({id}) { return /[{]/.test(id) }\n  get total() { return `${this.n} {` }\n}\nconst api = {\n  one() { },\n  two: function () { },\n  three: (a) => { },\n}\nfunction* gen() {}\ndescribe('x', () => { function inner() {} })\n";
        assert_eq!(list("JavaScript", s), "0:main@2|0:go@5|0:Cart@8|1:constructor@10|1:load@11|1:total@12|0:one@15|0:two@16|0:three@17|0:gen@19|0:inner@20");
        let s = "export interface P { a: string }\nenum E { A }\nclass S<T> {\n  private find<K>(a: K): Map<string, K> {\n    while (a) { }\n  }\n}\nconst f: Fn = (a: number): void => {\n}\n";
        assert_eq!(list("TypeScript", s), "0:P@1|0:E@2|0:S@3|1:find@4|0:f@8");
    }
    #[test]
    fn keyword_languages() {
        let s = "package a\ntype T struct {\n a int\n}\nfunc (t *T) Run(x func(int)) (int, error) {\n switch v := x.(type) { }\n}\nfunc Map[K any](a []K) []K { return nil }\n";
        assert_eq!(list("Go", s), "0:T@2|0:T.Run@5|0:Map@8");
        let s = "class A(val x: Int) : B() {\n  fun one() = 1\n  fun <T> List<T>.two(a: T): Int { return 1 }\n  companion object { fun three() {} }\n}\nobject D\n";
        assert_eq!(list("Kotlin", s), "0:A@1|1:one@2|1:two@3|1:three@4|0:D@6");
        let s = "struct A: B {\n  init(a: Int) { }\n  func go() -> Int { 1 }\n}\nextension A { }\n";
        assert_eq!(list("Swift", s), "0:A@1|1:init@2|1:go@3|0:A@5");
        let s = "<?php\nabstract class A extends B {\n  #[X] public static function &make(array $a = []): ?A { $f = function() { }; }\n}\nfunction top() { return A::class; }\n";
        assert_eq!(list("PHP", s), "0:A@2|1:make@3|0:top@5");
        let s = "a, b > c { color: red }\n@media (max-width: 9px) {\n  .x:hover { }\n}\n@keyframes k { 0% { } to { } }\n";
        assert_eq!(
            list("CSS", s),
            "0:a, b > c@1|0:@media (max-width: 9px)@2|1:.x:hover@3|0:@keyframes k@5"
        );
    }
    #[test]
    fn line_languages() {
        let s = "class A:\n    \"\"\"\n    def no(): pass\n    \"\"\"\n    async def go(self):\n        def inner(): pass\ndef top(): pass\n";
        assert_eq!(list("Python", s), "0:A@1|1:go@5|2:inner@6|0:top@7");
        assert_eq!(
            list(
                "Ruby",
                "module A\n  class B < C\n    def ok?(a)\n    end\n  end\nend\ndef self.x; end\n"
            ),
            "0:A@1|1:B@2|2:ok?@3|0:self.x@7"
        );
        assert_eq!(
            list("Lua", "function a.b:c() end\nlocal function d() end\nlocal e = function() end\nrun(function() end)\n"),
            "0:a.b:c@1|0:d@2|0:e@3"
        );
        assert_eq!(
            list(
                "Shell",
                "build() {\n  echo 'x() {'\n}\nfunction my-run {\n}\n# no() {\n"
            ),
            "0:build@1|0:my-run@4"
        );
        assert_eq!(
            list(
                "PowerShell",
                "function Get-It($a){\n}\n<#\nfunction No {}\n#>\nclass C {}\n"
            ),
            "0:Get-It@1|0:C@6"
        );
        assert_eq!(
            list("SQL", "CREATE TABLE IF NOT EXISTS \"users\" (id int);\ncreate or replace function dbo.f() returns int\n-- create table no\n"),
            "0:table \"users\"@1|0:function dbo.f@2"
        );
        assert_eq!(
            list("Markdown", "# A\n```\n# no\n```\n## B ##\n"),
            "0:A@1|1:B@5"
        );
        assert_eq!(list("TOML", "[a]\nb=1\n[[c.d]]\n"), "0:a@1|0:c.d@3");
        assert_eq!(
            list("Makefile", "A := 1\nall: b c\n\techo x: y\n"),
            "0:all@2"
        );
        assert_eq!(
            list("Batch", ":: note\n:start one\ngoto :start\n"),
            "0:start@2"
        );
        assert_eq!(
            list("R", "f <- function(x) x\nlapply(a, function(i) i)\n"),
            "0:f@1"
        );
        assert_eq!(
            list(
                "Visual Basic",
                "Public Class A\n Private Sub Go(a)\n End Sub\nEnd Class\n"
            ),
            "0:A@1|0:Go@2"
        );
        assert_eq!(
            list(
                "Pascal",
                "{ procedure No; }\nprocedure TForm.Go(a: Integer);\n"
            ),
            "0:TForm.Go@2"
        );
        assert_eq!(list("CMake", "function(my_add a)\n"), "0:my_add@1");
        assert!(symbols("JSON", b"{}").is_none());
    }
    #[test]
    fn line_breaks_of_every_kind() {
        assert_eq!(
            list("Python", "a\rdef b():\r\n  x\ndef c():"),
            "0:b@2|0:c@4"
        );
        assert_eq!(list("C", "int a;\r\n\r\nint b() {}\r"), "0:b@3");
    }
    /// Broken code must never crash the editor or hang it.
    #[test]
    fn damaged_text_is_safe() {
        let parts: &[&[u8]] = &[
            b"{",
            b"}",
            b"(",
            b")",
            b"[",
            b"]",
            b"\"",
            b"'",
            b"`",
            b"\\",
            b"/",
            b"/*",
            b"*/",
            b"//",
            b"#",
            b"#if\n",
            b"#else\n",
            b"=",
            b"=>",
            b":",
            b"::",
            b";",
            b"<",
            b">",
            b"@\"",
            b"R\"(",
            b"r#\"",
            b"'''",
            b"fn ",
            b"class ",
            b"function ",
            b"operator",
            b"template<",
            b"def ",
            b"create table ",
            b"impl ",
            b"~",
            b"a",
            b" ",
            b"\n",
            b"\r",
            b"\xff",
            "é".as_bytes(),
            b"--[[",
            b"<#",
            b"0",
            b".",
            b",",
            b"extern ",
            b"where ",
            b"func (",
            b"*",
            b"mod",
            b"fun <",
        ];
        let mut seed = 7u64;
        for round in 0..6000 {
            let mut text = vec![];
            for _ in 0..round % 40 {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                text.extend_from_slice(parts[(seed >> 33) as usize % parts.len()]);
            }
            for l in lang::LANGS.iter() {
                symbols(l.name, &text);
            }
        }
        let start = std::time::Instant::now();
        symbols("JavaScript", &b"[{a:1},(b),\n".repeat(80_000));
        symbols(
            "C++",
            &b"int a(int b) { if (c) { d(\"e\"); } }\n".repeat(80_000),
        );
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    }
}
