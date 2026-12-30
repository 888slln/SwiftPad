//! Gives the windows of plugins the dark theme. In the light theme they look the way
//! Windows draws them.
use super::*;
use windows_sys::Win32::UI::Controls::*;

const DIALOG: usize = 1;
const TREE: u32 = 0x1100;
const LIST: u32 = 0x1000;
const BARS: u32 = WM_USER;

unsafe fn class(h: HWND) -> String {
    let mut b = [0; 64];
    let n = GetClassNameW(h, b.as_mut_ptr(), 64);
    String::from_utf16_lossy(&b[..n.max(0) as usize]).to_lowercase()
}
/// Match this window and everything in it to the theme. Call it again after a change.
pub unsafe fn dress(h: HWND) {
    let dark = UI.with(|u| u.borrow().dark);
    // Another thread takes care of its own windows.
    if GetWindowThreadProcessId(h, null_mut()) != GetCurrentThreadId() {
        return;
    }
    // Nothing to do or to undo.
    let used = !GetPropW(h, mark().as_ptr()).is_null();
    if !dark && !used {
        return;
    }
    SetPropW(h, mark().as_ptr(), 1 as _);
    if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CHILD == 0 {
        let on = dark as i32;
        late::DwmSetWindowAttribute(h, 20, (&raw const on).cast(), 4);
    }
    part(h, dark as isize);
    EnumChildWindows(h, Some(part), dark as isize);
    RedrawWindow(
        h,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
    );
}
fn mark() -> Vec<u16> {
    w("SwiftPadTheme")
}
unsafe extern "system" fn part(h: HWND, dark: isize) -> i32 {
    if GetWindowThreadProcessId(h, null_mut()) != GetCurrentThreadId() {
        return 1;
    }
    let dark = dark != 0;
    let c = chrome::colors(true);
    let pick = |v: u32, plain: isize| if dark { rgb(v) as isize } else { plain };
    match class(h).as_str() {
        // An editor has its own colours. Windows made with .NET draw themselves, and
        // would only change in places.
        s if s == "scintilla" || s.starts_with("windowsforms") => return 1,
        "button" => {
            // Check boxes and group boxes would keep black text with a theme.
            let kind = GetWindowLongPtrW(h, GWL_STYLE) as u32 & 15;
            if dark && matches!(kind, 2..=7 | 9) {
                plain(h)
            } else {
                chrome::theme(h, dark)
            }
        }
        "combobox" | "edit" => {
            let name = w(if dark { "DarkMode_CFD" } else { "CFD" });
            SetWindowTheme(h, name.as_ptr(), null());
        }
        "systreeview32" => {
            chrome::theme(h, dark);
            // Background and text. -1 stands for the usual ones.
            send(h, TREE + 29, 0, pick(c.pane, -1));
            send(h, TREE + 30, 0, pick(c.ink, -1));
        }
        "syslistview32" => {
            chrome::theme(h, dark);
            let (back, ink) = (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT));
            send(h, LIST + 1, 0, pick(c.pane, back as isize));
            send(h, LIST + 38, 0, pick(c.pane, back as isize));
            send(h, LIST + 36, 0, pick(c.ink, ink as isize));
        }
        "sysheader32" => {
            let name = w(if dark {
                "DarkMode_ItemsView"
            } else {
                "ItemsView"
            });
            SetWindowTheme(h, name.as_ptr(), null());
        }
        "rebarwindow32" => {
            if dark {
                plain(h)
            } else {
                chrome::theme(h, dark)
            }
            let (back, ink) = (GetSysColor(COLOR_BTNFACE), GetSysColor(COLOR_BTNTEXT));
            send(h, BARS + 19, 0, pick(c.pane, back as isize));
            send(h, BARS + 21, 0, pick(c.ink, ink as isize));
        }
        s if s.starts_with("richedit") => {
            chrome::theme(h, dark);
            // EM_SETBKGNDCOLOR: 1 for the usual one.
            send(h, 1024 + 67, (!dark) as usize, pick(c.pane, 0));
        }
        _ => chrome::theme(h, dark),
    }
    hook::add(h, colors, DIALOG, 0);
    1
}
/// Draw a control without a theme.
unsafe fn plain(h: HWND) {
    SetWindowTheme(h, w("").as_ptr(), w("").as_ptr());
}
/// Answers the questions about colours that controls ask the window around them.
unsafe extern "system" fn colors(h: HWND, m: u32, a: usize, b: isize, _: usize, _: usize) -> isize {
    let dark = || UI.with(|u| u.try_borrow().is_ok_and(|u| u.dark));
    match m {
        WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX
        | WM_CTLCOLORBTN
            if dark() =>
        {
            let c = chrome::colors(true);
            let field = matches!(m, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX);
            let back = rgb(if field { c.rail } else { c.pane });
            SetTextColor(a as _, rgb(c.ink));
            SetBkColor(a as _, back);
            SetDCBrushColor(a as _, back);
            return GetStockObject(DC_BRUSH) as _;
        }
        WM_ERASEBKGND if dark() && matches!(class(h).as_str(), "#32770" | "rebarwindow32") => {
            let (width, height) = size(h);
            rect(a as _, 0, 0, width, height, chrome::colors(true).pane);
            return 1;
        }
        // The titles above a list ask the list for their text colour.
        WM_NOTIFY if b != 0 && dark() => {
            const DRAWS: u32 = -12i32 as u32;
            let d = &*(b as *const NMCUSTOMDRAW);
            let from = if d.hdr.code == DRAWS {
                class(d.hdr.hwndFrom)
            } else {
                String::new()
            };
            if from == "toolbarwindow32" && d.dwDrawStage == CDDS_PREPAINT {
                let (width, height) = size(d.hdr.hwndFrom);
                rect(d.hdc, 0, 0, width, height, chrome::colors(true).pane);
            }
            if from == "sysheader32" {
                return match d.dwDrawStage {
                    CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as _,
                    CDDS_ITEMPREPAINT => {
                        SetTextColor(d.hdc, rgb(chrome::colors(true).ink));
                        CDRF_DODEFAULT as _
                    }
                    _ => CDRF_DODEFAULT as _,
                };
            }
        }
        WM_NCDESTROY => {
            RemovePropW(h, mark().as_ptr());
        }
        _ => {}
    }
    hook::next(h, m, a, b)
}
