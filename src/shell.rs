//! Tells Windows about SwiftPad: its name, the icon for text files, and which
//! files it can open. Only touches the current user's settings.
use super::*;
use windows_sys::Win32::System::Registry::*;

const TYPES: [&str; 14] = [
    "txt", "text", "log", "md", "ini", "cfg", "conf", "json", "csv", "tsv", "xml", "yaml", "yml",
    "toml",
];
const DOCUMENT: &str = "SwiftPad.Document";
/// The entry in the menu that a right-click on any file opens.
const MENU: &str = "Classes\\*\\shell\\SwiftPad";

/// The part of the registry to write in. Tests use their own.
pub struct Hive(pub &'static str);

impl Hive {
    fn path(&self, key: &str) -> Vec<u16> {
        w(&format!("{}{key}", self.0))
    }
    pub unsafe fn set(&self, key: &str, name: &str, value: &str) -> std::io::Result<()> {
        let data = w(value);
        match RegSetKeyValueW(
            HKEY_CURRENT_USER,
            self.path(key).as_ptr(),
            w(name).as_ptr(),
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        ) {
            0 => Ok(()),
            e => Err(std::io::Error::from_raw_os_error(e as i32)),
        }
    }
    #[cfg(any(feature = "setup", test))]
    pub unsafe fn set_number(&self, key: &str, name: &str, value: u32) -> std::io::Result<()> {
        match RegSetKeyValueW(
            HKEY_CURRENT_USER,
            self.path(key).as_ptr(),
            w(name).as_ptr(),
            REG_DWORD,
            (&raw const value).cast(),
            4,
        ) {
            0 => Ok(()),
            e => Err(std::io::Error::from_raw_os_error(e as i32)),
        }
    }
    pub unsafe fn get(&self, key: &str, name: &str) -> Option<String> {
        let mut b = [0u16; 1024];
        let mut n = size_of_val(&b) as u32;
        let code = RegGetValueW(
            HKEY_CURRENT_USER,
            self.path(key).as_ptr(),
            w(name).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            b.as_mut_ptr().cast(),
            &mut n,
        );
        (code == 0).then(|| frombuf(&b).display().to_string())
    }
    /// Whether text files are set up for this copy of the program.
    pub unsafe fn opens_with(&self, exe: &Path) -> bool {
        self.get(&format!("Classes\\{DOCUMENT}\\shell\\open\\command"), "")
            .is_some_and(|c| c.starts_with(&format!("\"{}\"", exe.display())))
    }
    pub unsafe fn has(&self, key: &str) -> bool {
        let mut h = null_mut();
        let path = self.path(key);
        let found = RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &mut h) == 0;
        if found {
            RegCloseKey(h);
        }
        found
    }
    /// Whether Windows gets this copy of the program ready after signing in.
    pub unsafe fn early(&self, exe: &Path) -> bool {
        self.get(RUN, "SwiftPad")
            .is_some_and(|c| c.starts_with(&format!("\"{}\"", exe.display())))
    }
    pub unsafe fn set_early(&self, exe: &Path, on: bool) -> std::io::Result<()> {
        if on {
            return self.set(RUN, "SwiftPad", &format!("\"{}\" {WARM}", exe.display()));
        }
        // Another copy may have been set up instead.
        if self.early(exe) {
            self.drop_value(RUN, "SwiftPad")
        }
        Ok(())
    }
    unsafe fn drop_value(&self, key: &str, name: &str) {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, self.path(key).as_ptr(), w(name).as_ptr());
    }
    pub unsafe fn drop_key(&self, key: &str) {
        RegDeleteTreeW(HKEY_CURRENT_USER, self.path(key).as_ptr());
    }
    /// Add "Edit with SwiftPad" to the menu of every file.
    pub unsafe fn add_menu(&self, exe: &Path) -> std::io::Result<()> {
        let exe = exe.display();
        self.set(MENU, "", locale::word("Edit with SwiftPad"))?;
        self.set(MENU, "Icon", &format!("\"{exe}\",-1"))?;
        // Without this, Windows leaves it out when more than 15 files are selected.
        self.set(MENU, "MultiSelectModel", "Player")?;
        self.set(
            &format!("{MENU}\\command"),
            "",
            &format!("\"{exe}\" \"%1\""),
        )
    }
    pub unsafe fn add(&self, path: &Path) -> std::io::Result<()> {
        let exe = path.display();
        let icon = format!("\"{exe}\",-2");
        let command = format!("\"{exe}\" \"%1\"");
        // Windows uses the first of these when someone picks SwiftPad.exe
        // by hand, and the second when they choose it in Settings.
        for class in ["Applications\\SwiftPad.exe", DOCUMENT] {
            let class = format!("Classes\\{class}");
            self.set(&class, "FriendlyAppName", "SwiftPad")?;
            self.set(&format!("{class}\\DefaultIcon"), "", &icon)?;
            let open = format!("{class}\\shell\\open");
            self.set(&open, "FriendlyAppName", "SwiftPad")?;
            self.set(&format!("{open}\\command"), "", &command)?;
        }
        self.add_menu(path)?;
        self.set(
            &format!("Classes\\{DOCUMENT}"),
            "",
            locale::word("Text document"),
        )?;
        let about = "SwiftPad\\Capabilities";
        self.set(about, "ApplicationName", "SwiftPad")?;
        self.set(
            about,
            "ApplicationDescription",
            locale::word("Text and code editor"),
        )?;
        self.set(about, "ApplicationIcon", &format!("\"{exe}\",-1"))?;
        for t in TYPES {
            self.set(
                &format!("{about}\\FileAssociations"),
                &format!(".{t}"),
                DOCUMENT,
            )?;
            self.set(&format!("Classes\\.{t}\\OpenWithProgids"), DOCUMENT, "")?;
        }
        self.set(
            "RegisteredApplications",
            "SwiftPad",
            &format!("{}{about}", self.0),
        )
    }
    /// Files that already open in SwiftPad keep doing so.
    pub unsafe fn remove(&self) {
        self.drop_value("RegisteredApplications", "SwiftPad");
        for t in TYPES {
            self.drop_value(&format!("Classes\\.{t}\\OpenWithProgids"), DOCUMENT);
        }
        self.drop_key("SwiftPad");
        self.drop_key(MENU);
        self.drop_key(&format!("Classes\\{DOCUMENT}"));
        let class = "Classes\\Applications\\SwiftPad.exe";
        self.drop_key(&format!("{class}\\DefaultIcon"));
        self.drop_value(class, "FriendlyAppName");
        self.drop_value(&format!("{class}\\shell\\open"), "FriendlyAppName");
    }
}

