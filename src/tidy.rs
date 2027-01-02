//! Tidy, shrink and check JSON and XML. Only the space between the parts changes:
//! numbers, escapes, quotes and the order of names stay as they were typed. When
//! something is wrong, nothing changes and the mistake is shown instead.
use super::*;
use prefs::note;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    Tidy,
    Shrink,
    Check,
}
/// A mistake, the bytes to select for it and a sentence for the user.
#[derive(Debug)]
struct Fault {
    at: usize,
    len: usize,
    say: String,
}
type Checked<T> = Result<T, Fault>;
fn fault<T>(at: usize, len: usize, say: impl Into<String>) -> Checked<T> {
    Err(Fault {
        at,
        len,
        say: say.into(),
    })
}
#[derive(Clone, Copy)]
struct Style<'a> {
    job: Job,
    /// One step, what every line starts with, and the line ending.
    indent: &'a str,
    base: &'a str,
    eol: &'a str,
    /// Part of a file, which doesn't have to be complete by itself.
    part: bool,
    /// JSON with comments, such as a tsconfig.
    loose: bool,
}
struct Out<'a> {
    text: String,
    style: Style<'a>,
    /// The caret in the old text, and in the new one once it was passed.
    caret: usize,
    moved: Option<usize>,
}
impl<'a> Out<'a> {
    fn new(style: Style<'a>, caret: usize, size: usize) -> Self {
        Self {
            text: String::with_capacity(size + size / 4),
            style,
            caret,
            moved: None,
        }
    }
    fn line(&mut self, depth: usize) {
        self.text += self.style.eol;
        self.text += self.style.base;
        for _ in 0..depth {
            self.text += self.style.indent
        }
    }
    /// Copy a part that was at `at`.
    fn put(&mut self, s: &str, at: usize) {
        if self.moved.is_none() && self.caret <= at + s.len() {
            self.moved = Some(self.text.len() + self.caret.saturating_sub(at));
        }
        self.text += s
    }
    fn done(self) -> (String, usize) {
        let caret = self.moved.unwrap_or(self.text.len());
        (self.text, caret)
    }
}
/// The line of a position, counted from 1.
fn line_of(text: &str, at: usize) -> usize {
    scan::breaks(&text.as_bytes()[..at]) + 1
}
fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}
fn breaks(b: &[u8]) -> bool {
    b.iter().any(|b| matches!(b, b'\r' | b'\n'))
}
/// The word at `at`, for a message about it.
fn word(text: &str, at: usize) -> &str {
    let end = |c: char| c.is_whitespace() || ",:[]{}\"'/".contains(c);
    let n = text[at..].find(end).unwrap_or(text.len() - at);
    let n = n.max(text[at..].chars().next().map_or(0, char::len_utf8));
    &text[at..at + n]
}
fn short(s: &str) -> String {
    let mut out: String = s.chars().take(30).collect();
    if out.len() < s.len() {
        out.push('\u{2026}')
    }
    out
}

