//! Puts SwiftPad on this PC for the current user, and takes it off again. The
//! setup program is this same code built with the `setup` feature, which also
//! holds the packed files.
use super::*;
use shell::Hive;
use std::io;

const FILES: [&str; 6] = [
    "SwiftPad.exe",
    "Scintilla.dll",
    "Lexilla.dll",
    "guide.md",
    "LICENSE",
    "Scintilla-License.txt",
];
const APPS: &str = "Microsoft\\Windows\\CurrentVersion\\Uninstall\\SwiftPad";
const RUN: &str = "Microsoft\\Windows\\CurrentVersion\\App Paths\\SwiftPad.exe";
#[cfg(feature = "setup")]
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What the setup program calls itself, and what its SwiftPad does online.
#[cfg(all(feature = "setup", not(feature = "offline")))]
const KIND: (&str, &str) = ("", "It looks for a new version on GitHub once a day.");
#[cfg(all(feature = "setup", feature = "offline"))]
const KIND: (&str, &str) = (
    " offline",
    "This is the offline version. It never looks for updates.",
);

/// Where everything goes. Tests use their own folders and registry key.
struct Place {
    dir: PathBuf,
    shortcut: PathBuf,
    hive: Hive,
}
impl Place {
    fn new() -> Option<Self> {
        let folder = |name| std::env::var_os(name).map(PathBuf::from);
        Some(Self {
            dir: folder("LOCALAPPDATA")?.join("Programs\\SwiftPad"),
            shortcut: folder("APPDATA")?
                .join("Microsoft\\Windows\\Start Menu\\Programs\\SwiftPad.lnk"),
            hive: shell::USER,
        })
    }
    fn exe(&self) -> PathBuf {
        self.dir.join("SwiftPad.exe")
    }
    /// True if a file was in use, so an open window still runs the old version.
    #[cfg(any(feature = "setup", test))]
    unsafe fn install(&self, files: &[(String, Vec<u8>)], version: &str) -> io::Result<bool> {
        std::fs::create_dir_all(&self.dir)?;
        clear_old(&self.dir);
        let mut busy = false;
        for (name, data) in files {
            busy |= self.replace(name, data)?;
        }
        if let Some(menu) = self.shortcut.parent() {
            std::fs::create_dir_all(menu)?;
        }
        shortcut(&self.exe(), &self.shortcut)?;
        self.hive.add(&self.exe())?;
        let exe = self.exe().display().to_string();
        let size: usize = files.iter().map(|f| f.1.len()).sum();
        for (name, value) in [
            ("DisplayName", "SwiftPad"),
            ("DisplayVersion", version),
            ("Publisher", "SwiftPad"),
            ("DisplayIcon", &format!("{exe},0")),
            ("InstallLocation", &self.dir.display().to_string()),
            ("UninstallString", &format!("\"{exe}\" --uninstall")),
            (
                "QuietUninstallString",
                &format!("\"{exe}\" --uninstall --quiet"),
            ),
            ("URLInfoAbout", "https://github.com/888slln/SwiftPad"),
        ] {
            self.hive.set(APPS, name, value)?;
        }
        for (name, value) in [
            ("EstimatedSize", (size / 1024) as u32),
            ("NoModify", 1),
            ("NoRepair", 1),
        ] {
            self.hive.set_number(APPS, name, value)?;
        }
        // Lets people start it by typing its name in the Run box.
        self.hive.set(RUN, "", &exe)?;
        Ok(busy)
    }
    /// Write a file next to the old one, then swap them. Windows can rename a
    /// program that is running, but can't overwrite it.
    #[cfg(any(feature = "setup", test))]
    fn replace(&self, name: &str, data: &[u8]) -> io::Result<bool> {
        let to = self.dir.join(name);
        if std::fs::read(&to).is_ok_and(|old| old == data) {
            return Ok(false);
        }
        let new = self.dir.join(format!("{name}.new"));
        std::fs::write(&new, data)?;
        if std::fs::rename(&new, &to).is_ok() {
            return Ok(false);
        }
        let old = (0..100)
            .map(|i| self.dir.join(format!("{name}.{i}.old")))
            .find(|p| !p.exists())
            .ok_or(io::ErrorKind::AlreadyExists)?;
        std::fs::rename(&to, &old)?;
        if let Err(e) = std::fs::rename(&new, &to) {
            // Keep the version that was there.
            let _ = std::fs::rename(&old, &to);
            return Err(e);
        }
        Ok(true)
    }
    /// Whether `exe` is the copy that the setup program made.
    unsafe fn owns(&self, exe: &Path) -> bool {
        let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        self.hive
            .get(APPS, "InstallLocation")
            .zip(exe.parent())
            .is_some_and(|(at, dir)| same(Path::new(&at), dir))
    }
    /// Only removes what the setup program added. Settings and tabs stay.
    unsafe fn remove(&self) -> io::Result<()> {
        // A program can't delete its own file while it runs, but it can move it.
        // Windows clears the temporary folder from time to time.
        let exe = self.exe();
        if exe.exists() && std::fs::remove_file(&exe).is_err() {
            let name = format!("SwiftPad-removed-{}.exe", std::process::id());
            std::fs::rename(&exe, std::env::temp_dir().join(name))?;
        }
        for name in FILES {
            let _ = std::fs::remove_file(self.dir.join(name));
        }
        clear_old(&self.dir);
        // Anything else in the folder isn't ours, and then the folder stays.
        let _ = std::fs::remove_dir(&self.dir);
        let _ = std::fs::remove_file(&self.shortcut);
        // Another copy may have been set up for text files since.
        if self.hive.opens_with(&exe) {
            self.hive.remove();
            self.hive.drop_key("Classes\\Applications\\SwiftPad.exe");
        }
        let _ = self.hive.set_early(&exe, false);
        self.hive.drop_key(RUN);
        self.hive.drop_key(APPS);
        Ok(())
    }
}
/// Files from earlier updates that were in use at the time.
pub fn clear_old(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let ours = FILES.iter().any(|f| name.starts_with(f));
        if ours && (name.ends_with(".old") || name.ends_with(".new")) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}
