//! Gets the newest release from GitHub and puts it in place of this one. It asks for a
//! public page and a file, and sends nothing about the PC, the version or the user.
use super::*;
use std::{
    fs, io,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Mutex,
    },
    time::{Duration, Instant},
};

pub const TIMER: usize = 13;
/// Runs until there is a good moment for the restart.
pub const WAIT: usize = 14;
const PAUSE: Duration = Duration::from_secs(2);
const PAGE: &str = "https://api.github.com/repos/888slln/SwiftPad/releases/latest";
const FILES: &str = "https://github.com/888slln/SwiftPad/releases/download/";
/// Only this one. The offline version has a file of its own.
const ZIP: &str = if cfg!(target_arch = "aarch64") {
    "SwiftPad-arm64.zip"
} else {
    "SwiftPad-x64.zip"
};
/// The program doesn't start without these.
const NEEDED: [&str; 3] = ["SwiftPad.exe", "Scintilla.dll", "Lexilla.dll"];
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Its date says when SwiftPad last looked.
const STAMP: &str = "updates.txt";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const LARGEST: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq)]
enum Job {
    /// Once a day.
    Look,
    /// Someone chose Help > Check for updates.
    Ask,
    /// Someone wants the new version.
    Install,
}
struct Outcome {
    job: Job,
    /// The newer version, if there is one.
    result: Result<Option<String>, String>,
}
static BUSY: AtomicBool = AtomicBool::new(false);
static DONE: Mutex<Option<Outcome>> = Mutex::new(None);
/// The new version is in place and only needs a restart.
static READY: AtomicBool = AtomicBool::new(false);
static RESTART: AtomicBool = AtomicBool::new(false);
thread_local! {
    static TYPED: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    /// The version that the box is about.
    static FOUND: RefCell<Option<String>> = const { RefCell::new(None) };
    /// What someone agreed to lose with the restart.
    static AGREED: std::cell::Cell<Vec<&'static str>> = const { std::cell::Cell::new(vec![]) };
}
/// Tells the new version to say that it is new.
const NEW: &str = "SWIFTPAD_UPDATED";

