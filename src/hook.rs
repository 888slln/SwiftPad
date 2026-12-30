//! Changes how a control behaves, like SetWindowSubclass in comctl32.dll. That
//! library would otherwise be loaded only for this.
use super::*;

pub type Hook = unsafe extern "system" fn(HWND, u32, usize, isize, usize, usize) -> isize;

struct Control {
    h: HWND,
    /// The procedure that the control started with.
    base: isize,
    /// Newest last: procedure, id and data.
    hooks: Vec<(Hook, usize, usize)>,
}
thread_local! {
    static CONTROLS: RefCell<Vec<Control>> = const { RefCell::new(vec![]) };
    /// The messages being handled, with the number of hooks left for each.
    static ACTIVE: RefCell<Vec<(HWND, usize)>> = const { RefCell::new(vec![]) };
}
/// Run `hook` before the control's own procedure. The same hook with the same id
/// only gets new data.
pub unsafe fn add(h: HWND, hook: Hook, id: usize, data: usize) {
    let new = CONTROLS.with(|c| {
        let mut c = c.borrow_mut();
        let Some(c) = c.iter_mut().find(|c| c.h == h) else {
            c.push(Control {
                h,
                base: GetWindowLongPtrW(h, GWLP_WNDPROC),
                hooks: vec![(hook, id, data)],
            });
            return true;
        };
        let same = |k: &&mut (Hook, usize, usize)| k.0 as usize == hook as usize && k.1 == id;
        match c.hooks.iter_mut().find(same) {
            Some(k) => k.2 = data,
            None => c.hooks.push((hook, id, data)),
        }
        false
    });
    if new {
        SetWindowLongPtrW(h, GWLP_WNDPROC, entry as *const () as isize);
    }
}
/// How many messages are being handled, to go back to with `unwind` after a crash.
pub fn depth() -> usize {
    ACTIVE.with(|v| v.borrow().len())
}
pub fn unwind(depth: usize) {
    ACTIVE.with(|v| v.borrow_mut().truncate(depth))
}
/// Pass a message on to the next hook, or to the control itself.
pub unsafe fn next(h: HWND, m: u32, a: usize, b: isize) -> isize {
    let left = ACTIVE.with(|v| {
        let v = v.borrow();
        v.iter().rev().find(|e| e.0 == h).map_or(0, |e| e.1)
    });
    call(h, m, a, b, left)
}
unsafe fn call(h: HWND, m: u32, a: usize, b: isize, left: usize) -> isize {
    let found = CONTROLS.with(|c| {
        let c = c.borrow();
        let c = c.iter().find(|c| c.h == h)?;
        let hook = left.checked_sub(1).and_then(|i| c.hooks.get(i).copied());
        Some((c.base, hook))
    });
    match found {
        Some((_, Some((hook, id, data)))) => {
            ACTIVE.with(|v| v.borrow_mut().push((h, left - 1)));
            let r = hook(h, m, a, b, id, data);
            ACTIVE.with(|v| v.borrow_mut().pop());
            r
        }
        Some((base, None)) => {
            let base = std::mem::transmute::<isize, WNDPROC>(base);
            CallWindowProcW(base, h, m, a, b)
        }
        None => DefWindowProcW(h, m, a, b),
    }
}
unsafe extern "system" fn entry(h: HWND, m: u32, a: usize, b: isize) -> isize {
    let all = CONTROLS.with(|c| {
        let c = c.borrow();
        c.iter().find(|c| c.h == h).map_or(0, |c| c.hooks.len())
    });
    let r = call(h, m, a, b, all);
    if m == WM_NCDESTROY {
        CONTROLS.with(|c| c.borrow_mut().retain(|c| c.h != h));
    }
    r
}
