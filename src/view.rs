//! Document map, printing, full screen and other window-level features.
use super::*;
use prefs::note;
use std::{cell::Cell, os::windows::process::CommandExt, process::Command};
use windows_sys::Win32::Storage::Xps::*;

thread_local! {static EDITOR:Cell<HWND>=const{Cell::new(null_mut())};}
#[repr(C)]
struct Range {
    dc: HDC,
    target: HDC,
    area: RECT,
    page: RECT,
    start: isize,
    end: isize,
}
unsafe extern "system" fn map_proc(
    h: HWND,
    m: u32,
    a: usize,
    l: isize,
    parent: usize,
    _: usize,
) -> isize {
    match m {
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
            if m == WM_LBUTTONDOWN {
                SetCapture(h);
            }
            if m == WM_LBUTTONUP {
                ReleaseCapture();
            } else if a & 1 != 0 {
                let y = (l >> 16) as i16 as isize;
                let pos = send(h, 2022, 4, y);
                PostMessageW(parent as HWND, CMD, 109, send(h, 2166, pos as _, 0));
            }
            return 0;
        }
        WM_MOUSEWHEEL => return send(EDITOR.get(), m, a, l),
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            return 1;
        }
        WM_RBUTTONDOWN | WM_SETFOCUS | WM_CONTEXTMENU => return 0,
        _ => {}
    }
    DefSubclassProc(h, m, a, l)
}
impl App {
    pub fn map_shown(&self) -> bool {
        prefs::get().map && self.panes.is_none()
    }
    unsafe fn map_style(&self) {
        let d = Doc::view(self.map, self.d().lang);
        d.theme();
        for (m, a, b) in [
            (2188, 0, 0),
            (
                2098,
                UI.with(|u| rgb(chrome::colors(u.borrow().dark).sheet)) as usize,
                0,
            ),
            (2280, 0, 0),
            (2130, 0, 0),
            (2268, 0, 0),
            (2132, 0, 0),
            (2021, 0, 0),
            (2480, 1, 0),
            // Tint below the text so the text stays visible.
            (2763, 1, 0),
            (2525, 0, 0),
            (2527, 0, 0),
        ] {
            d.s(m, a, b);
        }
        for i in 0..5 {
            d.s(2242, i, 0);
        }
        d.s(2373, (3 - prefs::get().size) as usize, 0);
        let tint = UI.with(|u| chrome::colors(u.borrow().dark).accent);
        // Selection back when active, and when the view has no focus.
        for part in [11, 17] {
            d.s(2753, part, (rgb(tint) | 0x38000000) as _);
        }
    }
    /// Keep the map on the current document with the visible lines tinted.
    pub unsafe fn sync_map(&mut self) {
        if !self.map_shown() {
            return;
        }
        if self.map.is_null() {
            self.map = child(self.h, "Scintilla", "", WS_CLIPSIBLINGS, 98);
            SetWindowSubclass(self.map, Some(map_proc), self.h as usize, 1);
            chrome::see_through(self.map, self.h);
        }
        let d = self.d();
        EDITOR.set(d.h);
        let big = d.get(2006) > 8 * 1024 * 1024;
        let doc = if big { 0 } else { d.s(2357, 0, 0) };
        let dark = UI.with(|u| u.borrow().dark);
        let look = (doc, d.lang.name, dark, prefs::get().size);
        if self.map_look != look {
            send(self.map, 2358, 0, doc);
            self.map_look = look;
            self.map_style();
        }
        let d = self.d();
        if big {
            return;
        }
        let first = d.s(2221, d.get(2152), 0);
        let last = d
            .s(2221, d.get(2152) + d.get(2370), 0)
            .min(d.get(2154) as isize);
        let total = send(self.map, 2154, 0, 0);
        let rows = send(self.map, 2370, 0, 0);
        let shown = last - first;
        if shown < total {
            let from = send(self.map, 2167, first as _, 0);
            let to = send(self.map, 2167, last as _, 0);
            let to = if to < 0 { d.get(2006) as isize } else { to };
            if send(self.map, 2143, 0, 0) != from || send(self.map, 2145, 0, 0) != to {
                send(self.map, 2572, to as _, from);
            }
            let top = if total > rows {
                first * (total - rows) / (total - shown).max(1)
            } else {
                0
            };
            if send(self.map, 2152, 0, 0) != top {
                send(self.map, 2613, top as _, 0);
            }
        } else {
            send(self.map, 2572, 0, 0);
        }
    }
    pub unsafe fn full_screen(&mut self) {
        let show = SWP_FRAMECHANGED | SWP_NOZORDER | SWP_SHOWWINDOW;
        if let Some((style, r, zoomed)) = self.full.take() {
            SetWindowLongPtrW(self.h, GWL_STYLE, style);
            SetWindowPos(
                self.h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                show,
            );
            if zoomed {
                ShowWindow(self.h, SW_MAXIMIZE);
            }
            return;
        }
        let zoomed = IsZoomed(self.h) != 0;
        if zoomed {
            ShowWindow(self.h, SW_RESTORE);
        }
        let mut r: RECT = zeroed();
        GetWindowRect(self.h, &mut r);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as _;
        GetMonitorInfoW(
            MonitorFromWindow(self.h, MONITOR_DEFAULTTONEAREST),
            &mut info,
        );
        let style = GetWindowLongPtrW(self.h, GWL_STYLE);
        self.full = Some((style, r, zoomed));
        let plain = style as u32 & !(WS_CAPTION | WS_THICKFRAME) | WS_POPUP;
        SetWindowLongPtrW(self.h, GWL_STYLE, plain as _);
        let m = info.rcMonitor;
        SetWindowPos(
            self.h,
            null_mut(),
            m.left,
            m.top,
            m.right - m.left,
            m.bottom - m.top,
            show,
        );
        note("Press F11 to leave full screen");
    }
    pub unsafe fn on_top(&mut self) {
        self.top = !self.top;
        SetWindowPos(
            self.h,
            if self.top {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    pub unsafe fn choose_font(&self) {
        let p = prefs::get();
        let mut f: LOGFONTW = zeroed();
        f.lfHeight = -(p.size * chrome::DPI.get() / 72);
        f.lfWeight = 400;
        for (i, c) in p.font.encode_utf16().take(31).enumerate() {
            f.lfFaceName[i] = c;
        }
        let mut c: CHOOSEFONTW = zeroed();
        c.lStructSize = size_of::<CHOOSEFONTW>() as _;
        c.hwndOwner = self.h;
        c.lpLogFont = &mut f;
        c.Flags = CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_FORCEFONTEXIST | CF_NOVERTFONTS;
        if ChooseFontW(&mut c) != 0 {
            let name = frombuf(&f.lfFaceName).to_string_lossy().into_owned();
            prefs::change(|p| {
                p.font = name;
                p.size = (c.iPointSize / 10).clamp(6, 40);
            });
            self.apply();
        }
    }
    /// Push preferences to every open editor.
    pub unsafe fn apply(&self) {
        for d in &self.docs {
            d.setup();
            d.theme();
        }
        self.layout();
    }
    pub unsafe fn print(&self) {
        let d = self.d();
        let mut p: PRINTDLGW = zeroed();
        p.lStructSize = size_of::<PRINTDLGW>() as _;
        p.hwndOwner = self.h;
        p.Flags = PD_RETURNDC | PD_NOPAGENUMS | PD_USEDEVMODECOPIESANDCOLLATE;
        let (a, b) = (d.get(2143), d.get(2145));
        if a == b {
            p.Flags |= PD_NOSELECTION
        }
        if PrintDlgW(&mut p) == 0 || p.hDC.is_null() {
            return;
        }
        let range = if p.Flags & PD_SELECTION != 0 {
            (a, b)
        } else {
            (0, d.get(2006))
        };
        let pages = print_to(d, p.hDC, range, None);
        DeleteDC(p.hDC);
        note(match pages {
            Some(n) => format!(
                "Sent {n} page{} to the printer",
                if n == 1 { "" } else { "s" }
            ),
            None => "Printing failed".into(),
        });
    }
    pub unsafe fn shell(&self, id: usize) {
        let Some(p) = self.d().path.clone() else {
            if let (348, Some(root)) = (id, &self.root) {
                let _ = Command::new("powershell.exe").current_dir(root).spawn();
            }
            return;
        };
        let result = match id {
            308 => Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{}\"", p.display()))
                .spawn(),
            348 => Command::new("powershell.exe")
                .current_dir(p.parent().unwrap_or(&p))
                .spawn(),
            _ => {
                let code = ShellExecuteW(
                    self.h,
                    w("open").as_ptr(),
                    wide(&p).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
                if code as usize <= 32 {
                    note("Windows has no app for this file type");
                }
                return;
            }
        };
        if let Err(e) = result {
            note(e.to_string())
        }
    }
}
/// Print a text range. Returns the page count, or None if the job failed.
pub unsafe fn print_to(
    d: &Doc,
    dc: HDC,
    range: (usize, usize),
    output: Option<&Path>,
) -> Option<usize> {
    let name = w(&d.name());
    let file = output.map(wide);
    let mut info: DOCINFOW = zeroed();
    info.cbSize = size_of::<DOCINFOW>() as _;
    info.lpszDocName = name.as_ptr();
    if let Some(f) = &file {
        info.lpszOutput = f.as_ptr();
    }
    if StartDocW(dc, &info) <= 0 {
        return None;
    }
    let get = |i: GET_DEVICE_CAPS_INDEX| GetDeviceCaps(dc, i as _);
    let (dx, dy) = (get(LOGPIXELSX as _), get(LOGPIXELSY as _));
    let page = RECT {
        left: 0,
        top: 0,
        right: get(HORZRES as _),
        bottom: get(VERTRES as _),
    };
    // Dark-theme colours are inverted so that ink stays readable on paper.
    let dark = UI.with(|u| u.borrow().dark);
    d.s(2148, if dark { 1 } else { 3 }, 0);
    d.s(2406, 1, 0);
    let mut r = Range {
        dc,
        target: dc,
        area: RECT {
            left: dx / 2,
            top: dy / 2,
            right: page.right - dx / 2,
            bottom: page.bottom - dy / 2,
        },
        page,
        start: range.0 as _,
        end: range.1 as _,
    };
    let mut pages = 0;
    loop {
        if StartPage(dc) <= 0 {
            return None;
        }
        let next = d.s(2777, 1, &raw mut r as isize);
        if EndPage(dc) <= 0 {
            return None;
        }
        pages += 1;
        if next <= r.start || next >= r.end {
            break;
        }
        r.start = next;
    }
    d.s(2777, 0, 0);
    (EndDoc(dc) > 0).then_some(pages)
}
#[cfg(test)]
#[test]
#[ignore = "Requires the Microsoft Print to PDF printer"]
fn prints_to_pdf() {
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
            600,
            400,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!h.is_null());
        let d = Doc::view(h, lang::plain());
        d.theme();
        let text = "A printed line\r\n".repeat(200);
        d.s(2001, text.len(), text.as_ptr() as _);
        let dc = CreateDCW(
            w("WINSPOOL").as_ptr(),
            w("Microsoft Print to PDF").as_ptr(),
            null(),
            null(),
        );
        assert!(!dc.is_null());
        let out = std::env::temp_dir().join(format!("swiftpad-{}.pdf", std::process::id()));
        let pages = print_to(&d, dc, (0, text.len()), Some(&out)).unwrap();
        DeleteDC(dc);
        assert!((2..=6).contains(&pages), "{pages} pages");
        for _ in 0..50 {
            if std::fs::read(&out).is_ok_and(|v| v.starts_with(b"%PDF")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(std::fs::read(&out).unwrap().starts_with(b"%PDF"));
        std::fs::remove_file(out).unwrap();
        DestroyWindow(h);
    }
}