pub const USER: Hive = Hive("Software\\");

/// Windows starts the programs listed here after signing in.
const RUN: &str = "Microsoft\\Windows\\CurrentVersion\\Run";
pub const WARM: &str = "--warm-up";

/// Load what the first window needs and stop. Windows checks a program the first
/// time it runs and reads it from the disk. Doing that now makes the next start fast.
#[cfg(not(feature = "setup"))]
pub unsafe fn warm() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    for name in ["Scintilla.dll", "Lexilla.dll"] {
        let dll = exe.with_file_name(name);
        let _ = std::fs::read(&dll);
        LoadLibraryW(wide(&dll).as_ptr());
    }
    let _ = std::fs::read(&exe);
    chrome::init(GetDpiForSystem() as i32);
}
pub unsafe fn early() -> bool {
    std::env::current_exe().is_ok_and(|exe| USER.early(&exe))
}
pub unsafe fn set_early(on: bool) -> std::io::Result<()> {
    USER.set_early(&std::env::current_exe()?, on)
}

/// Versions before 0.13 had no entry in the right-click menu. Add it after an update,
/// if this copy is the one that Windows knows.
#[cfg(not(feature = "offline"))]
pub unsafe fn join_menu() {
    if let Ok(exe) = std::env::current_exe() {
        if USER.opens_with(&exe) && !USER.has(MENU) {
            let _ = USER.add_menu(&exe);
        }
    }
}
/// Add or remove SwiftPad, then have open windows redraw their icons.
pub unsafe fn register(on: bool) -> std::io::Result<()> {
    let result = if on {
        USER.add(&std::env::current_exe()?)
    } else {
        USER.remove();
        Ok(())
    };
    refresh();
    result
}
/// Have open windows redraw their icons.
pub unsafe fn refresh() {
    late::SHChangeNotify(SHCNE_ASSOCCHANGED as _, SHCNF_IDLIST, null(), null());
}
/// Open the page of Windows Settings where SwiftPad can become the default app.
pub unsafe fn choose_default(h: HWND) {
    late::ShellExecuteW(
        h,
        w("open").as_ptr(),
        w("ms-settings:defaultapps?registeredAppUser=SwiftPad").as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    );
}
pub unsafe fn ask(h: HWND) {
    let known = USER.has("SwiftPad\\Capabilities");
    let body = if known {
        "SwiftPad is in Open with and in the right-click menu of files, and the text files it opens have their own icon. Update this if you moved the SwiftPad folder."
    } else {
        "This adds SwiftPad to Open with, puts Edit with SwiftPad in the right-click menu of files, and gives the text files it opens their own icon. You can remove it here later."
    };
    let first = [(IDYES, "Set up"), (IDCANCEL, "Cancel")];
    let again = [(IDYES, "Update"), (IDNO, "Remove"), (IDCANCEL, "Cancel")];
    let buttons: &[_] = if known { &again } else { &first };
    let pick = sheet::choose(h, Tone::Ask, "Text files in Windows", body, buttons, IDYES);
    if pick != IDYES && pick != IDNO {
        return;
    }
    if let Err(e) = register(pick == IDYES) {
        return sheet::tell(
            h,
            Tone::Fail,
            "Couldn't change the Windows settings",
            &e.to_string(),
        );
    }
    if pick == IDNO {
        return prefs::note("Removed SwiftPad from Open with and the right-click menu");
    }
    if sheet::confirm(
        h,
        Tone::Ask,
        "Text files are set up",
        "To open them with a double-click, choose SwiftPad as the default app in Windows Settings.",
        "Open Settings",
        "Done",
    ) {
        choose_default(h)
    }
}

