//! Underlines web addresses in any text, and opens them with Ctrl+click. Only the part
//! on the screen is looked at, so the size of a file doesn't matter.
use super::*;
use std::{ops::Range, time::Instant};

/// The underline. 14 is the line through text in formatted Markdown.
const LINK: usize = 15;
/// How much is looked at in one go, and on both sides of a click.
const MOST: usize = 256 * 1024;
const NEAR: usize = 4096;

/// Where the addresses in this text are.
fn find(t: &[u8]) -> Vec<Range<usize>> {
    let mut all = vec![];
    let mut i = 0;
    while i < t.len() {
        let inside = i > 0 && (t[i - 1].is_ascii_alphanumeric() || t[i - 1] == b'_');
        let n = match t[i] {
            b'h' | b'H' | b'w' | b'W' | b'm' | b'M' if !inside => address(&t[i..]),
            _ => 0,
        };
        if n > 0 {
            all.push(i..i + n)
        }
        i += n.max(1)
    }
    all
}
/// How much of this is an address, or 0.
fn address(t: &[u8]) -> usize {
    let starts = |s: &&str| t.len() > s.len() && t[..s.len()].eq_ignore_ascii_case(s.as_bytes());
    let kinds = ["https://", "http://", "www.", "mailto:"];
    let Some(kind) = kinds.iter().find(|s| starts(s)) else {
        return 0;
    };
    // Quotes and brackets that end an address in code.
    let ends = |b: &u8| b.is_ascii_whitespace() || b"<>\"'`|{}\\^".contains(b);
    let n = t.iter().position(ends).unwrap_or(t.len());
    let text = match std::str::from_utf8(&t[..n]) {
        Ok(s) => s,
        Err(e) => std::str::from_utf8(&t[..e.valid_up_to()]).unwrap_or(""),
    };
    let n = text
        .find(|c: char| c.is_whitespace() || c.is_control())
        .unwrap_or(text.len());
    let n = markdown::trimmed(t, n);
    let Some(rest) = text.get(kind.len()..n) else {
        return 0;
    };
    let real = match *kind {
        "www." => rest.contains('.'),
        "mailto:" => rest.contains('@'),
        _ => true,
    };
    let first = rest.chars().next();
    if real && first.is_some_and(|c| c.is_alphanumeric() || c == '[') {
        n
    } else {
        0
    }
}
/// What to open for an address in the text.
fn target(text: &str) -> String {
    let www = text
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case("www."));
    format!("{}{text}", if www { "https://" } else { "" })
}

unsafe fn get(h: HWND, m: u32, a: usize) -> usize {
    send(h, m, a, 0) as usize
}
/// The colour of the line, and a hand when the mouse is over it.
pub unsafe fn look(d: &Doc, dark: bool) {
    // The document map shows the same text, but too small for lines.
    let style = if GetDlgCtrlID(d.h) == 98 { 5 } else { 0 };
    d.s(2080, LINK, style);
    d.s(2680, LINK, style);
    d.s(2082, LINK, rgb(lang::Role::Func.color(dark)) as _);
    d.s(2682, LINK, rgb(chrome::colors(dark).accent) as _);
}
/// Underline the addresses on the screen, and a little above and below.
pub unsafe fn update(h: HWND) {
    if GetDlgCtrlID(h) != 99 {
        return;
    }
    if markdown::on(h) {
        // That view has links of its own.
        send(h, 2500, LINK, 0);
        send(h, 2505, 0, send(h, 2006, 0, 0));
        return;
    }
    let (top, rows) = (get(h, 2152, 0), get(h, 2370, 0) + 1);
    let first = get(h, 2221, top.saturating_sub(rows));
    let last = get(h, 2221, top + 2 * rows);
    let a = get(h, 2167, first);
    let b = get(h, 2136, last).min(a + MOST);
    let wanted = find(&markdown::read(h, a, b));
    let wanted = wanted.into_iter().map(|r| a + r.start..a + r.end);
    // Drawing them again would ask for another update, so only do it after a change.
    let mut now = vec![];
    let mut at = a;
    while at < b {
        let end = (send(h, 2509, LINK, at as _) as usize).min(b);
        if end <= at {
            break;
        }
        if send(h, 2507, LINK, at as _) != 0 {
            now.push(at..end)
        }
        at = end
    }
    let wanted: Vec<_> = wanted.collect();
    if now == wanted {
        return;
    }
    send(h, 2500, LINK, 0);
    send(h, 2505, a, (b - a) as _);
    for r in wanted {
        send(h, 2504, r.start, r.len() as _);
    }
}
thread_local! {
    /// Where the mouse went down with Ctrl, and when a link was opened.
    static DOWN: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    static OPENED: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}
pub unsafe fn press(h: HWND, pos: usize, ctrl: bool) {
    DOWN.set(ctrl.then_some(pos));
    if !ctrl {
        click(h, pos, false)
    }
}
pub unsafe fn release(h: HWND, pos: usize) {
    // Dragging with Ctrl selects more text, and a double-click must not open it twice.
    let short = |t: Instant| t.elapsed().as_millis() < GetDoubleClickTime() as u128;
    let twice = OPENED.get().is_some_and(short);
    if DOWN.take() == Some(pos) && !twice {
        click(h, pos, true)
    }
}
/// A click on underlined text. With Ctrl it opens.
unsafe fn click(h: HWND, pos: usize, open: bool) {
    if markdown::on(h) || send(h, 2507, LINK, pos as _) == 0 {
        return;
    }
    let line = get(h, 2166, pos);
    let a = get(h, 2167, line).max(pos.saturating_sub(NEAR));
    let b = get(h, 2136, line).min(pos + NEAR);
    let text = markdown::read(h, a, b);
    let Some(r) = find(&text).into_iter().find(|r| r.contains(&(pos - a))) else {
        return;
    };
    if open {
        OPENED.set(Some(Instant::now()))
    }
    let url = target(&String::from_utf8_lossy(&text[r]));
    markdown::follow(h, pos, &url, open);
}
#[cfg(test)]
mod tests {
    use super::*;
    fn all(t: &str) -> Vec<String> {
        let found = find(t.as_bytes());
        found.into_iter().map(|r| target(&t[r])).collect()
    }
    #[test]
    fn finds_addresses() {
        assert_eq!(
            all("See https://a.b/c_d_(e), (http://x.y/?q=1&r=2#z) or www.site.org."),
            [
                "https://a.b/c_d_(e)",
                "http://x.y/?q=1&r=2#z",
                "https://www.site.org"
            ]
        );
        assert_eq!(
            all("fetch('https://a.b/c',1);<a href=\"HTTP://d.e\">mailto:me@x.y</a>"),
            ["https://a.b/c", "HTTP://d.e", "mailto:me@x.y"]
        );
        assert_eq!(
            all("https://ü.de/文\u{3000}x http://[::1]:80/ http://localhost:3000"),
            [
                "https://ü.de/文",
                "http://[::1]:80/",
                "http://localhost:3000"
            ]
        );
    }
    #[test]
    fn leaves_other_text_alone() {
        for t in [
            "https://",
            "https://\"",
            "http://...",
            "www.",
            "www.x",
            "awww.a.b",
            "xhttp://a.b",
            "mailto:nobody",
            "file:///c:/a.exe",
            "javascript:alert(1)",
            "h",
            "",
        ] {
            assert!(all(t).is_empty(), "{t}");
        }
        // Half a character at the end, as at the edge of what is looked at.
        assert_eq!(find(b"https://a.b/\xe6\x96"), [0..12]);
        assert!(find(b"\xff\xfehttps://\xff").is_empty());
    }
}
