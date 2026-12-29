//! Minimal x64 Unicode command interface for trusted, selection-based plug-ins.
use super::*;
#[repr(C)]
struct Handles {
    main: HWND,
    editor: HWND,
    second: HWND,
}
type Action = unsafe extern "C" fn();
type Bind = unsafe extern "C" fn(Handles);
#[repr(C)]
struct Item {
    label: [u16; 64],
    action: Option<Action>,
    id: i32,
    checked: u8,
    shortcut: *const u8,
}
#[derive(Default)]
pub struct Plugins {
    actions: Vec<(Bind, Action)>,
    loaded: Vec<PathBuf>,
}
impl Plugins {
    pub unsafe fn load(&mut self, h: HWND, editor: HWND, p: PathBuf) -> Result<(), String> {
        if self.loaded.contains(&p) {
            return Err("It's already loaded.".into());
        }
        if p.extension().is_none_or(|s| !s.eq_ignore_ascii_case("dll")) {
            return Err("Pick a 64-bit Windows plugin, which ends in .dll.".into());
        }
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        if !sheet::confirm(
            h,
            Tone::Warn,
            &format!("Load {name}?"),
            "Only load plugins you trust. A plugin can do anything your account can, and a faulty one can crash SwiftPad.\n\nOnly basic text commands work.",
            "Load plugin",
            "Cancel",
        ) {
            return Ok(());
        }
        self.load_confirmed(h, editor, p)
    }
    unsafe fn load_confirmed(&mut self, h: HWND, editor: HWND, p: PathBuf) -> Result<(), String> {
        let dll = LoadLibraryExW(
            wide(&p).as_ptr(),
            null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if dll.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let (Some(set), Some(get), Some(unicode)) = (
            GetProcAddress(dll, c"setInfo".as_ptr().cast()),
            GetProcAddress(dll, c"getFuncsArray".as_ptr().cast()),
            GetProcAddress(dll, c"isUnicode".as_ptr().cast()),
        ) else {
            return Err("This isn't a Notepad++ plugin.".into());
        };
        let unicode: unsafe extern "C" fn() -> i32 = transmute(unicode);
        if unicode() == 0 {
            return Err("This plugin is too old. SwiftPad needs a Unicode version.".into());
        }
        let bind: Bind = transmute(set);
        bind(Handles {
            main: h,
            editor,
            second: editor,
        });
        let funcs: unsafe extern "C" fn(*mut i32) -> *mut Item = transmute(get);
        let mut count = 0;
        let items = funcs(&mut count);
        if items.is_null() || !(1..=512).contains(&count) {
            return Err("Its list of commands couldn't be read.".into());
        }
        let sub = CreatePopupMenu();
        for i in 0..count {
            let entry = &mut *items.add(i as usize);
            if let Some(action) = entry.action {
                let id = 5000 + self.actions.len();
                entry.id = id as i32;
                let len = entry.label.iter().position(|v| *v == 0).unwrap_or(64);
                let name = String::from_utf16_lossy(&entry.label[..len]);
                AppendMenuW(sub, MF_STRING, id, w(&name).as_ptr());
                self.actions.push((bind, action));
            } else {
                AppendMenuW(sub, MF_SEPARATOR, 0, null());
            }
        }
        let main = chrome::menu_handle();
        let plugins = GetSubMenu(main, GetMenuItemCount(main) - 2);
        AppendMenuW(
            plugins,
            MF_POPUP,
            sub as _,
            w(&p.file_stem().unwrap_or_default().to_string_lossy()).as_ptr(),
        );
        DrawMenuBar(h);
        self.loaded.push(p);
        Ok(())
    }
    pub unsafe fn invoke(&self, h: HWND, editor: HWND, id: usize) {
        if let Some(&(bind, run)) = self.actions.get(id - 5000) {
            bind(Handles {
                main: h,
                editor,
                second: editor,
            });
            run();
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "needs the NppConverter plugin in target/npp"]
fn converter() {
    unsafe {
        let path = std::env::current_dir().unwrap();
        assert!(!LoadLibraryW(wide(&path.join("vendor/Scintilla.dll")).as_ptr()).is_null());
        let class = w("PluginHostTest");
        let mut wc: WNDCLASSW = zeroed();
        wc.lpszClassName = class.as_ptr();
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = GetModuleHandleW(null());
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            w("Test").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            800,
            500,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        menu(h);
        let e = child(h, "Scintilla", "", 0, 99);
        assert!(!e.is_null());
        let mut p = Plugins::default();
        p.load_confirmed(
            h,
            e,
            path.join("target/npp/plugins/NppConverter/NppConverter.dll"),
        )
        .unwrap();
        let main = chrome::menu_handle();
        let sub = GetSubMenu(GetSubMenu(main, GetMenuItemCount(main) - 2), 1);
        for i in 0..GetMenuItemCount(sub) {
            let mut b = [0; 128];
            let n = GetMenuStringW(sub, i as _, b.as_mut_ptr(), 128, MF_BYPOSITION);
            println!(
                "{} {}",
                GetMenuItemID(sub, i),
                String::from_utf16_lossy(&b[..n as usize])
            );
        }
        assert!(!p.actions.is_empty());
        send(e, 2181, 0, c"AB".as_ptr() as _);
        send(e, 2013, 0, 0);
        p.invoke(h, e, 5000);
        let mut b = [0u8; 64];
        send(e, 2182, 64, b.as_mut_ptr() as _);
        assert_eq!(&b[..5], b"4142\0");
        DestroyWindow(h);
    }
}