#[cfg(test)]
pub unsafe fn drop_tree(key: &str) {
    RegDeleteTreeW(HKEY_CURRENT_USER, w(key).as_ptr());
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adds_and_removes_everything() {
        let test = Hive("Software\\SwiftPad-test\\");
        unsafe {
            test.add(Path::new("C:\\A, b\\SwiftPad.exe")).unwrap();
            let read = |key: &str, name: &str| test.get(key, name);
            let app = "Classes\\Applications\\SwiftPad.exe";
            let is =
                |key: &str, name: &str, v: &str| assert_eq!(read(key, name).as_deref(), Some(v));
            is(app, "FriendlyAppName", "SwiftPad");
            is(
                &format!("{app}\\DefaultIcon"),
                "",
                "\"C:\\A, b\\SwiftPad.exe\",-2",
            );
            is("Classes\\.txt\\OpenWithProgids", DOCUMENT, "");
            is("SwiftPad\\Capabilities\\FileAssociations", ".txt", DOCUMENT);
            is(MENU, "", "Edit with SwiftPad");
            is(
                &format!("{MENU}\\command"),
                "",
                "\"C:\\A, b\\SwiftPad.exe\" \"%1\"",
            );
            let (ours, other) = (
                Path::new("C:\\A, b\\SwiftPad.exe"),
                Path::new("C:\\SwiftPad.exe"),
            );
            test.set_early(ours, true).unwrap();
            is(RUN, "SwiftPad", "\"C:\\A, b\\SwiftPad.exe\" --warm-up");
            test.set_early(other, false).unwrap();
            assert!(test.early(ours) && !test.early(other));
            test.set_early(ours, false).unwrap();
            assert!(!test.early(ours));
            test.remove();
            assert!(
                !test.has(MENU) && !test.has("SwiftPad") && !test.has("Classes\\SwiftPad.Document")
            );
            assert!(!test.has(&format!("{app}\\DefaultIcon")));
            assert_eq!(read(app, "FriendlyAppName"), None);
            assert_eq!(read("Classes\\.txt\\OpenWithProgids", DOCUMENT), None);
            // The files already set to open in SwiftPad still work.
            is(
                &format!("{app}\\shell\\open\\command"),
                "",
                "\"C:\\A, b\\SwiftPad.exe\" \"%1\"",
            );
            drop_tree("Software\\SwiftPad-test");
        }
    }
}