/// Show the new version in the list of apps in Windows, if this copy is there.
#[cfg(not(feature = "offline"))]
pub unsafe fn updated(version: &str) {
    let exe = std::env::current_exe().unwrap_or_default();
    if let Some(place) = Place::new().filter(|p| p.owns(&exe)) {
        let _ = place.hive.set(APPS, "DisplayVersion", version);
    }
}
/// Make a Start menu entry through IShellLinkW and IPersistFile.
#[cfg(any(feature = "setup", test))]
unsafe fn shortcut(exe: &Path, to: &Path) -> io::Result<()> {
    use windows_sys::{core::GUID, Win32::System::Com::*};
    type Object = *mut *const [usize; 32];
    type Plain = unsafe extern "system" fn(Object) -> u32;
    type Text = unsafe extern "system" fn(Object, *const u16) -> i32;
    type Query = unsafe extern "system" fn(Object, *const GUID, *mut Object) -> i32;
    type Save = unsafe extern "system" fn(Object, *const u16, i32) -> i32;
    const LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
    const LINK_W: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    const FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    let check = |code: i32| match code {
        0.. => Ok(()),
        _ => Err(io::Error::from_raw_os_error(code)),
    };
    late::CoInitializeEx(null(), COINIT_APARTMENTTHREADED as _);
    let mut link: Object = null_mut();
    check(late::CoCreateInstance(
        &LINK,
        null_mut(),
        CLSCTX_INPROC_SERVER,
        &LINK_W,
        (&raw mut link).cast(),
    ))?;
    let call = |i: usize| (**link)[i];
    let folder = exe.parent().unwrap_or(exe);
    transmute::<_, Text>(call(7))(link, w("Text and code editor").as_ptr());
    transmute::<_, Text>(call(9))(link, wide(folder).as_ptr());
    let mut result = check(transmute::<_, Text>(call(20))(link, wide(exe).as_ptr()));
    let mut file: Object = null_mut();
    if result.is_ok() {
        result = check(transmute::<_, Query>(call(0))(link, &FILE, &mut file));
    }
    if result.is_ok() {
        result = check(transmute::<_, Save>((**file)[6])(
            file,
            wide(to).as_ptr(),
            1,
        ));
        transmute::<_, Plain>((**file)[2])(file);
    }
    transmute::<_, Plain>(call(2))(link);
    result
}
/// A SwiftPad window that runs from this file.
unsafe fn window_of(exe: &Path) -> bool {
    use windows_sys::Win32::System::Threading::*;
    let class = w("SwiftPadWindow");
    let mut h = null_mut();
    loop {
        h = FindWindowExW(null_mut(), h, class.as_ptr(), null());
        if h.is_null() {
            return false;
        }
        let mut id = 0;
        GetWindowThreadProcessId(h, &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            continue;
        }
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, b.as_mut_ptr(), &mut n) != 0;
        CloseHandle(process);
        let path = PathBuf::from(OsString::from_wide(&b[..n as usize]));
        if ok && path.canonicalize().ok() == exe.canonicalize().ok() {
            return true;
        }
    }
}
unsafe fn dress() {
    SetProcessDPIAware();
    locale::choose(&prefs::Prefs::load().language);
    chrome::init(GetDpiForSystem() as i32);
}
/// `SwiftPad.exe --uninstall`, which Windows runs from its list of apps. Returns
/// the exit code.
pub unsafe fn uninstall(quiet: bool) -> i32 {
    dress();
    let say = |tone, title: &str, body: &str| {
        if !quiet {
            sheet::tell(null_mut(), tone, title, body)
        }
    };
    let exe = std::env::current_exe().unwrap_or_default();
    let Some(place) = Place::new().filter(|p| p.owns(&exe)) else {
        say(
            Tone::Info,
            "This copy wasn't installed",
            "It came from the ZIP file. To remove it, close SwiftPad and delete its folder.",
        );
        return 1;
    };
    let body = "This removes the program, its Start menu entry and its place in Open with. Your files, settings and remembered tabs stay.";
    if !quiet
        && !sheet::confirm(
            null_mut(),
            Tone::Ask,
            "Remove SwiftPad?",
            body,
            "Remove",
            "Keep",
        )
    {
        return 2;
    }
    while window_of(&exe) {
        let buttons = [(IDRETRY, "Try again"), (IDCANCEL, "Cancel")];
        let title = "SwiftPad is still open";
        let body = "Close its windows, then try again. Your tabs are remembered.";
        if quiet || sheet::choose(null_mut(), Tone::Ask, title, body, &buttons, IDRETRY) != IDRETRY
        {
            return 2;
        }
    }
    let result = place.remove();
    shell::refresh();
    match result {
        Ok(()) => {
            let kept = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            let body = format!(
                "Settings and remembered tabs are still in {}. Delete that folder if you don't need them.",
                kept.unwrap_or_default().join("SwiftPad").display()
            );
            say(Tone::Info, "SwiftPad was removed", &body);
            0
        }
        Err(e) => {
            say(Tone::Fail, "Couldn't remove SwiftPad", &e.to_string());
            1
        }
    }
}
/// The setup program. `--quiet` installs without asking anything.
#[cfg(feature = "setup")]
pub unsafe fn setup() -> i32 {
    // This runs from the downloads folder, where a website may have left a file with
    // the name of a Windows library. Only load libraries from the Windows folder.
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    let quiet = std::env::args_os().any(|a| a == "--quiet");
    dress();
    let fail = |e: io::Error| {
        if !quiet {
            sheet::tell(
                null_mut(),
                Tone::Fail,
                "Couldn't install SwiftPad",
                &e.to_string(),
            )
        }
        1
    };
    let Some(place) = Place::new() else {
        return fail(io::ErrorKind::NotFound.into());
    };
    let update = place.exe().exists();
    if !quiet {
        let (title, yes) = if update {
            (format!("Update to SwiftPad {VERSION}{}?", KIND.0), "Update")
        } else {
            (format!("Install SwiftPad {VERSION}{}?", KIND.0), "Install")
        };
        let body = if update {
            "Your settings and open tabs stay as they are."
        } else {
            "It goes in your own user folder, so you don't need to be an administrator. You'll find it in the Start menu and in Open with for text files."
        };
        let body = &format!("{} {}", locale::word(body), locale::word(KIND.1));
        let buttons = [(IDYES, yes), (IDCANCEL, "Cancel")];
        if sheet::choose(null_mut(), Tone::Ask, &title, body, &buttons, IDYES) != IDYES {
            return 2;
        }
    }
    let busy = match unpack().and_then(|files| place.install(&files, VERSION)) {
        Ok(busy) => busy,
        Err(e) => return fail(e),
    };
    shell::refresh();
    // Windows checks the new files now instead of when they are first opened.
    let _ = std::process::Command::new(place.exe())
        .arg(shell::WARM)
        .spawn();
    if quiet {
        return 0;
    }
    let title = if update {
        "SwiftPad is up to date"
    } else {
        "SwiftPad is installed"
    };
    let body = if busy {
        "An older version is still open. Close it and open SwiftPad again to use the new one. Your tabs are remembered."
    } else {
        "To open text files with a double-click, make SwiftPad the default app for them in Windows Settings."
    };
    let buttons = [
        (IDYES, "Open SwiftPad"),
        (IDNO, "Default apps"),
        (IDCANCEL, "Close"),
    ];
    match sheet::choose(null_mut(), Tone::Info, title, body, &buttons, IDYES) {
        IDYES => open(&wide(&place.exe())),
        IDNO => shell::choose_default(null_mut()),
        _ => {}
    }
    0
}
#[cfg(feature = "setup")]
unsafe fn open(what: &[u16]) {
    late::ShellExecuteW(
        null_mut(),
        w("open").as_ptr(),
        what.as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    );
}
/// The files that `tools/pack.ps1` packed: for each one the length of the name,
/// the name, the size and the contents.
#[cfg(feature = "setup")]
unsafe fn unpack() -> io::Result<Vec<(String, Vec<u8>)>> {
    use late::{CloseDecompressor, CreateDecompressor, Decompress};
    use windows_sys::Win32::Storage::Compression::COMPRESS_ALGORITHM_LZMS;
    static PACKED: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/target/setup/files.bin"
    ));
    let (size, packed) = PACKED.split_at(8);
    let mut all = vec![0u8; u64::from_le_bytes(size.try_into().unwrap()) as usize];
    let (mut h, mut n) = (0 as _, 0);
    if CreateDecompressor(COMPRESS_ALGORITHM_LZMS, null(), &mut h) == 0
        || Decompress(
            h,
            packed.as_ptr().cast(),
            packed.len(),
            all.as_mut_ptr().cast(),
            all.len(),
            &mut n,
        ) == 0
        || n != all.len()
    {
        return Err(io::Error::last_os_error());
    }
    CloseDecompressor(h);
    let mut files = vec![];
    let mut rest = &all[..];
    let mut take = |n: usize| {
        let (a, b) = rest.split_at(n);
        rest = b;
        a
    };
    for _ in FILES {
        let n = u32::from_le_bytes(take(4).try_into().unwrap()) as usize;
        let name = String::from_utf8_lossy(take(n)).into_owned();
        let n = u32::from_le_bytes(take(4).try_into().unwrap()) as usize;
        files.push((name, take(n).to_vec()));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    #[test]
    fn installs_updates_and_removes() {
        let root = std::env::temp_dir().join(format!("swiftpad-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let place = Place {
            dir: root.join("Programs, a\\SwiftPad"),
            shortcut: root.join("Menu\\SwiftPad.lnk"),
            hive: Hive("Software\\SwiftPad-install-test\\"),
        };
        let files = |text: &str| -> Vec<(String, Vec<u8>)> {
            FILES
                .map(|f| (f.to_string(), format!("{f} {text}").into_bytes()))
                .into()
        };
        unsafe {
            assert!(!place.owns(&place.exe()));
            assert!(!place.install(&files("one"), "1.0").unwrap());
            for name in FILES {
                assert!(place.dir.join(name).exists());
            }
            assert!(place.shortcut.metadata().unwrap().len() > 300);
            assert!(place.owns(&place.exe()));
            assert!(!place.owns(&root.join("SwiftPad.exe")));
            assert!(place.hive.opens_with(&place.exe()));
            let entry = |name| place.hive.get(APPS, name).unwrap();
            assert_eq!(entry("DisplayVersion"), "1.0");
            assert!(entry("UninstallString").ends_with("SwiftPad.exe\" --uninstall"));

            // Update while the old version is in use: it can be renamed, but not
            // written to.
            let open = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(1 | 4)
                .open(place.dir.join("Lexilla.dll"))
                .unwrap();
            place.install(&files("two"), "1.1").unwrap();
            assert_eq!(
                std::fs::read_to_string(place.dir.join("Lexilla.dll")).unwrap(),
                "Lexilla.dll two"
            );
            assert_eq!(place.hive.get(APPS, "DisplayVersion").unwrap(), "1.1");
            drop(open);
            place.install(&files("two"), "1.1").unwrap();
            let left = std::fs::read_dir(&place.dir).unwrap().count();
            assert_eq!(left, FILES.len());

            // A file that someone else put there stays, and so does the folder.
            std::fs::write(place.dir.join("notes.txt"), "mine").unwrap();
            place.remove().unwrap();
            let left: Vec<_> = std::fs::read_dir(&place.dir)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            assert_eq!(left, ["notes.txt"]);
            assert!(!place.shortcut.exists());
            assert!(!place.hive.has(APPS));
            assert!(!place.hive.has(RUN));
            assert!(!place.hive.has("Classes\\Applications\\SwiftPad.exe"));

            place.install(&files("three"), "1.2").unwrap();
            std::fs::remove_file(place.dir.join("notes.txt")).unwrap();
            // Another copy was set up for text files later, so its entries stay.
            place
                .hive
                .add(Path::new("C:\\Other\\SwiftPad.exe"))
                .unwrap();
            place.remove().unwrap();
            assert!(!place.dir.exists());
            assert!(place.hive.opens_with(Path::new("C:\\Other\\SwiftPad.exe")));
            shell::drop_tree("Software\\SwiftPad-install-test");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