/// The end of the text that starts with the quote at `at`.
fn json_text(text: &str, at: usize, strict: bool) -> Checked<usize> {
    let b = text.as_bytes();
    let mut i = at + 1;
    loop {
        // Most characters mean nothing special.
        i += match b[i..]
            .iter()
            .position(|&c| c < b' ' || matches!(c, b'"' | b'\\'))
        {
            Some(n) => n,
            None => b.len() - i,
        };
        match b.get(i) {
            Some(b'"') => return Ok(i + 1),
            Some(b'\\') => {
                let next = text[i + 1..].chars().next();
                match next {
                    Some('"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't') => i += 2,
                    Some('u') => {
                        let hex = b.get(i + 2..i + 6);
                        if !hex.is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) {
                            return fault(
                                i,
                                2,
                                "\\u 后面需要四位十六进制数字（0-9、a-f）",
                            );
                        }
                        i += 6
                    }
                    Some('\r' | '\n') | None => {
                        return fault(at, i - at, "这段文本缺少结束引号")
                    }
                    Some(c) => {
                        let say =
                            format!("\\{c} 在 JSON 中没有含义。反斜杠请写成 \\\\");
                        return fault(i, 1 + c.len_utf8(), say);
                    }
                }
            }
            Some(b'\r' | b'\n') | None => {
                return fault(at, i - at, "这段文本缺少结束引号");
            }
            Some(b'\t') if strict => {
                return fault(i, 1, "文本中的制表符请写成 \\t");
            }
            Some(b'\t') => i += 1,
            Some(_) => return fault(i, 1, "此处有一个不可见的控制字符"),
        }
    }
}
/// The end of a number, or None if it isn't one.
fn json_number(b: &[u8]) -> Option<usize> {
    let digits = |i: usize| b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut i = (b[0] == b'-') as usize;
    let whole = digits(i);
    if whole == 0 || whole > 1 && b[i] == b'0' {
        return None;
    }
    i += whole;
    if b.get(i) == Some(&b'.') {
        let n = digits(i + 1);
        if n == 0 {
            return None;
        }
        i += 1 + n
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let sign = matches!(b.get(i + 1), Some(b'+' | b'-')) as usize;
        let n = digits(i + 1 + sign);
        if n == 0 {
            return None;
        }
        i += 1 + sign + n
    }
    Some(i)
}
/// The end of a value that isn't a list or an object.
fn json_value(text: &str, at: usize, strict: bool) -> Checked<usize> {
    let c = text.as_bytes()[at];
    if c == b'"' {
        return json_text(text, at, strict);
    }
    let w = word(text, at);
    if matches!(w, "true" | "false" | "null") {
        return Ok(at + w.len());
    }
    if c == b'-' || c.is_ascii_digit() {
        if json_number(w.as_bytes()) == Some(w.len()) {
            return Ok(at + w.len());
        }
        let digits = w.trim_start_matches('-');
        let say = if digits.len() > 1 && digits.starts_with('0') && !digits.starts_with("0.") {
            "数字不能以 0 开头".to_owned()
        } else {
            format!("{} 不是 JSON 中的有效数字", short(w))
        };
        return fault(at, w.len(), say);
    }
    let better = match w.to_ascii_lowercase().as_str() {
        "true" => "true",
        "false" => "false",
        "null" | "none" | "nil" | "undefined" | "nan" => "null",
        _ if c == b'\'' => {
            return fault(at, 1, "文本需要使用双引号，而不是单引号");
        }
        _ => {
            return fault(
                at,
                w.len(),
                format!("文本需要使用双引号：\"{}\"", short(w)),
            )
        }
    };
    fault(
        at,
        w.len(),
        format!("{w} 不是 JSON 中的有效值。请使用 {better}"),
    )
}
/// Returns the new text, the caret in it and the number of separate values.
fn json(text: &str, style: Style, caret: usize) -> Checked<((String, usize), usize)> {
    #[derive(PartialEq, Clone, Copy)]
    enum Want {
        Value,
        Name,
        Colon,
        Comma,
    }
    let b = text.as_bytes();
    let strict = style.job == Job::Check;
    let shrink = style.job == Job::Shrink;
    let mut out = Out::new(style, caret, text.len());
    // Every open { or [ and where it is.
    let mut open: Vec<(u8, usize)> = vec![];
    let mut want = Want::Value;
    let mut values = 0;
    // The last comma, here and in the new text, until something follows it.
    let mut comma: Option<(usize, usize)> = None;
    // Whether the { or [ was the last thing, and where the last part ended.
    let mut fresh = false;
    let mut end = 0;
    // A comment up to the end of the line was the last thing.
    let mut noted = false;
    let mut i = 0;
    loop {
        let from = i;
        while i < b.len() && is_space(b[i]) {
            i += 1
        }
        let broken = breaks(&b[from..i]);
        let Some(&c) = b.get(i) else { break };
        let at = i;
        let depth = open.len();
        if c == b'/' && matches!(b.get(i + 1), Some(b'/' | b'*')) {
            if strict && !style.loose {
                return fault(at, 2, "JSON 中不允许注释");
            }
            let line = b[i + 1] == b'/';
            i = if line {
                scan::line_end(&b[i..]).map_or(b.len(), |n| i + n)
            } else {
                match text[i + 2..].find("*/") {
                    Some(n) => i + n + 4,
                    None => return fault(at, 2, "此注释缺少结束符 */"),
                }
            };
            if shrink {
                continue;
            }
            if !out.text.is_empty() {
                if broken || noted {
                    let more =
                        want == Want::Colon || want == Want::Value && end > 0 && b[end - 1] == b':';
                    out.line(depth + more as usize)
                } else if !out.text.ends_with(' ') {
                    out.text.push(' ')
                }
            }
            out.put(text[at..i].trim_end(), at);
            noted = line;
            fresh = false;
            // It doesn't count as the end of the part before it.
            continue;
        }
        let close = matches!(c, b'}' | b']');
        if close {
            let Some(&(start, from)) = open.last() else {
                return fault(at, 1, format!("这个 {} 没有对应的起始符号", c as char));
            };
            if start + 2 != c {
                let say = format!(
                    "这个 {0} 无法闭合第 {2} 行的 {1}",
                    c as char,
                    start as char,
                    line_of(text, from)
                );
                return fault(at, 1, say);
            }
            if let Some((here, there)) = comma {
                if strict && !style.loose {
                    return fault(
                        here,
                        1,
                        format!("{} 前面多了一个逗号", c as char),
                    );
                }
                out.text.remove(there);
                // The caret is behind it or not known yet.
                if let Some(m) = out.moved.as_mut().filter(|m| **m > there) {
                    *m -= 1
                }
                comma = None;
            } else if want == Want::Colon {
                return fault(end, 0, "此名称后面缺少冒号和值");
            } else if want == Want::Value && b[end - 1] == b':' {
                return fault(end - 1, 1, "此冒号后面缺少值");
            }
            open.pop();
            if !shrink && !fresh {
                out.line(depth - 1)
            }
            out.put(&text[at..at + 1], at);
            i += 1;
            (end, fresh, noted) = (i, false, false);
            want = Want::Comma;
            continue;
        }
        match want {
            Want::Comma if depth == 0 => {
                // Several values, one on each line.
                if !broken {
                    let len = word(text, at).len();
                    return fault(at, len, "JSON 结束之后还有多余文本");
                }
                if shrink {
                    out.text += style.eol;
                    out.text += style.base;
                }
                want = Want::Value;
            }
            Want::Comma => {
                if c != b',' {
                    let say = if c == b':' {
                        "此处的冒号是多余的"
                    } else {
                        "此处后面缺少逗号"
                    };
                    return if c == b':' {
                        fault(at, 1, say)
                    } else {
                        fault(end, 0, say)
                    };
                }
                if noted {
                    out.line(depth);
                    noted = false;
                }
                comma = Some((at, out.text.len()));
                out.put(",", at);
                i += 1;
                end = i;
                want = if open[depth - 1].0 == b'{' {
                    Want::Name
                } else {
                    Want::Value
                };
                continue;
            }
            Want::Colon => {
                if c != b':' {
                    return fault(end, 0, "此名称后面缺少冒号");
                }
                if noted {
                    out.line(depth + 1);
                    noted = false;
                }
                out.put(":", at);
                if !shrink {
                    out.text.push(' ')
                }
                i += 1;
                end = i;
                want = Want::Value;
                continue;
            }
            _ => {}
        }
        // A name or a value starts here.
        if c == b',' {
            let say = if comma.is_some() {
                "多了一个逗号"
            } else {
                "此逗号前面缺少内容"
            };
            return fault(at, 1, say);
        }
        let after_colon = end > 0 && b[end - 1] == b':' && want == Want::Value;
        if !shrink {
            if after_colon {
                if noted {
                    out.line(depth + 1)
                } else if out.text.ends_with('/') {
                    out.text.push(' ')
                }
            } else if !out.text.is_empty() {
                out.line(depth)
            }
        }
        (comma, noted, fresh) = (None, false, false);
        if want == Want::Name {
            if c != b'"' {
                let w = word(text, at);
                let say = if c == b'\'' {
                    "名称需要使用双引号，而不是单引号".to_owned()
                } else {
                    format!("名称需要使用双引号：\"{}\"", short(w))
                };
                return fault(at, w.len(), say);
            }
            i = json_text(text, at, strict)?;
            want = Want::Colon;
        } else if matches!(c, b'{' | b'[') {
            open.push((c, at));
            i += 1;
            fresh = true;
            want = if c == b'{' { Want::Name } else { Want::Value };
        } else {
            i = json_value(text, at, strict)?;
            want = Want::Comma;
        }
        values += (depth == 0) as usize;
        out.put(&text[at..i], at);
        end = i;
    }
    if let Some(&(c, at)) = open.last() {
        return fault(at, 1, format!("这个 {} 没有闭合", c as char));
    }
    Ok((out.done(), values))
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Text, and whether it's only space.
    Text(bool),
    /// A tag, whether it closes itself, and the index of its closing tag.
    Open(bool, u32),
    Close,
    Comment,
    Data,
    /// `<?…?>` and `<!DOCTYPE…>`.
    Extra,
}
struct Part {
    kind: Kind,
    at: u32,
    end: u32,
    /// Holds text of its own, so the space in it matters.
    text: bool,
}
fn name_len(s: &str) -> usize {
    let start = |c: char| c.is_alphabetic() || c == '_' || c == ':' || c as u32 >= 0x80;
    let more = |c: char| start(c) || c.is_ascii_digit() || c == '-' || c == '.';
    if !s.starts_with(start) {
        return 0;
    }
    s.find(|c| !more(c)).unwrap_or(s.len())
}
/// Every & has to start something like `&amp;`.
fn entities(text: &str, from: usize, to: usize, known: bool) -> Checked<()> {
    let mut i = from;
    while let Some(n) = text[i..to].find('&') {
        let at = i + n;
        let rest = &text[at + 1..to];
        let len = rest.find(';').unwrap_or(0);
        let name = &rest[..len];
        let ok = if let Some(code) = name.strip_prefix('#') {
            match code.strip_prefix('x') {
                Some(hex) => !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()),
                None => !code.is_empty() && code.bytes().all(|b| b.is_ascii_digit()),
            }
        } else {
            len > 0 && name_len(name) == len
        };
        if !ok {
            return fault(at, 1, "文本中的 & 请写成 &amp;");
        }
        let usual = matches!(name, "amp" | "lt" | "gt" | "quot" | "apos");
        if !known && !usual && !name.starts_with('#') {
            return fault(at, len + 2, format!("&{name}; 在此文件中未定义"));
        }
        i = at + 1;
    }
    Ok(())
}
/// Checks a tag from its `<` on. Returns its end, the length of its name, whether it
/// closes itself and whether it keeps its space.
fn xml_tag(text: &str, at: usize, known: bool) -> Checked<(usize, usize, bool, bool)> {
    let b = text.as_bytes();
    let name = name_len(&text[at + 1..]);
    if name == 0 {
        return fault(at, 1, "不作为标签开头的 < 请写成 &lt;");
    }
    let mut seen: Vec<&str> = vec![];
    let mut keep = false;
    let mut i = at + 1 + name;
    loop {
        let from = i;
        while i < b.len() && is_space(b[i]) {
            i += 1
        }
        match b.get(i) {
            Some(b'>') => return Ok((i + 1, name, false, keep)),
            Some(b'/') if b.get(i + 1) == Some(&b'>') => return Ok((i + 2, name, true, keep)),
            Some(b'<') | None => return fault(at, 1 + name, "此标签缺少结束符 >"),
            _ => {}
        }
        let n = name_len(&text[i..]);
        if n == 0 {
            let c = text[i..].chars().next().unwrap_or(' ');
            return fault(i, c.len_utf8(), format!("标签中不能出现 {c}"));
        }
        if i == from {
            return fault(i, n, "此属性前面缺少空格");
        }
        let (start, attribute) = (i, &text[i..i + n]);
        i += n;
        while i < b.len() && is_space(b[i]) {
            i += 1
        }
        if b.get(i) != Some(&b'=') {
            return fault(
                start,
                n,
                format!("{0} 需要一个值：{0}=\"\u{2026}\"", short(attribute)),
            );
        }
        i += 1;
        while i < b.len() && is_space(b[i]) {
            i += 1
        }
        let Some(&quote) = b.get(i).filter(|q| matches!(q, b'"' | b'\'')) else {
            return fault(
                start,
                n,
                format!("{} 的值需要加引号", short(attribute)),
            );
        };
        let Some(len) = text[i + 1..].find(quote as char) else {
            return fault(i, 1, "此值缺少结束引号");
        };
        let value = i + 1..i + 1 + len;
        if let Some(n) = text[value.clone()].find('<') {
            // Often the closing quote is missing and the next one is much further on.
            if breaks(&b[value.start..value.start + n]) {
                return fault(i, 1, "此值缺少结束引号");
            }
            return fault(value.start + n, 1, "值中的 < 请写成 &lt;");
        }
        entities(text, value.start, value.end, known)?;
        if seen.contains(&attribute) {
            return fault(
                start,
                n,
                format!("此标签中 {0} 出现了两次", short(attribute)),
            );
        }
        seen.push(attribute);
        keep |= attribute == "xml:space" && &text[value.clone()] == "preserve";
        i = value.end + 1;
    }
}
/// The end of `<!DOCTYPE …>`, which can hold definitions in [ ].
fn doctype(text: &str, at: usize) -> Option<usize> {
    let b = text.as_bytes();
    let (mut i, mut inside) = (at + 2, false);
    loop {
        match *b.get(i)? {
            q @ (b'"' | b'\'') => i += 1 + text[i + 1..].find(q as char)?,
            b'[' => inside = true,
            b']' => inside = false,
            b'<' if text[i..].starts_with("<!--") => i += 6 + text[i + 4..].find("-->")?,
            b'>' if !inside => return Some(i + 1),
            _ => {}
        }
        i += 1
    }
}
fn xml_parts(text: &str, style: Style) -> Checked<Vec<Part>> {
    let b = text.as_bytes();
    let strict = style.job == Job::Check && !style.part;
    let mut parts: Vec<Part> = vec![];
    // Open tags: where they are in `parts`, and their names.
    let mut open: Vec<(usize, &str)> = vec![];
    let mut roots = 0;
    // Definitions can add names such as &copy; so anything goes then.
    let mut known = style.job != Job::Check || style.part;
    let mut i = 0;
    while i < b.len() {
        let at = i;
        let rest = &text[at..];
        let mut own = false;
        let kind = if b[at] != b'<' {
            i = rest.find('<').map_or(b.len(), |n| at + n);
            let blank = b[at..i].iter().all(|&b| is_space(b));
            if !blank {
                if strict && open.is_empty() {
                    let skip = rest.len() - rest.trim_start().len();
                    let len = text[at + skip..i].trim_end().len();
                    let len = scan::line_end(&b[at + skip..at + skip + len]).unwrap_or(len);
                    return fault(at + skip, len, "文本必须位于标签内部");
                }
                entities(text, at, i, known)?;
                match open.last() {
                    Some(o) => parts[o.0].text = true,
                    None => own = true,
                }
            }
            Kind::Text(blank)
        } else if rest.starts_with("<!--") {
            let Some(n) = rest[4..].find("-->") else {
                return fault(at, 4, "此注释缺少结束符 -->");
            };
            if strict {
                if let Some(d) = rest[4..4 + n]
                    .find("--")
                    .or(rest[4..4 + n].ends_with('-').then(|| n - 1))
                {
                    return fault(at + 4 + d, 2, "注释中不允许出现 --");
                }
            }
            i = at + n + 7;
            Kind::Comment
        } else if rest.starts_with("<![CDATA[") {
            let Some(n) = rest.find("]]>") else {
                return fault(at, 9, "此 CDATA 段缺少结束符 ]]>");
            };
            match open.last() {
                Some(o) => parts[o.0].text = true,
                None if strict => return fault(at, 9, "文本必须位于标签内部"),
                None => own = true,
            }
            i = at + n + 3;
            Kind::Data
        } else if rest.starts_with("<?") {
            let Some(n) = rest.find("?>") else {
                return fault(at, 2, "缺少结束符 ?>");
            };
            let first = rest.starts_with("<?xml") && b.get(at + 5).is_some_and(|&b| is_space(b));
            if strict && first && at > 0 {
                return fault(
                    at,
                    5,
                    "<?xml \u{2026} ?> 声明必须位于文件最开头",
                );
            }
            i = at + n + 2;
            Kind::Extra
        } else if rest.starts_with("<!") {
            let Some(end) = doctype(text, at) else {
                return fault(at, 2, "缺少结束符 >");
            };
            known = true;
            i = end;
            Kind::Extra
        } else if rest.starts_with("</") {
            let n = name_len(&rest[2..]);
            let name = &rest[2..2 + n];
            i = at + 2 + n;
            while i < b.len() && is_space(b[i]) {
                i += 1
            }
            if n == 0 || b.get(i) != Some(&b'>') {
                return fault(at, 2 + n, "此结束标签不完整");
            }
            i += 1;
            let Some((o, wanted)) = open.pop() else {
                return fault(at, i - at, format!("</{}> 没有对应的起始标签", short(name)));
            };
            if wanted != name {
                let say = format!(
                    "</{0}> 无法闭合第 {2} 行的 <{1}>",
                    short(name),
                    short(wanted),
                    line_of(text, parts[o].at as usize)
                );
                return fault(at, i - at, say);
            }
            parts[o].kind = Kind::Open(false, parts.len() as u32);
            Kind::Close
        } else {
            let (end, name, closed, keep) = xml_tag(text, at, known)?;
            if open.is_empty() {
                roots += 1;
                if strict && roots > 1 {
                    return fault(at, 1 + name, "所有内容都必须位于同一个最外层标签之内");
                }
            }
            if !closed {
                open.push((parts.len(), &rest[1..1 + name]));
            }
            own = keep;
            i = end;
            Kind::Open(closed, parts.len() as u32)
        };
        parts.push(Part {
            kind,
            at: at as u32,
            end: i as u32,
            text: own,
        });
    }
    if let Some(&(o, name)) = open.last() {
        let say = format!("<{}> 没有闭合", short(name));
        return fault(parts[o].at as usize, 1 + name.len(), say);
    }
    if strict && roots == 0 {
        return fault(0, 0, "此文件中没有标签");
    }
    Ok(parts)
}
/// Write a tag with tidy space between its attributes. The ones that started on a
/// line of their own still do.
fn put_tag(out: &mut Out, text: &str, part: &Part, depth: usize) {
    let shrink = out.style.job == Job::Shrink;
    let b = text.as_bytes();
    let (mut i, end) = (part.at as usize, part.end as usize);
    while i < end {
        let from = i;
        if is_space(b[i]) {
            while is_space(b[i]) {
                i += 1
            }
            let last = matches!(b[i], b'>' | b'/');
            let equals = b[i] == b'=' || b[from - 1] == b'=';
            if equals || last && (shrink || b[i] == b'>') {
                continue;
            }
            if !shrink && !last && breaks(&b[from..i]) {
                out.line(depth + 1)
            } else {
                out.text.push(' ')
            }
            continue;
        }
        while i < end && !is_space(b[i]) {
            if matches!(b[i], b'"' | b'\'') {
                i += 1 + b[i + 1..end].iter().position(|&c| c == b[i]).unwrap_or(0);
            }
            i += 1
        }
        out.put(&text[from..i], from);
    }
}
fn xml(text: &str, style: Style, caret: usize) -> Checked<(String, usize)> {
    let parts = xml_parts(text, style)?;
    let shrink = style.job == Job::Shrink;
    let mut out = Out::new(style, caret, text.len());
    // Text beside the outermost tags means that this is the inside of something.
    let loose = parts
        .iter()
        .any(|p| p.text && !matches!(p.kind, Kind::Open(..)));
    if style.job == Job::Check || loose {
        out.put(text, 0);
        return Ok(out.done());
    }
    let mut depth = 0;
    let mut i = 0;
    // Line breaks since the last part, and whether that was an opening tag.
    let (mut lines, mut first) = (0, true);
    while let Some(p) = parts.get(i) {
        let (at, end) = (p.at as usize, p.end as usize);
        i += 1;
        if let Kind::Text(_) = p.kind {
            lines = scan::breaks(&text.as_bytes()[at..end]);
            continue;
        }
        if shrink && p.kind == Kind::Comment {
            continue;
        }
        if p.kind == Kind::Close {
            depth -= 1
        }
        if !shrink && !out.text.is_empty() {
            let follows = parts.get(i).is_none_or(|n| {
                n.kind == Kind::Text(true)
                    && breaks(&text.as_bytes()[n.at as usize..n.end as usize])
            });
            if p.kind == Kind::Comment && lines == 0 && !first && follows {
                out.text.push(' ')
            } else {
                // One empty line between parts is there for a reason.
                if lines > 1 && !first && p.kind != Kind::Close {
                    out.text += style.eol
                }
                out.line(depth)
            }
        }
        (lines, first) = (0, false);
        match p.kind {
            Kind::Open(false, close) => {
                let close = close as usize;
                let inside = &parts[i..close];
                let only_space = inside.iter().all(|p| matches!(p.kind, Kind::Text(_)));
                put_tag(&mut out, text, p, depth);
                if p.text || only_space {
                    // Leave everything up to the closing tag alone.
                    let to = parts[close].end as usize;
                    out.put(&text[end..to], end);
                    i = close + 1;
                } else {
                    depth += 1;
                    first = true;
                }
            }
            Kind::Open(true, _) => put_tag(&mut out, text, p, depth),
            _ => out.put(&text[at..end], at),
        }
    }
    Ok(out.done())
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Format {
    Json,
    Xml,
}
/// What the text looks like. The language of the tab only helps when that isn't clear.
fn guess(text: &str, language: &str) -> Result<Format, &'static str> {
    let head = text.get(..15).unwrap_or(text).to_ascii_lowercase();
    let page = head.starts_with("<!doctype html") || head.starts_with("<html");
    match text.as_bytes().first() {
        None => Err("这里还没有文本"),
        Some(b'<') if page || matches!(language, "HTML" | "PHP") => {
            Err("这看起来是 HTML，其中的空格有含义。只能整理 JSON 和 XML")
        }
        Some(b'<') => Ok(Format::Xml),
        Some(b'{' | b'[') => Ok(Format::Json),
        _ if language == "JSON" => Ok(Format::Json),
        _ if language == "XML" => Ok(Format::Xml),
        _ => Err("这看起来不是 JSON 或 XML"),
    }
}
/// Files that are JSON by name but may have comments.
fn loose(path: Option<&Path>) -> bool {
    let name = path.and_then(|p| p.file_name()).unwrap_or_default();
    let name = name.to_string_lossy().to_ascii_lowercase();
    [".jsonc", ".json5", ".code-workspace"]
        .iter()
        .any(|e| name.ends_with(e))
        || name.starts_with("tsconfig")
        || name.starts_with("jsconfig")
}
impl App {
    pub unsafe fn tidy(&mut self, job: Job) {
        let d = self.d();
        if d.page.is_some() {
            note("请先通过「文件 > 大文件」加载整个文件");
            return;
        }
        if job != Job::Check && d.fixed() {
            return;
        }
        // The selected mistake from last time isn't a selection to work on.
        let old = d.excuse();
        let (a, b) = Some(d.range()).filter(|r| *r != old).unwrap_or_default();
        let part = a != b;
        let (a, b) = if part { (a, b) } else { (0, d.get(2006)) };
        let Ok(all) = String::from_utf8(d.slice(a, b)) else {
            note("此文件不是文本文件");
            return;
        };
        let text = all.trim_matches(|c: char| c.is_ascii() && is_space(c as u8));
        let start = a + all.len()
            - all
                .trim_start_matches(|c: char| c.is_ascii() && is_space(c as u8))
                .len();
        let format = match guess(text, d.lang.name) {
            Ok(f) => f,
            Err(e) => {
                note(e);
                return;
            }
        };
        // The first line decides how far a selection is indented.
        let row = d.s(2166, start, 0) as usize;
        let from = d.s(2167, row, 0) as usize;
        let base = String::from_utf8(d.slice(from, d.s(2128, row, 0) as usize)).unwrap_or_default();
        let width = match d.get(2123) {
            0 => d.get(2121),
            n => n,
        };
        let indent = if d.get(2124) != 0 {
            "\t".to_owned()
        } else {
            " ".repeat(width)
        };
        let style = Style {
            job,
            indent: &indent,
            base: if part { &base } else { "" },
            eol: ["\r\n", "\r", "\n"][d.get(2030).min(2)],
            part,
            loose: loose(d.path.as_deref()),
        };
        let caret = d.get(2008).saturating_sub(start);
        let kind = if format == Format::Json {
            "JSON"
        } else {
            "XML"
        };
        let mut values = 1;
        let done = match format {
            Format::Json => json(text, style, caret).map(|(v, n)| {
                values = n;
                v
            }),
            Format::Xml => xml(text, style, caret),
        };
        let (new, caret) = match done {
            Ok(v) => v,
            Err(f) => {
                d.complain(start + f.at, f.len, &f.say);
                return;
            }
        };
        if job == Job::Check {
            note(if values > 1 {
                format!("有效的 JSON 行：{} 个值", group(values))
            } else {
                format!("有效的 {kind}")
            });
            return;
        }
        // Space around the whole text goes, but the last line keeps its end.
        let end = start + text.len();
        let (from, to) = if part { (start, end) } else { (0, b) };
        let last = if !part && end < b && breaks(&all.as_bytes()[end - a..]) {
            style.eol
        } else {
            ""
        };
        if from == start && to - end == last.len() && new == text {
            note(format!(
                "此 {kind} 已经是{}",
                if job == Job::Tidy {
                    "整理后的格式"
                } else {
                    "最小状态"
                }
            ));
            return;
        }
        let before = to - from;
        let after = new.len() + last.len();
        d.get(2078);
        d.put(from, to, &(new + last));
        d.get(2079);
        if part {
            d.s(2160, from, (from + after) as _);
        } else {
            d.s(2025, from + caret, 0);
        }
        d.get(2169);
        note(if job == Job::Tidy {
            format!("{kind} 已整理")
        } else {
            format!(
                "{kind} 已压缩，从 {} 字节减至 {} 字节",
                group(before),
                group(after)
            )
        });
    }
}
#[derive(Clone, Copy)]
struct Shown(HWND, (usize, usize));
impl Default for Shown {
    fn default() -> Self {
        Self(null_mut(), (0, 0))
    }
}
thread_local! {
    /// The editor that shows a mistake, and what is selected for it.
    static SHOWN: std::cell::Cell<Shown> = const { std::cell::Cell::new(Shown(null_mut(), (0, 0))) };
}
/// The text style of the message under a line.
pub const WARN: usize = 200;
impl Doc {
    /// Point at a mistake and say what it is, right under its line.
    pub unsafe fn complain(&self, at: usize, len: usize, say: &str) {
        let line = self.s(2166, at, 0) as usize;
        let end = (at + len).min(self.s(2136, line, 0) as usize).max(at);
        self.s(2232, line, 0);
        self.s(2160, at, end as _);
        self.get(2169);
        note(format!("第 {} 行：{say}", group(line + 1)));
        if compare::has(self.h) {
            // The rows under the lines are in use.
            return;
        }
        let text = CString::new(format!(" {say} ")).unwrap_or_default();
        self.s(2540, line, text.as_ptr() as _);
        self.s(2542, line, WARN as _);
        // Boxed, and in line with the text above.
        self.s(2548, 3, 0);
        self.get(2169);
        SHOWN.set(Shown(self.h, (at, end)));
    }
    /// Take the message away again. Returns what was selected for it.
    pub unsafe fn excuse(&self) -> (usize, usize) {
        let Shown(h, old) = SHOWN.get();
        if h != self.h {
            return (0, 0);
        }
        SHOWN.take();
        self.get(2547);
        old
    }
}
/// The text changed, so what was wrong may be right now.
pub unsafe fn changed(h: HWND) {
    if SHOWN.get().0 == h {
        SHOWN.take();
        // The editor is still busy with the change.
        PostMessageW(h, 2547, 0, 0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Dice;

    fn style(job: Job) -> Style<'static> {
        Style {
            job,
            indent: "  ",
            base: "",
            eol: "\n",
            part: false,
            loose: false,
        }
    }
    fn j(text: &str, job: Job) -> String {
        json(text, style(job), 0).map_or_else(|f| panic!("{f:?} in {text}"), |v| v.0 .0)
    }
    fn x(text: &str, job: Job) -> String {
        xml(text, style(job), 0).map_or_else(|f| panic!("{f:?} in {text}"), |v| v.0)
    }
    #[test]
    fn tidy_json() {
        let t = r#"{"a":[1,2.50,-3e+7],"b":{},"c":[ ],"é":"\u00e9\"x","d":{"n":null}}"#;
        let tidy = "{\n  \"a\": [\n    1,\n    2.50,\n    -3e+7\n  ],\n  \"b\": {},\n  \"c\": [],\n  \"é\": \"\\u00e9\\\"x\",\n  \"d\": {\n    \"n\": null\n  }\n}";
        assert_eq!(j(t, Job::Tidy), tidy);
        assert_eq!(j(tidy, Job::Shrink), t.replace("[ ]", "[]"));
        assert_eq!(j(tidy, Job::Tidy), tidy);
        // Comments stay where they are, and a comma too many goes.
        let t = "// top\n{\"a\":1, // one\n/* two */ \"b\" : /* x */ 2,\n// end\n}";
        let want = "// top\n{\n  \"a\": 1, // one\n  /* two */\n  \"b\": /* x */ 2\n  // end\n}";
        assert_eq!(j(t, Job::Tidy), want);
        assert_eq!(j(t, Job::Shrink), "{\"a\":1,\"b\":2}");
        assert_eq!(j("[1 // one\n,2]", Job::Tidy), "[\n  1 // one\n  ,\n  2\n]");
        assert_eq!(
            j("{\"a\":1}\n{\"a\": 2}\n", Job::Shrink),
            "{\"a\":1}\n{\"a\":2}"
        );
    }
    #[test]
    fn mistakes_in_json() {
        for (text, at, say) in [
            ("{\"a\": 1 \"b\": 2}", 7, "此处后面缺少逗号"),
            ("{\"a\" 1}", 4, "此名称后面缺少冒号"),
            ("{\"a\": }", 4, "此冒号后面缺少值"),
            (
                "{\"a\"}",
                4,
                "此名称后面缺少冒号和值",
            ),
            ("[1,]", 2, "] 前面多了一个逗号"),
            ("[1,,2]", 3, "多了一个逗号"),
            ("[,1]", 1, "此逗号前面缺少内容"),
            ("{\n\"a\": [1}", 9, "这个 } 无法闭合第 2 行的 ["),
            ("[1, 2", 0, "这个 [ 没有闭合"),
            ("[1]]", 3, "这个 ] 没有对应的起始符号"),
            ("[True]", 1, "True 不是 JSON 中的有效值。请使用 true"),
            ("[NaN]", 1, "NaN 不是 JSON 中的有效值。请使用 null"),
            (
                "['a']",
                1,
                "文本需要使用双引号，而不是单引号",
            ),
            ("[abc]", 1, "文本需要使用双引号：\"abc\""),
            ("{a: 1}", 1, "名称需要使用双引号：\"a\""),
            ("[\"abc]\n", 1, "这段文本缺少结束引号"),
            (
                "[\"C:\\dir\"]",
                4,
                "\\d 在 JSON 中没有含义。反斜杠请写成 \\\\",
            ),
            (
                "[\"\\u12\"]",
                2,
                "\\u 后面需要四位十六进制数字（0-9、a-f）",
            ),
            ("[012]", 1, "数字不能以 0 开头"),
            ("[1.]", 1, "1. 不是 JSON 中的有效数字"),
            ("[1] 2", 4, "JSON 结束之后还有多余文本"),
            ("[1] // no", 4, "JSON 中不允许注释"),
        ] {
            let f = json(text, style(Job::Check), 0).map(|v| v.0).unwrap_err();
            assert_eq!((f.at, f.say.as_str()), (at, say), "{text}");
        }
        for ok in [
            "1",
            "\"x\"",
            "[]",
            " {\"a\": [1, {\"b\": \"\\n\"}]} ",
            "[-0.5e-3]",
        ] {
            assert!(json(ok, style(Job::Check), 0).is_ok(), "{ok}");
        }
    }
    #[test]
    fn tidy_xml() {
        let t = "<?xml version=\"1.0\"?><!DOCTYPE a [<!ENTITY x \"y>\">]><a  one = '1'\ttwo=\"a  b\" ><b/><c >some <i>mixed</i> text</c><d></d><!-- note --><e><f/></e ></a>";
        let tidy = "<?xml version=\"1.0\"?>\n<!DOCTYPE a [<!ENTITY x \"y>\">]>\n<a one='1' two=\"a  b\">\n  <b/>\n  <c>some <i>mixed</i> text</c>\n  <d></d>\n  <!-- note -->\n  <e>\n    <f/>\n  </e >\n</a>";
        assert_eq!(x(t, Job::Tidy), tidy);
        assert_eq!(x(tidy, Job::Tidy), tidy);
        assert_eq!(
            x(
                "<a>\n  <b x=\"1\"\n     y=\"2\" />\n\n\n  <c/> <!-- c -->\n</a>",
                Job::Tidy
            ),
            "<a>\n  <b x=\"1\"\n    y=\"2\" />\n\n  <c/> <!-- c -->\n</a>"
        );
        assert_eq!(
            x(
                "<a>\n  <b x=\"1\"\n     y=\"2\" />\n  <!-- c -->\n  <c> 1 </c>\n</a>",
                Job::Shrink
            ),
            "<a><b x=\"1\" y=\"2\"/><c> 1 </c></a>"
        );
        let keep = "<a><b xml:space=\"preserve\">  <c/>  </b></a>";
        assert_eq!(x(keep, Job::Shrink), keep);
        assert_eq!(x("<a> </a>", Job::Tidy), "<a> </a>");
        assert_eq!(
            x("<a><![CDATA[ <b> ]]></a>", Job::Tidy),
            "<a><![CDATA[ <b> ]]></a>"
        );
        assert_eq!(x("one <b/> two", Job::Tidy), "one <b/> two");
    }
    #[test]
    fn mistakes_in_xml() {
        for (text, at, say) in [
            ("<a>\n<b></a>", 7, "</a> 无法闭合第 2 行的 <b>"),
            ("<a><b></b>", 0, "<a> 没有闭合"),
            ("<a/></b>", 4, "</b> 没有对应的起始标签"),
            ("<a/><b/>", 4, "所有内容都必须位于同一个最外层标签之内"),
            ("<a>x & y</a>", 5, "文本中的 & 请写成 &amp;"),
            ("<a>&nbsp;</a>", 3, "&nbsp; 在此文件中未定义"),
            (
                "<a>1 < 2</a>",
                5,
                "不作为标签开头的 < 请写成 &lt;",
            ),
            ("<a b=1/>", 3, "b 的值需要加引号"),
            ("<a b/>", 3, "b 需要一个值：b=\"\u{2026}\""),
            (
                "<a b=\"1\"c=\"2\"/>",
                8,
                "此属性前面缺少空格",
            ),
            ("<a b=\"1\" b=\"2\"/>", 9, "此标签中 b 出现了两次"),
            (
                "<a b=\"1>\n<c d=\"2\"/></a>",
                5,
                "此值缺少结束引号",
            ),
            ("<a <b/></a>", 0, "此标签缺少结束符 >"),
            ("<a/>text", 4, "文本必须位于标签内部"),
            (
                " <?xml version=\"1.0\"?><a/>",
                1,
                "<?xml \u{2026} ?> 声明必须位于文件最开头",
            ),
            (
                "<a><!-- x -- y --></a>",
                10,
                "注释中不允许出现 --",
            ),
            ("<a><!-- x", 3, "此注释缺少结束符 -->"),
            (
                "<a><![CDATA[x</a>",
                3,
                "此 CDATA 段缺少结束符 ]]>",
            ),
            ("<a></ a>", 3, "此结束标签不完整"),
        ] {
            let f = xml(text, style(Job::Check), 0).unwrap_err();
            assert_eq!((f.at, f.say.as_str()), (at, say), "{text}");
        }
        for ok in [
            "<a/>",
            "<?xml version='1.0'?>\n<!-- x -->\n<n:a xmlns:n=\"u\" b='\"'>&#233;&#xE9;&lt;</n:a>\n",
            "<!DOCTYPE a SYSTEM \"a.dtd\"><a>&own;</a>",
        ] {
            assert!(xml(ok, style(Job::Check), 0).is_ok(), "{ok}");
        }
    }
    fn some_json(dice: &mut Dice, deep: usize, out: &mut String) {
        let gap = |dice: &mut Dice| ["", "", " ", "\n", "\t ", "\r\n\r\n"][dice.roll(6)];
        match dice.roll(if deep > 5 { 6 } else { 9 }) {
            n @ 0..=5 => {
                *out += [
                    "1",
                    "-2.5e3",
                    "\"a, [b]: {c}\"",
                    "\"\\\"é\\\\\"",
                    "null",
                    "true",
                ][n]
            }
            n => {
                let list = n == 6;
                out.push(if list { '[' } else { '{' });
                for i in 0..dice.roll(4) {
                    if i > 0 {
                        out.push(',')
                    }
                    *out += gap(dice);
                    if !list {
                        *out += &format!("\"k{i}\"{}:", gap(dice))
                    }
                    *out += gap(dice);
                    some_json(dice, deep + 1, out);
                    *out += gap(dice);
                }
                *out += gap(dice);
                out.push(if list { ']' } else { '}' });
            }
        }
    }
    fn some_xml(dice: &mut Dice, deep: usize, out: &mut String) {
        let gap = |dice: &mut Dice| ["", "", " ", "\n  ", "\n\n\n"][dice.roll(5)];
        *out += ["<a", "<b c=\"x  y\"", "<é  d='>'\n e=\"/\""][dice.roll(3)];
        *out += ["", " ", "\n"][dice.roll(3)];
        let name = out[out.rfind('<').unwrap() + 1..].chars().next().unwrap();
        if deep > 5 || dice.roll(4) == 0 {
            *out += "/>";
            return;
        }
        out.push('>');
        for _ in 0..dice.roll(4) {
            *out += gap(dice);
            match dice.roll(8) {
                0 => *out += "text &amp; more",
                1 => *out += "<!-- c -->",
                2 => *out += "<![CDATA[<x> ]]>",
                _ => some_xml(dice, deep + 1, out),
            }
        }
        *out += gap(dice);
        *out += &format!("</{name}>");
    }
    /// Only space changes, doing it twice is the same as once, and the caret stays
    /// with its part.
    #[test]
    fn random_files() {
        let mut dice = Dice(3);
        // Space inside quotes counts.
        let parts = |s: &str| {
            let (mut out, mut quoted, mut skip) = (String::new(), false, false);
            for c in s.chars() {
                if quoted || !c.is_whitespace() {
                    out.push(c)
                }
                if !skip && c == '"' {
                    quoted = !quoted
                }
                skip = !skip && c == '\\';
            }
            out
        };
        let bare = |s: &str| s.split_whitespace().collect::<String>();
        for _ in 0..4000 {
            let mut t = String::new();
            some_json(&mut dice, 0, &mut t);
            let (tidy, small) = (j(&t, Job::Tidy), j(&t, Job::Shrink));
            assert_eq!(small, parts(&t));
            assert_eq!(j(&small, Job::Tidy), tidy);
            assert_eq!(j(&tidy, Job::Tidy), tidy);
            assert_eq!(j(&tidy, Job::Shrink), small);
            json(&t, style(Job::Check), 0).map(|_| ()).unwrap();
            let caret = (0..=t.len())
                .filter(|&i| t.is_char_boundary(i))
                .nth(dice.roll(t.chars().count() + 1))
                .unwrap();
            let (new, at) = json(&t, style(Job::Tidy), caret).map(|v| v.0).unwrap();
            assert!(new.is_char_boundary(at), "{caret} in {t:?}");
            if t[caret..].starts_with(|c: char| !c.is_whitespace()) {
                assert_eq!(bare(&t[caret..]), bare(&new[at..]), "{caret} in {t:?}");
            }

            let mut t = String::new();
            some_xml(&mut dice, 0, &mut t);
            let (tidy, small) = (x(&t, Job::Tidy), x(&t, Job::Shrink));
            assert_eq!(x(&tidy, Job::Tidy), tidy, "{t:?}");
            assert_eq!(x(&small, Job::Shrink), small, "{t:?}");
            assert_eq!(x(&tidy, Job::Shrink), small, "{t:?}");
            assert_eq!(bare(&tidy), bare(&t));
            xml(&t, style(Job::Check), 0).map(|_| ()).unwrap();
        }
    }
    /// Damaged files give a message and never bring the program down.
    #[test]
    fn damaged_files() {
        let mut dice = Dice(9);
        for i in 0..20_000 {
            let mut t = String::new();
            if i % 2 == 0 {
                some_json(&mut dice, 1, &mut t)
            } else {
                some_xml(&mut dice, 1, &mut t)
            }
            for _ in 0..1 + dice.roll(3) {
                let at = (0..=t.len())
                    .filter(|&i| t.is_char_boundary(i))
                    .nth(dice.roll(t.chars().count() + 1))
                    .unwrap();
                if dice.roll(2) == 0 {
                    t.insert_str(
                        at,
                        [
                            "\"", "<", ">", "/", "é", "\\", "{", "]", ",", ":", "&", "//", "/*",
                            "=", "'", "-->", "0", "\n",
                        ][dice.roll(18)],
                    );
                } else if at < t.len() {
                    t.remove(at);
                }
            }
            for job in [Job::Check, Job::Tidy, Job::Shrink] {
                for f in [json(&t, style(job), 3).err(), xml(&t, style(job), 3).err()]
                    .into_iter()
                    .flatten()
                {
                    assert!(
                        t.is_char_boundary(f.at) && t.is_char_boundary(f.at + f.len),
                        "{f:?} in {t:?}"
                    );
                }
            }
        }
        // Very deep files are no problem either.
        for deep in ["[".repeat(300_000), "{\"a\":".repeat(100_000)] {
            assert!(json(&deep, style(Job::Shrink), 0).is_err());
        }
        assert!(xml(&"<a>".repeat(200_000), style(Job::Shrink), 0).is_err());
    }
    #[test]
    fn what_it_is() {
        assert_eq!(guess("{}", "纯文本"), Ok(Format::Json));
        assert_eq!(guess("<a/>", "JSON"), Ok(Format::Xml));
        assert_eq!(guess("12", "JSON"), Ok(Format::Json));
        assert!(guess("<!DOCTYPE html><p>", "纯文本").is_err());
        assert!(guess("hello", "纯文本").is_err());
        assert!(loose(Some(Path::new("C:/x/tsconfig.app.json"))));
        assert!(!loose(Some(Path::new("package.json"))));
    }
}