/// Where to look. The tests use a server on this PC, and no other address is accepted.
fn page() -> Option<String> {
    match std::env::var("SWIFTPAD_UPDATES") {
        Ok(v) if v.starts_with("http://127.0.0.1:") => Some(v),
        Ok(v) if v == "off" => None,
        _ => Some(PAGE.into()),
    }
}
/// The folder to update. Not one where SwiftPad was just built from source.
fn home() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if exe.with_extension("d").exists() {
        return None;
    }
    Some(exe.parent()?.to_owned())
}
fn due() -> bool {
    let last = fs::metadata(prefs::folder().join(STAMP)).and_then(|m| m.modified());
    // A date in the future is no reason to wait forever.
    last.map_or(true, |t| t.elapsed().map_or(true, |e| e >= DAY))
}
/// A newer version that an earlier look found.
fn known() -> Option<String> {
    let v = fs::read_to_string(prefs::folder().join(STAMP)).ok()?;
    newer(v.trim(), VERSION).then(|| v.trim().into())
}
/// The box in the title row. Empty texts take it away.
unsafe fn offer(h: HWND, label: &str, tip: &str) {
    UI.with(|u| u.borrow_mut().skin.offer = (locale::text(label), locale::text(tip)));
    InvalidateRect(h, null(), 0);
}
unsafe fn available(h: HWND, version: &str) {
    FOUND.set(Some(version.into()));
    let tip = format!("Update to SwiftPad {version} and restart");
    offer(h, "Update available", &tip)
}
/// Look for updates a while after the start, so that it stays fast.
pub unsafe fn arm(h: HWND) {
    if std::env::var_os(NEW).is_some() {
        std::env::remove_var(NEW);
        prefs::note(format!("SwiftPad was updated to version {VERSION}"));
        shell::join_menu();
    }
    if !prefs::get().updates {
        if !READY.load(SeqCst) && !BUSY.load(SeqCst) {
            offer(h, "", "")
        }
        return;
    }
    if let Some(page) = page() {
        SetTimer(h, TIMER, if page == PAGE { 20_000 } else { 500 }, None);
    }
}
pub unsafe fn timer(h: HWND) {
    KillTimer(h, TIMER);
    if !prefs::get().updates {
        return;
    }
    if let Some(dir) = home() {
        install::clear_old(&dir);
    }
    // A window can stay open for days.
    SetTimer(h, TIMER, 60 * 60 * 1000, None);
    if READY.load(SeqCst) || BUSY.load(SeqCst) {
        return;
    }
    if let Some(v) = known() {
        available(h, &v)
    }
    if due() {
        begin(h, Job::Look);
    }
}
/// Help > Check for updates.
pub unsafe fn check(app: &App) {
    if READY.load(SeqCst) {
        accept(app)
    } else if begin(app.h, Job::Ask) {
        prefs::note("Looking for an update…");
    }
}
/// What a restart can't bring back, besides what can be undone.
unsafe fn losses(app: &App) -> Vec<&'static str> {
    let any = [
        (app.comparing(), "the comparison"),
        (app.panes.is_some() && !app.comparing(), "the split view"),
        (
            features::recording() || features::recorded(),
            "the recorded macro",
        ),
        (app.scanning.is_some(), "the search results"),
        (
            !app.undo.is_empty(),
            "the way back from the last replace in files",
        ),
    ];
    any.into_iter().filter(|v| v.0).map(|v| v.1).collect()
}
/// Someone clicked the box. Ask before anything happens.
pub unsafe fn accept(app: &App) {
    let found = FOUND.with(|v| v.borrow().clone()).or_else(known);
    let Some(v) = found.filter(|_| !BUSY.load(SeqCst)) else {
        return;
    };
    let ready = READY.load(SeqCst);
    let lost = losses(app);
    let mut body = if ready {
        "It is installed already. SwiftPad closes for a moment and opens again."
    } else {
        "SwiftPad downloads it, then closes for a moment and opens again."
    }
    .to_owned();
    body = locale::text(&body) + locale::word(" Your tabs and unsaved text come back.") + "\n\n";
    body += locale::word("This doesn't come back: what you can undo");
    for (i, what) in lost.iter().enumerate() {
        body += locale::word(if i + 1 == lost.len() { " and " } else { ", " });
        body += locale::word(what);
    }
    body += locale::word(".");
    let (title, yes) = if ready {
        (format!("Restart to use SwiftPad {v}?"), "Restart")
    } else {
        (format!("Update to SwiftPad {v}?"), "Update and restart")
    };
    let buttons = [(IDYES, yes), (IDCANCEL, "Not now")];
    if sheet::choose(app.h, Tone::Ask, &title, &body, &buttons, IDYES) != IDYES {
        return;
    }
    AGREED.set(lost);
    if ready {
        PostMessageW(app.h, CMD, 112, 0);
    } else if begin(app.h, Job::Install) {
        offer(
            app.h,
            "Updating…",
            "SwiftPad restarts when the new version is here",
        )
    }
}
/// A key went to SwiftPad.
pub fn typed() {
    TYPED.set(Some(Instant::now()))
}
/// The new version is in place, and someone wanted a restart. Wait for a pause in
/// typing, so that no key goes to a window that is closing. If there is something new
/// to lose by now, leave it to them.
pub unsafe fn restart_soon(app: &mut App) {
    let typing = TYPED.get().is_some_and(|t| t.elapsed() < PAUSE);
    if typing || !GetCapture().is_null() || app.work.is_some() {
        return;
    }
    KillTimer(app.h, WAIT);
    let agreed = AGREED.take();
    if losses(app).iter().all(|l| agreed.contains(l)) {
        app.command(112, 0)
    }
}
/// Do this on another thread. False if something is still going on.
unsafe fn begin(h: HWND, job: Job) -> bool {
    if BUSY.swap(true, SeqCst) {
        return false;
    }
    let window = h as usize;
    std::thread::spawn(move || {
        let result = run(job);
        if let Ok(mut done) = DONE.lock() {
            *done = Some(Outcome { job, result });
        }
        // Any message wakes the window, and then it calls `finished`. A message with the
        // answer itself would be lost while a menu or another message is open.
        PostMessageW(window as HWND, WM_NULL, 0, 0);
    });
    true
}
/// Tell about the answer, once there is one.
pub unsafe fn finished(app: &App) {
    let h = app.h;
    let Some(done) = DONE.lock().ok().and_then(|mut v| v.take()) else {
        return;
    };
    BUSY.store(false, SeqCst);
    match (done.job, done.result) {
        (Job::Install, Ok(Some(v))) => {
            READY.store(true, SeqCst);
            FOUND.set(Some(v.clone()));
            // In case the window stays open.
            let tip = format!("SwiftPad {v} is installed. Click to restart");
            offer(h, "Restart to update", &tip);
            SetTimer(h, WAIT, 500, None);
        }
        (Job::Look, Ok(Some(v))) => available(h, &v),
        (Job::Ask, Ok(Some(v))) => {
            available(h, &v);
            accept(app)
        }
        (Job::Look, Ok(None)) => offer(h, "", ""),
        (_, Ok(None)) => {
            offer(h, "", "");
            let body = format!("You have version {VERSION}, which is the newest one.");
            sheet::tell(h, Tone::Info, "SwiftPad is up to date", &body)
        }
        // It tries again tomorrow.
        (Job::Look, Err(_)) => {}
        (job, Err(e)) => {
            if let (Job::Install, Some(v)) = (job, known()) {
                available(h, &v)
            }
            let body = format!("{e}\n\nYour version still works. You can also get the new one from github.com/888slln/SwiftPad/releases.");
            sheet::tell(h, Tone::Fail, "Couldn't update SwiftPad", &body)
        }
    }
}
/// Whether to start again once the window has closed.
pub fn restart(on: bool) {
    RESTART.store(on, SeqCst)
}
pub fn start_again() {
    if let Some(exe) = std::env::current_exe()
        .ok()
        .filter(|_| RESTART.load(SeqCst))
    {
        session::release();
        let _ = std::process::Command::new(exe).env(NEW, "1").spawn();
    }
}

