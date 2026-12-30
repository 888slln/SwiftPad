//! Two files side by side, with the same lines next to each other. Lines that only
//! one of them has face empty rows, so both sides are equally long and scroll as one.
use super::*;
use diff::Diff;
use prefs::note;
use std::cell::Cell;

/// Larger files would take too long to compare again while typing.
const MOST: usize = 64 * 1024 * 1024;
/// Line markers: changed, only on the left, only on the right.
const MARKS: [usize; 3] = [10, 11, 12];
/// Marks the words that differ.
const WORDS: usize = 10;
/// The text style of empty rows.
const FILL: usize = 201;
/// Height of the bar with the file names, and width of the overview.
pub const HEAD: i32 = 30;
pub const STRIP: i32 = 15;

type Place = (i32, i32, i32, i32);
/// What scrolling needs to know. It happens while the rest of the window is busy.
#[derive(Clone, Copy)]
struct Link {
    h: [HWND; 2],
    /// Empty rows above the first line. The editor can't show those itself, so its
    /// window moves down by as much.
    lead: [isize; 2],
    /// The row at the top, and how many there are.
    row: isize,
    rows: isize,
    place: [Place; 2],
    /// Whether both are on screen.
    shown: bool,
    strip: HWND,
    owner: HWND,
}
thread_local! {
    static LINK: Cell<Option<Link>> = const { Cell::new(None) };
    static EDITS: Cell<usize> = const { Cell::new(0) };
    /// The sides that were edited since the last comparison.
    static TOUCHED: Cell<[bool; 2]> = const { Cell::new([false; 2]) };
    static SPACES: Cell<bool> = const { Cell::new(false) };
    /// Editors whose scroll bars came or went, which they only do when on screen.
    static STALE: Cell<[usize; 2]> = const { Cell::new([0; 2]) };
    static WHEEL: Cell<i32> = const { Cell::new(0) };
    /// Rows, number of rows and marker of each difference, for the overview.
    static SPOTS: RefCell<Vec<(usize, usize, usize)>> = const { RefCell::new(vec![]) };
}
pub struct Pair {
    h: [HWND; 2],
    /// A tab that is only there for this and goes with it.
    spare: Option<HWND>,
    diff: Diff,
    /// The longest line, in characters.
    wide: usize,
    /// Only the ends of the lines differ.
    ends: bool,
    seen: usize,
    still: u32,
    /// How many rounds to wait after a change. More for files that take long.
    pause: u32,
    /// The difference reached last, and where the caret was then.
    at: Option<(usize, usize)>,
}
/// What the bar above both files says.
#[derive(Default, PartialEq)]
pub struct Caption {
    pub names: [(String, String); 2],
    pub count: String,
}
fn side_of(h: HWND) -> Option<(Link, usize)> {
    let link = LINK.get()?;
    let k = link.h.iter().position(|&v| v == h)?;
    Some((link, k))
}
pub fn spaces() -> bool {
    SPACES.get()
}
pub fn has(h: HWND) -> bool {
    side_of(h).is_some()
}
/// Line colours: changed, left, right, and empty rows.
fn tints(dark: bool) -> [u32; 4] {
    if dark {
        [0x2f2c47, 0x43262f, 0x1f3a31, 0x181a21]
    } else {
        [0xeeebff, 0xffe4e7, 0xdff5e6, 0xf1f2f6]
    }
}
fn marks(dark: bool) -> [u32; 3] {
    if dark {
        [0x8f80e8, 0xd8606f, 0x48b083]
    } else {
        [0x7a66e0, 0xe0525f, 0x35a56a]
    }
}
/// The settings an editor needs here. They come after its usual ones.
pub unsafe fn dress(d: &Doc) {
    let Some((link, _)) = side_of(d.h) else {
        return;
    };
    InvalidateRect(link.strip, null(), 0);
    let dark = UI.with(|u| u.borrow().dark);
    let tints = tints(dark);
    for (&i, tint) in MARKS.iter().zip(tints) {
        // A coloured line.
        d.s(2040, i, 22);
        d.s(2042, i, rgb(tint) as _);
    }
    d.s(2051, FILL, rgb(tints[3]) as _);
    d.s(2052, FILL, rgb(tints[3]) as _);
    d.s(2080, WORDS, 7);
    d.s(2082, WORDS, rgb(marks(dark)[0]) as _);
    d.s(2523, WORDS, if dark { 95 } else { 70 });
    d.s(2558, WORDS, 0);
    d.s(2510, WORDS, 1);
    for (m, a, b) in [
        // No wrapping or folding, or the rows wouldn't match.
        (2268, 0, 0),
        (2242, 2, 0),
        // A frame around the current line, because its colour means something here.
        (2705, px(1) as usize, 0),
        (2277, 0, 0),
        (2280, 0, 0),
        (2516, 0, 0),
        (2548, 1, 0),
    ] {
        d.s(m, a, b);
    }
}
unsafe fn clear(d: &Doc) {
    for i in MARKS {
        d.s(2045, i, 0);
    }
    d.s(2500, WORDS, 0);
    d.s(2505, 0, d.get(2006) as _);
    d.get(2547);
}
unsafe fn undress(d: &Doc) {
    clear(d);
    for (m, a, b) in [
        (2548, 0, 0),
        (2705, 0, 0),
        (2277, 1, 0),
        (2280, 1, 0),
        (2274, 1, 0),
        (2516, 1, 0),
        (
            2242,
            2,
            if d.lang.lexer.is_empty() {
                0
            } else {
                px(13) as _
            },
        ),
    ] {
        d.s(m, a, b);
    }
    d.setup();
}
/// Put both editors where they belong for the row at the top.
unsafe fn settle(link: &Link) {
    for k in 0..2 {
        let h = link.h[k];
        let (x, y, n, high) = link.place[k];
        let empty = (link.lead[k] - link.row).max(0) as i32 * send(h, 2279, 0, 0) as i32;
        let empty = empty.min(high);
        let mut r: RECT = zeroed();
        GetWindowRect(h, &mut r);
        MapWindowPoints(null_mut(), link.owner, (&raw mut r).cast(), 2);
        let want = RECT {
            left: x,
            top: y + empty,
            right: x + n,
            bottom: y + high,
        };
        if (r.left, r.top, r.right, r.bottom) != (want.left, want.top, want.right, want.bottom) {
            MoveWindow(h, x, want.top, n, high - empty, 1);
            let gap = RECT {
                bottom: want.top.max(r.top),
                top: y,
                ..want
            };
            InvalidateRect(link.owner, &gap, 0);
        }
        let top = (link.row - link.lead[k]).max(0);
        if send(h, 2152, 0, 0) != top {
            send(h, 2613, top as _, 0);
        }
    }
    InvalidateRect(link.strip, null(), 0);
}
unsafe fn visible(link: &Link) -> isize {
    let line = send(link.h[0], 2279, 0, 0).max(1);
    (link.place[0].3 as isize / line).max(1)
}
unsafe fn go(row: isize) {
    if let Some(mut link) = LINK.get() {
        link.row = row.clamp(0, (link.rows - 1).max(0));
        LINK.set(Some(link));
        settle(&link);
    }
}
/// Scroll with the wheel or the overview, which stop when the last row is in view.
unsafe fn roll(row: isize) {
    if let Some(link) = LINK.get() {
        go(row.min((link.rows - visible(&link)).max(0)))
    }
}
/// One of the editors scrolled by itself, so the other one follows.
pub unsafe fn scrolled(h: HWND, what: i32) {
    let Some((link, k)) = side_of(h).filter(|l| l.0.shown) else {
        return;
    };
    if what & 4 != 0 {
        let top = send(h, 2152, 0, 0);
        if top != (link.row - link.lead[k]).max(0) {
            // At the first line, also show what the other file has above it.
            let whole = top == 0 && link.lead[k] < visible(&link) / 2;
            go(if whole { 0 } else { top + link.lead[k] });
        }
    }
    if what & 8 != 0 {
        let (x, other) = (send(h, 2398, 0, 0), link.h[1 - k]);
        if send(other, 2398, 0, 0) != x {
            send(other, 2397, x as _, 0);
        }
    }
}
/// Keep both at the same size.
pub unsafe fn zoomed(h: HWND) {
    if let Some((link, k)) = side_of(h) {
        let (n, other) = (send(h, 2374, 0, 0), link.h[1 - k]);
        if send(other, 2374, 0, 0) != n {
            send(other, 2373, n as _, 0);
        }
        PostMessageW(link.owner, CMD, 101, 0);
    }
}
/// An editor is on screen again.
pub unsafe fn shown(h: HWND) {
    let mut stale = STALE.get();
    if let Some(v) = stale.iter_mut().find(|v| **v == h as usize && !h.is_null()) {
        *v = 0;
        STALE.set(stale);
        send(h, WM_SIZE, 0, 0);
    }
}
pub fn edited(h: HWND) {
    if let Some((_, k)) = side_of(h) {
        EDITS.set(EDITS.get() + 1);
        let mut touched = TOUCHED.get();
        touched[k] = true;
        TOUCHED.set(touched);
    }
}
/// The empty rows above the first line of either side, which the window draws.
pub unsafe fn gaps() -> [RECT; 2] {
    let mut out = [zeroed(); 2];
    if let Some(link) = LINK.get().filter(|l| l.shown) {
        for (k, r) in out.iter_mut().enumerate() {
            let (x, y, n, high) = link.place[k];
            let empty = (link.lead[k] - link.row).max(0) as i32;
            let empty = empty * send(link.h[k], 2279, 0, 0) as i32;
            *r = RECT {
                left: x,
                top: y,
                right: x + n,
                bottom: y + empty.min(high),
            };
        }
    }
    out
}
pub fn filler(dark: bool) -> u32 {
    tints(dark)[3]
}
/// Both editors scroll with the wheel, also above the first line of one of them.
unsafe extern "system" fn wheel(h: HWND, m: u32, a: usize, b: isize, _: usize, _: usize) -> isize {
    // Shift scrolls sideways and Ctrl zooms, as usual.
    if m == WM_MOUSEWHEEL && a & 12 == 0 {
        if let Some((link, _)) = side_of(h).filter(|l| l.0.shown) {
            let mut lines = 3u32;
            SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0);
            let lines = if lines > 100 {
                visible(&link) as i32
            } else {
                lines as i32
            };
            let turned = WHEEL.get() + (a >> 16) as i16 as i32 * lines;
            WHEEL.set(turned % 120);
            roll(link.row - (turned / 120) as isize);
            return 0;
        }
    }
    hook::next(h, m, a, b)
}
unsafe fn paint_strip(h: HWND, dc: HDC, link: &Link) {
    let (n, high) = size(h);
    let dark = UI.with(|u| u.borrow().dark);
    let c = chrome::colors(dark);
    rect(dc, 0, 0, n, high, c.pane);
    let rows = link.rows.max(visible(link)).max(1) as i64;
    let y = |row: isize| (row as i64 * high as i64 / rows) as i32;
    let (top, end) = (y(link.row), y(link.row + visible(link)).max(px(12)));
    rect(dc, 0, top, n, end, c.hover);
    let marks = marks(dark);
    SPOTS.with(|v| {
        for &(row, count, kind) in v.borrow().iter() {
            let from = y(row as _);
            let to = y((row + count) as _).max(from + px(2));
            rect(dc, px(4), from, n - px(3), to, marks[kind]);
        }
    });
    rect(dc, 0, 0, 1, high, c.line);
}
unsafe extern "system" fn strip(h: HWND, m: u32, a: usize, b: isize, _: usize, _: usize) -> isize {
    let Some(link) = LINK.get() else {
        return hook::next(h, m, a, b);
    };
    match m {
        WM_NCHITTEST => return 1,
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = zeroed();
            let target = BeginPaint(h, &mut ps);
            let (n, high) = size(h);
            let dc = CreateCompatibleDC(target);
            let bmp = CreateCompatibleBitmap(target, n.max(1), high.max(1));
            let old = SelectObject(dc, bmp);
            paint_strip(h, dc, &link);
            BitBlt(target, 0, 0, n, high, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            EndPaint(h, &ps);
            return 0;
        }
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => {
            if m == WM_LBUTTONDOWN {
                SetCapture(h);
            }
            if m == WM_LBUTTONUP {
                ReleaseCapture();
            } else if a & 1 != 0 {
                let y = (b >> 16) as i16 as i64;
                let rows = link.rows.max(visible(&link)) as i64;
                let at = y * rows / size(h).1.max(1) as i64;
                roll(at as isize - visible(&link) / 2);
            }
            return 0;
        }
        WM_MOUSEWHEEL => return send(link.h[0], m, a, b),
        _ => {}
    }
    hook::next(h, m, a, b)
}
/// The text of an editor, without a copy. It's only good until the next change.
unsafe fn borrow<'a>(d: &Doc) -> &'a [u8] {
    let n = d.get(2006);
    let p = d.s(2643, 0, n as _) as *const u8;
    if n == 0 || p.is_null() {
        &[]
    } else {
        std::slice::from_raw_parts(p, n)
    }
}
unsafe fn mark(d: &Doc, side: &diff::Side, k: usize) {
    clear(d);
    d.s(2548, 0, 0);
    for &line in &side.changed {
        d.s(2043, line, MARKS[0] as _);
    }
    for &line in &side.only {
        d.s(2043, line, MARKS[1 + k] as _);
    }
    d.s(2502, 1, 0);
    for &(at, n) in &side.words {
        d.s(2504, at, n as _);
    }
    for &(line, rows) in &side.gaps {
        let mut text = vec![b'\n'; rows + 1];
        text[0] = b' ';
        text[rows] = 0;
        d.s(2540, line, text.as_ptr() as _);
        d.s(2542, line, FILL as _);
    }
    d.s(2548, 1, 0);
}
/// The last two folders of a path. Two versions of a file mostly differ there.
fn end_of(path: &Path) -> String {
    let short: PathBuf = path
        .iter()
        .skip(path.iter().count().saturating_sub(2))
        .collect();
    if path.iter().count() > 3 {
        format!("…\\{}", short.display())
    } else {
        path.display().to_string()
    }
}
impl App {
    fn doc(&self, h: HWND) -> Option<&Doc> {
        self.docs.iter().find(|d| d.h == h)
    }
    /// Whether two files are being compared and are on screen.
    pub fn comparing(&self) -> bool {
        self.compare
            .as_ref()
            .is_some_and(|c| self.panes == Some((c.h[0], c.h[1])))
    }
    pub fn compares(&self, h: HWND) -> Option<(HWND, HWND)> {
        let c = self.compare.as_ref()?;
        c.h.contains(&h).then_some((c.h[0], c.h[1]))
    }
    /// The file that a temporary tab is compared with.
    pub fn partner(&self, h: HWND) -> Option<HWND> {
        let c = self.compare.as_ref().filter(|c| c.spare == Some(h))?;
        Some(if c.h[0] == h { c.h[1] } else { c.h[0] })
    }
    /// Place both editors and the overview, or hide the overview.
    pub unsafe fn place_pair(&self, places: Option<[Place; 2]>, strip: Place) {
        let Some(mut link) = LINK.get() else { return };
        link.shown = places.is_some();
        link.place = places.unwrap_or(link.place);
        LINK.set(Some(link));
        let (x, y, n, high) = strip;
        if link.shown {
            MoveWindow(link.strip, x, y, n, high, 1);
            settle(&link);
        }
        ShowWindow(link.strip, if link.shown { SW_SHOWNA } else { SW_HIDE });
    }
    unsafe fn begin(&mut self, h: [HWND; 2], spare: Option<HWND>) {
        self.end_compare(None);
        for d in h.iter().filter_map(|&h| self.doc(h)) {
            if d.page.is_some() || d.get(2006) > MOST {
                note("Files over 64 MiB can't be compared");
                return;
            }
        }
        let strip = *self.strip.get_or_init(|| {
            let h = child(self.h, "STATIC", "", 0, 97);
            hook::add(h, strip, 1, 0);
            h
        });
        self.compare = Some(Pair {
            h,
            spare,
            diff: Diff::default(),
            wide: 0,
            ends: false,
            seen: EDITS.get(),
            still: 0,
            pause: 5,
            at: None,
        });
        LINK.set(Some(Link {
            h,
            lead: [0; 2],
            row: 0,
            rows: 0,
            place: [(0, 0, 0, 0); 2],
            shown: false,
            strip,
            owner: self.h,
        }));
        STALE.set(h.map(|h| h as usize));
        let zoom = self.d().get(2374);
        for d in h.iter().filter_map(|&h| self.doc(h)) {
            hook::add(d.h, wheel, 2, 0);
            // Open everything that is folded.
            d.s(2662, 1, 0);
            d.s(2373, zoom, 0);
            d.excuse();
            d.setup();
        }
        self.panes = Some((h[0], h[1]));
        self.measure(true);
        self.layout();
        if let Some(s) = self.compare.as_ref().and_then(|c| c.diff.spots.first()) {
            let row = s.row as isize;
            if let Some(link) = LINK.get().filter(|l| row > visible(l) / 2) {
                roll(row - visible(&link) / 3)
            }
        }
        self.refresh();
    }
    /// Stop comparing. `closing` is a tab that is about to go anyway.
    pub unsafe fn end_compare(&mut self, closing: Option<HWND>) {
        let Some(c) = self.compare.take() else { return };
        if let Some(link) = LINK.take() {
            ShowWindow(link.strip, SW_HIDE);
        }
        UI.with(|u| u.borrow_mut().skin.compare = None);
        for d in c.h.iter().filter_map(|&h| self.doc(h)) {
            undress(d)
        }
        STALE.set(c.h.map(|h| h as usize));
        self.panes = None;
        let mut stay = self.d().h;
        if let Some(spare) = c.spare.filter(|&h| closing != Some(h)) {
            if stay == spare {
                stay = c.h[1]
            }
            if let Some(i) = self.docs.iter().position(|d| d.h == spare) {
                self.close(i);
            }
        }
        if closing.is_none() {
            let i = self.docs.iter().position(|d| d.h == stay);
            self.select(i.unwrap_or(self.i));
        }
    }
    /// Find the differences and show them. Without `first`, only if they changed.
    unsafe fn measure(&mut self, first: bool) {
        let Some(h) = self.compare.as_ref().map(|c| c.h) else {
            return;
        };
        let (Some(a), Some(b)) = (self.doc(h[0]), self.doc(h[1])) else {
            return;
        };
        let start = std::time::Instant::now();
        let (x, y) = (borrow(a), borrow(b));
        let new = diff::diff(x, y, SPACES.get());
        let ends = new.spots.is_empty() && x != y && !SPACES.get();
        let long = |d: &Doc, t: &[u8]| {
            let tab = d.get(2121).max(1);
            let lines = diff::lines(t).into_iter();
            let n = lines
                .map(|r| r.len() + t[r].iter().take(500).filter(|b| **b == b'\t').count() * tab);
            n.max().unwrap_or(0)
        };
        let wide = long(a, x).max(long(b, y));
        // Lines take their marks along when they move or go, so a side needs new ones
        // after any edit, even if it ends up with the same differences.
        let mut fresh = TOUCHED.take();
        for (k, fresh) in fresh.iter_mut().enumerate() {
            let old = self.compare.as_ref().map(|c| &c.diff.sides[k]);
            *fresh |= first || old != Some(&new.sides[k]);
        }
        if fresh != [false; 2] {
            // Keep the text at the top where it is, whatever changes above it.
            let k = (self.d().h == h[1]) as usize;
            let top = send(h[k], 2152, 0, 0);
            let line = send(h[k], 2221, top as _, 0);
            let within = top - send(h[k], 2220, line as _, 0);
            for (k, d) in [a, b].into_iter().enumerate().filter(|v| fresh[v.0]) {
                mark(d, &new.sides[k], k)
            }
            SPOTS.with(|v| {
                *v.borrow_mut() = new
                    .spots
                    .iter()
                    .map(|s| {
                        let kind = match s.lines.each_ref().map(|l| l.is_empty()) {
                            [_, true] => 1,
                            [true, _] => 2,
                            _ => 0,
                        };
                        (s.row, s.rows, kind)
                    })
                    .collect()
            });
            if let Some(mut link) = LINK.get() {
                link.rows = new.rows as _;
                link.lead = [0, 1].map(|k| new.sides[k].lead as isize);
                let above = top == 0 && link.row < link.lead[k];
                if !above {
                    let line = send(h[k], 2220, line as _, 0) + within;
                    link.row = (line + link.lead[k]).max(0);
                }
                LINK.set(Some(link));
                if link.shown {
                    settle(&link)
                }
            }
        }
        if let Some(c) = &mut self.compare {
            (c.diff, c.wide, c.ends) = (new, wide, ends);
            c.seen = EDITS.get();
            c.at = None;
        }
        self.widen();
        let pause = 5 + start.elapsed().as_millis() as u32 / 15;
        if let Some(c) = &mut self.compare {
            c.pause = pause.min(60)
        }
    }
    /// Both sides scroll sideways as far as the longest line of the two.
    unsafe fn widen(&self) {
        let Some(c) = &self.compare else { return };
        for d in c.h.iter().filter_map(|&h| self.doc(h)) {
            let ten = d.s(2276, 32, c"0000000000".as_ptr() as _) as usize;
            let n = (c.wide * ten / 10 + px(30) as usize).min(4_000_000);
            if d.get(2275) != n {
                d.s(2274, n, 0);
            }
        }
    }
    /// The difference that the caret is in or that was reached last.
    unsafe fn current(&self) -> Option<usize> {
        let c = self.compare.as_ref()?;
        let d = self.d();
        let k = c.h.iter().position(|&h| h == d.h)?;
        let caret = d.get(2008);
        if let Some((i, _)) = c.at.filter(|a| a.1 == caret) {
            return Some(i);
        }
        let line = d.s(2166, caret, 0) as usize;
        let i = c.diff.spots.partition_point(|s| s.lines[k].end <= line);
        c.diff.spots.get(i).filter(|s| s.lines[k].contains(&line))?;
        Some(i)
    }
    unsafe fn step(&mut self, on: bool) {
        if !self.comparing() {
            return;
        }
        let here = self.current();
        let Some(c) = &self.compare else { return };
        let n = c.diff.spots.len();
        if n == 0 {
            note(if c.ends {
                "Only the line endings differ"
            } else {
                "There are no differences"
            });
            return;
        }
        let d = self.d();
        let k = (d.h == c.h[1]) as usize;
        let line = d.s(2166, d.get(2008), 0) as usize;
        let next = c.diff.spots.partition_point(|s| s.lines[k].start <= line);
        let to = match (here, on) {
            (Some(i), true) => i + 1,
            (Some(i), false) => i + n - 1,
            (None, true) => next,
            (None, false) => next + n - 1,
        };
        if on && to >= n || !on && to < n {
            note(if on {
                "Back at the first difference"
            } else {
                "On to the last difference"
            });
        }
        let i = to % n;
        let s = &c.diff.spots[i];
        let line = s.lines[k].start.min(d.get(2154) - 1);
        let pos = d.s(2167, line, 0) as usize;
        d.s(2556, pos, 0);
        d.s(2399, 0, 0);
        let (row, rows) = (s.row as isize, s.rows as isize);
        if let Some(link) = LINK.get() {
            let high = visible(&link);
            if row < link.row || row + rows.min(high) > link.row + high {
                roll(row - high / 3)
            }
        }
        if let Some(c) = &mut self.compare {
            c.at = Some((i, pos))
        }
        self.refresh();
    }
    /// Compare again after a change, and keep the bar up to date.
    pub unsafe fn sync_compare(&mut self) {
        let Some(c) = &mut self.compare else { return };
        if c.seen != EDITS.get() {
            c.seen = EDITS.get();
            c.still = 1;
        } else if c.still > 0 {
            c.still += 1;
            if c.still > c.pause {
                c.still = 0;
                self.measure(false);
            }
        }
        if !self.comparing() {
            return;
        }
        let here = self.current();
        let Some(c) = &self.compare else { return };
        let n = c.diff.spots.len();
        let count = match here {
            _ if c.ends => "Only line endings differ".into(),
            _ if n == 0 => "No differences".into(),
            Some(i) => format!("{} of {}", group(i + 1), group(n)),
            None => format!("{} difference{}", group(n), if n == 1 { "" } else { "s" }),
        };
        let names = c.h.map(|h| {
            self.doc(h).map_or_else(Default::default, |d| {
                let folder = d.path.as_ref().and_then(|p| p.parent());
                (d.name(), folder.map_or(String::new(), end_of))
            })
        });
        let new = Caption { names, count };
        let changed = UI.with(|u| {
            let old = &mut u.borrow_mut().skin.compare;
            let changed = old.as_ref() != Some(&new);
            *old = Some(new);
            changed
        });
        if changed {
            let top = px(chrome::TOP + chrome::bar_height(self.mode));
            let r = RECT {
                left: 0,
                top,
                right: size(self.h).0,
                bottom: top + px(HEAD),
            };
            InvalidateRect(self.h, &r, 0);
        }
    }
    pub unsafe fn compare_command(&mut self, id: usize) {
        match id {
            514 if self.comparing() => self.end_compare(None),
            514 => {
                self.end_compare(None);
                self.choose_other()
            }
            515 => self.compare_saved(),
            516 | 517 => self.step(id == 516),
            518 => {
                SPACES.set(!SPACES.get());
                self.measure(false);
                self.refresh();
            }
            519 => {
                let here = self.d().h;
                let Some(p) = dialog(self.h, false, "").into_iter().next() else {
                    return;
                };
                if self.d().path.as_ref() == Some(&p) {
                    note("That's the same file");
                    return;
                }
                self.open(Some(p), false);
                let other = self.d().h;
                if other != here {
                    self.begin([here, other], None);
                }
            }
            _ => {
                if let Some(d) = self.docs.get(id - 520) {
                    self.begin_with(d.h)
                }
            }
        }
    }
    /// Compare the current tab with another one, in the order of the tabs.
    unsafe fn begin_with(&mut self, other: HWND) {
        let here = self.d().h;
        let place = |h| self.docs.iter().position(|d| d.h == h);
        if other == here {
            return;
        }
        let pair = if place(here) < place(other) {
            [here, other]
        } else {
            [other, here]
        };
        self.begin(pair, None);
    }
    unsafe fn choose_other(&mut self) {
        let blank = |d: &Doc| d.path.is_none() && d.get(2006) == 0;
        if blank(self.d()) {
            note("Open a file first, then compare it with another one");
            return;
        }
        let here = self.d().h;
        let others: Vec<_> = (0..self.docs.len().min(20))
            .filter(|&i| self.docs[i].h != here && !blank(&self.docs[i]))
            .collect();
        match others[..] {
            [] => self.compare_command(519),
            [i] => self.begin_with(self.docs[i].h),
            _ => {
                let names: Vec<_> = others
                    .iter()
                    .map(|&i| (520 + i, self.docs[i].name()))
                    .collect();
                let mut items: Vec<_> = names.iter().map(|(id, n)| (*id, n.as_str())).collect();
                items.extend([(0, ""), (519, "Choose a file…")]);
                let mut at = POINT {
                    x: px(24),
                    y: px(8),
                };
                ClientToScreen(here, &mut at);
                chrome::context(self.h, &items, Some(at));
            }
        }
    }
    /// See what changed since the file was saved.
    unsafe fn compare_saved(&mut self) {
        self.end_compare(None);
        let d = self.d();
        let (here, lang) = (d.h, d.lang);
        let Some(path) = d.path.clone().filter(|_| d.page.is_none()) else {
            return;
        };
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let data = match load(&path, 0, true) {
            Ok(v) => v,
            Err(e) => {
                note(e.to_string());
                return;
            }
        };
        self.open(None, false);
        let i = self.i;
        let saved = &mut self.docs[i];
        if saved.h == here {
            return;
        }
        let h = saved.h;
        saved.title = Some(format!("{name} (saved)"));
        saved.picked = true;
        saved.set_lang(lang);
        saved.set_data(data);
        saved.s(2171, 1, 0);
        if let Some(i) = self.docs.iter().position(|d| d.h == here) {
            self.select(i)
        }
        self.begin([h, here], Some(h));
    }
}