fn run(job: Job) -> Result<Option<String>, String> {
    let Some(page) = page() else {
        return Err("Updates are turned off on this PC.".into());
    };
    let Some(dir) = home() else {
        return Err("This copy was built from source, so it isn't replaced.".into());
    };
    // Before asking, so that several windows don't all do it.
    prefs::write(STAMP, &known().unwrap_or_else(|| VERSION.into()));
    let text = unsafe { get(&page, 4 * 1024 * 1024) }?;
    let from = if page == PAGE { FILES } else { &page };
    let found = release(&String::from_utf8_lossy(&text), from)?;
    if !newer(&found.version, VERSION) {
        prefs::write(STAMP, VERSION);
        return Ok(None);
    }
    prefs::write(STAMP, &found.version);
    if job != Job::Install {
        return Ok(Some(found.version));
    }
    let zip = unsafe { get(&found.url, LARGEST) }?;
    if edit::digest(2, &zip).is_none_or(|d| d != found.sha256) {
        return Err("The download is damaged or isn't the file that was published.".into());
    }
    let files = unzip(&zip)?;
    // The program has its version inside. With a wrong one, it would be offered forever.
    let mark: Vec<u8> = found
        .version
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let exe = files.iter().find(|f| f.0 == NEEDED[0]);
    if !exe.is_some_and(|f| f.1.windows(mark.len()).any(|w| w == mark)) {
        return Err("The download has another version than GitHub says.".into());
    }
    swap(&dir, &files).map_err(|e| format!("The new files couldn't be saved. {e}"))?;
    unsafe { install::updated(&found.version) };
    Ok(Some(found.version))
}

#[derive(Debug, PartialEq)]
struct Release {
    version: String,
    url: String,
    sha256: String,
}
fn numbers(v: &str) -> Option<[u32; 3]> {
    let mut parts = v.split('.').map(|p| {
        let plain = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
        p.parse().ok().filter(|_| plain)
    });
    let all = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(all)
}
fn newer(a: &str, b: &str) -> bool {
    numbers(a) > numbers(b)
}
/// What GitHub says about the newest release. Files may only come from `from`.
fn release(text: &str, from: &str) -> Result<Release, String> {
    let odd = || "GitHub's answer doesn't describe a release.".to_owned();
    let all = Json::read(text).ok_or_else(odd)?;
    let tag = all.get("tag_name").and_then(Json::text).ok_or_else(odd)?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    numbers(version).ok_or_else(odd)?;
    let Some(Json::List(files)) = all.get("assets") else {
        return Err(odd());
    };
    let is = |f: &&Json| f.get("name").and_then(Json::text) == Some(ZIP);
    let file = files.iter().find(is).ok_or_else(odd)?;
    let text = |name| file.get(name).and_then(Json::text).ok_or_else(odd);
    let url = text("browser_download_url")?;
    let sum = text("digest")?.strip_prefix("sha256:").ok_or_else(odd)?;
    if !url.starts_with(from) || url.contains("..") || sum.len() != 64 {
        return Err(odd());
    }
    Ok(Release {
        version: version.into(),
        url: url.into(),
        sha256: sum.to_ascii_lowercase(),
    })
}
/// As much of JSON as a description of a release needs.
enum Json {
    Text(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
    Other,
}
impl Json {
    fn read(text: &str) -> Option<Self> {
        let mut rest = text.trim_start();
        let v = Self::value(&mut rest, 0)?;
        rest.trim_start().is_empty().then_some(v)
    }
    fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Map(v) => v.iter().find(|v| v.0 == key).map(|v| &v.1),
            _ => None,
        }
    }
    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(v) => Some(v),
            _ => None,
        }
    }
    fn take(rest: &mut &str, c: char) -> bool {
        let next = rest.trim_start().strip_prefix(c);
        *rest = next.unwrap_or(rest);
        next.is_some()
    }
    fn value(rest: &mut &str, depth: usize) -> Option<Self> {
        if depth > 50 {
            return None;
        }
        *rest = rest.trim_start();
        if rest.starts_with('"') {
            return Self::string(rest).map(Self::Text);
        }
        let list = Self::take(rest, '[');
        if list || Self::take(rest, '{') {
            let (mut items, mut map) = (vec![], vec![]);
            let end = if list { ']' } else { '}' };
            if !Self::take(rest, end) {
                loop {
                    if list {
                        items.push(Self::value(rest, depth + 1)?)
                    } else {
                        *rest = rest.trim_start();
                        let key = Self::string(rest)?;
                        if !Self::take(rest, ':') {
                            return None;
                        }
                        map.push((key, Self::value(rest, depth + 1)?))
                    }
                    if Self::take(rest, end) {
                        break;
                    }
                    if !Self::take(rest, ',') {
                        return None;
                    }
                }
            }
            return Some(if list {
                Self::List(items)
            } else {
                Self::Map(map)
            });
        }
        let word = |c: char| !(c.is_ascii_alphanumeric() || "+-.".contains(c));
        let n = rest.find(word).unwrap_or(rest.len());
        *rest = &rest[n..];
        (n > 0).then_some(Self::Other)
    }
    fn string(rest: &mut &str) -> Option<String> {
        let mut out = String::new();
        let mut chars = rest.strip_prefix('"')?.chars();
        loop {
            match chars.next()? {
                '"' => break,
                '\\' => out.push(match chars.next()? {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    'b' | 'f' => ' ',
                    'u' => {
                        let code = chars.as_str().get(..4)?;
                        chars = chars.as_str()[4..].chars();
                        let code = u32::from_str_radix(code, 16).ok()?;
                        char::from_u32(code).unwrap_or('?')
                    }
                    c => c,
                }),
                c => out.push(c),
            }
        }
        *rest = chars.as_str();
        Some(out)
    }
}

/// Download something. Windows checks the certificate and follows GitHub to where it
/// keeps its files, but never from a secure address to one that isn't.
unsafe fn get(url: &str, most: usize) -> Result<Vec<u8>, String> {
    use late::*;
    const SECURE: u32 = 0x0080_0000;
    let offline = || {
        let e = io::Error::last_os_error();
        match e.raw_os_error() {
            Some(12002 | 12007 | 12029 | 12030) => {
                "GitHub can't be reached. Check your internet connection.".to_owned()
            }
            Some(12175) => "The connection to GitHub isn't secure, so it was stopped.".to_owned(),
            _ => format!("The download failed. {e}"),
        }
    };
    let (rest, secure) = match url.strip_prefix("https://") {
        Some(v) => (v, true),
        None => (url.strip_prefix("http://").ok_or("Wrong address.")?, false),
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match host.split_once(':') {
        Some((host, port)) => (host, port.parse().map_err(|_| "Wrong address.")?),
        None => (host, if secure { 443 } else { 80 }),
    };
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { late::WinHttpCloseHandle(self.0) };
            }
        }
    }
    let check = |h: *mut core::ffi::c_void| {
        if h.is_null() {
            return Err(offline());
        }
        Ok(Handle(h))
    };
    // GitHub wants a name for the program. This is all it gets. 4 is the usual proxy.
    let agent = w("SwiftPad");
    let session = check(WinHttpOpen(agent.as_ptr(), 4, null(), null(), 0))?;
    WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
    let to = check(WinHttpConnect(session.0, w(host).as_ptr(), port, 0))?;
    let request = check(WinHttpOpenRequest(
        to.0,
        w("GET").as_ptr(),
        w(&format!("/{path}")).as_ptr(),
        null(),
        null(),
        null(),
        if secure { SECURE } else { 0 },
    ))?;
    // No cookies, and no signing in with the Windows account.
    let without = 1u32 | 4;
    if WinHttpSetOption(request.0, 63, (&raw const without).cast(), 4) == 0
        || WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
        || WinHttpReceiveResponse(request.0, null_mut()) == 0
    {
        return Err(offline());
    }
    let (mut code, mut n) = (0u32, 4u32);
    // The status as a number.
    let what = 19 | 0x2000_0000;
    let to = (&raw mut code).cast();
    if WinHttpQueryHeaders(request.0, what, null(), to, &mut n, null_mut()) == 0 {
        return Err(offline());
    }
    if code != 200 {
        return Err(format!(
            "GitHub answered with error {code}. Try again later."
        ));
    }
    let mut out = vec![];
    let mut part = vec![0u8; 65536];
    loop {
        let mut n = 0;
        let size = part.len() as u32;
        if WinHttpReadData(request.0, part.as_mut_ptr().cast(), size, &mut n) == 0 {
            return Err(offline());
        }
        if n == 0 {
            return Ok(out);
        }
        out.extend_from_slice(&part[..n as usize]);
        if out.len() > most {
            return Err("The download is too large.".into());
        }
    }
}

type Files = Vec<(String, Vec<u8>)>;
/// The files of the program from its ZIP file, in memory.
fn unzip(zip: &[u8]) -> Result<Files, String> {
    let stage = std::env::temp_dir().join(format!("SwiftPad-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    let done = (|| {
        fs::create_dir_all(&stage)?;
        let file = stage.join(ZIP);
        fs::write(&file, zip)?;
        if !plugin::expand(&file, &stage) {
            return Err(io::Error::other("The ZIP file couldn't be opened."));
        }
        let mut files = vec![];
        for e in fs::read_dir(stage.join("SwiftPad"))? {
            let e = e?;
            if e.file_type()?.is_file() {
                let name = e.file_name().to_string_lossy().into_owned();
                files.push((name, fs::read(e.path())?))
            }
        }
        Ok(files)
    })();
    let _ = fs::remove_dir_all(&stage);
    let files: Files = done.map_err(|e| e.to_string())?;
    let whole = |name: &&str| {
        let mut all = files.iter();
        all.any(|f| f.0 == **name && f.1.starts_with(b"MZ"))
    };
    if !NEEDED.iter().all(|n| whole(&n)) {
        return Err("The ZIP file isn't complete.".into());
    }
    Ok(files)
}
/// Put all files in place, or leave everything as it was. Windows can rename a program
/// that is running, but can't overwrite it.
fn swap(dir: &Path, files: &[(String, Vec<u8>)]) -> io::Result<()> {
    use std::io::Write;
    let fresh = |name: &str| dir.join(format!("{name}.new"));
    let changed: Vec<_> = files
        .iter()
        .filter(|(name, data)| !fs::read(dir.join(name)).is_ok_and(|old| old == *data))
        .collect();
    let mut moved: Vec<(PathBuf, Option<PathBuf>)> = vec![];
    let result = (|| {
        for (name, data) in &changed {
            let mut f = fs::File::create(fresh(name))?;
            f.write_all(data)?;
            // On the disk before the old one goes, in case the power fails.
            f.sync_all()?;
        }
        for (name, _) in &changed {
            let to = dir.join(name);
            let mut old = None;
            if to.exists() {
                let free = (0..100)
                    .map(|i| dir.join(format!("{name}.{i}.old")))
                    .find(|p| !p.exists())
                    .ok_or(io::ErrorKind::AlreadyExists)?;
                fs::rename(&to, &free)?;
                old = Some(free)
            }
            moved.push((to.clone(), old));
            fs::rename(fresh(name), &to)?;
        }
        Ok(())
    })();
    if result.is_err() {
        for (to, old) in moved.iter().rev() {
            let _ = match old {
                Some(old) => fs::rename(old, to),
                None => fs::remove_file(to),
            };
        }
        for (name, _) in &changed {
            let _ = fs::remove_file(fresh(name));
        }
        return result;
    }
    // Those in use go the next time.
    for old in moved.iter().filter_map(|m| m.1.as_ref()) {
        let _ = fs::remove_file(old);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    fn answer(tag: &str, url: &str, sum: &str) -> String {
        format!(
            r#"{{"id":1,"tag_name":"{tag}","draft":false,"n":-1.5e+3,"body":"Notes \"tag_name\":\"v9.9.9\" \u00e9\n","assets":[
            {{"name":"SwiftPad-Without-Updater-x64.zip","digest":"sha256:{0}","browser_download_url":"{FILES}{tag}/SwiftPad-Without-Updater-x64.zip"}},
            {{"name":"SwiftPad-Setup-x64.exe","uploader":{{"id":2}},"digest":"sha256:0","browser_download_url":"x"}},
            {{"name":"{ZIP}","uploader":{{}},"digest":"{sum}","browser_download_url":"{url}"}}]}}"#,
            "0".repeat(64)
        )
    }
    #[test]
    fn compares_versions() {
        for (a, b, want) in [
            ("0.10.2", "0.10.1", true),
            ("0.11.0", "0.9.9", true),
            ("1.0.0", "0.99.0", true),
            ("0.10.1", "0.10.1", false),
            ("0.9.9", "0.10.0", false),
            ("1.0", "0.1.0", false),
            ("1.0.0-beta", "0.1.0", false),
            ("+1.0.0", "0.1.0", false),
        ] {
            assert_eq!(newer(a, b), want, "{a} {b}");
        }
    }
    #[test]
    fn reads_a_release() {
        let sum = "AB".repeat(32);
        let digest = format!("sha256:{sum}");
        let url = format!("{FILES}v1.2.3/{ZIP}");
        let found = release(&answer("v1.2.3", &url, &digest), FILES).unwrap();
        assert_eq!(
            (&*found.version, &*found.url, found.sha256),
            ("1.2.3", &*url, sum.to_lowercase())
        );
        // Anything odd stops it.
        for (tag, url, sum) in [
            ("latest", &*url, &*digest),
            ("v1.2.3", "https://github.com/other/a.zip", &digest),
            ("v1.2.3", &format!("{FILES}../../other/a.zip"), &digest),
            ("v1.2.3", "http://github.com/888slln/SwiftPad", &digest),
            ("v1.2.3", &url, "sha256:12"),
            ("v1.2.3", &url, ""),
        ] {
            assert!(release(&answer(tag, url, sum), FILES).is_err(), "{url}");
        }
        let whole = answer("v1.2.3", &url, &digest);
        for n in (0..whole.len()).filter(|n| whole.is_char_boundary(*n)) {
            assert!(release(&whole[..n], FILES).is_err());
        }
        assert!(Json::read(&"[".repeat(100_000)).is_none());
        for bad in ["", "{", "{}", "[1,]", "\"\\u12", "{\"a\" 1}", "nonsense"] {
            assert!(release(bad, FILES).is_err());
        }
    }
    #[test]
    fn replaces_all_files_or_none() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("swiftpad-swap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let files = |text: &str| -> Files {
            ["a.exe", "b.dll", "c.md"]
                .map(|n| (n.to_owned(), format!("{n} {text}").into_bytes()))
                .into()
        };
        let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
        let count = || fs::read_dir(&dir).unwrap().count();
        swap(&dir, &files("one")).unwrap();
        assert_eq!((read("a.exe"), count()), ("a.exe one".into(), 3));
        // Renaming works while a file is in use, and the old one stays for now.
        let hold = |name: &str, share| {
            let mut o = fs::OpenOptions::new();
            o.read(true).share_mode(share).open(dir.join(name)).unwrap()
        };
        let open = hold("b.dll", 1 | 4);
        swap(&dir, &files("two")).unwrap();
        assert_eq!(read("b.dll"), "b.dll two");
        drop(open);
        for e in fs::read_dir(&dir).unwrap().flatten() {
            if e.path().extension().is_some_and(|e| e == "old") {
                fs::remove_file(e.path()).unwrap()
            }
        }
        // The last file can't be renamed, so the others go back too.
        let open = hold("c.md", 1);
        assert!(swap(&dir, &files("three")).is_err());
        drop(open);
        for name in ["a.exe", "b.dll", "c.md"] {
            assert_eq!(read(name), format!("{name} two"));
        }
        assert_eq!(count(), 3);
        fs::remove_dir_all(&dir).unwrap();
    }
}
