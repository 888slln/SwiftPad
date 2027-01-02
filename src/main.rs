#![windows_subsystem = "windows"]
// The setup program only uses the pop-ups and the installer.
#![cfg_attr(feature = "setup", allow(dead_code, unused_imports))]
mod answer;
mod changes;
mod chrome;
mod column;
mod compare;
mod dark;
mod diff;
mod dock;
mod edit;
mod features;
mod find;
mod hook;
mod install;
mod io;
mod keys;
mod kinds;
mod lang;
mod large;
mod late;
mod links;
mod markdown;
mod menus;
mod npp;
mod outline;
mod pattern;
mod plugin;
mod prefs;
mod prompt;
mod replace;
mod scan;
mod session;
mod sheet;
mod shell;
mod table;
mod themes;
mod tidy;
#[cfg(not(feature = "offline"))]
mod update;
mod view;
use io::*;
use sheet::Tone;
use std::{
    cell::RefCell,
    ffi::{CString, OsString},
    mem::*,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr::*,
    sync::mpsc,
    time::SystemTime,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        Com::*,
        LibraryLoader::*,
        Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy},
        SystemInformation::{GetLocalTime, GetTickCount},
        Threading::{GetCurrentProcess, GetCurrentThreadId, SetProcessWorkingSetSize},
    },
    UI::{
        Controls::{Dialogs::*, DRAWITEMSTRUCT, MEASUREITEMSTRUCT},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
fn frombuf(b: &[u16]) -> PathBuf {
    OsString::from_wide(&b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())]).into()
}
unsafe fn send(h: HWND, m: u32, a: usize, b: isize) -> isize {
    SendMessageW(h, m, a, b)
}
/// Follow the mouse from a click in this window on. True while the button is down.
unsafe fn dragging(h: HWND, m: u32, a: usize) -> bool {
    match m {
        WM_LBUTTONDOWN => {
            SetCapture(h);
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
        }
        _ => {}
    }
    m != WM_LBUTTONUP && a & 1 != 0
}
/// "1 file", "2 files" or "3 matches".
fn plural(n: usize, one: &str) -> String {
    // Chinese nouns carry their own measure word and never change form.
    if !one.is_ascii() {
        return format!("{} {one}", group(n));
    }
    let more = match n {
        1 => "",
        _ if one.ends_with("ch") => "es",
        _ => "s",
    };
    format!("{} {one}{more}", group(n))
}
/// Whether this is a name such as "new 1", which SwiftPad gives by itself.
fn numbered(name: &str) -> bool {
    let n = name
        .strip_prefix("新建 ")
        .or_else(|| name.strip_prefix("new "));
    n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}
unsafe fn title(h: HWND, s: &str) {
    SetWindowTextW(h, w(s).as_ptr());
}
unsafe fn value(h: HWND) -> String {
    let mut b = vec![0; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32);
    String::from_utf16_lossy(&b[..n as usize])
}
unsafe fn child(h: HWND, class: &str, label: &str, style: u32, id: usize) -> HWND {
    let a = CreateWindowExW(
        0,
        w(class).as_ptr(),
        w(label).as_ptr(),
        WS_CHILD | style,
        0,
        0,
        1,
        1,
        h,
        id as _,
        GetModuleHandleW(null()),
        null(),
    );
    send(a, WM_SETFONT, UI.with(|u| u.borrow().font as usize), 0);
    a
}
/// A list along the side of the window. Its rows are drawn from `UI`.
unsafe fn side_list(h: HWND, id: usize, row: i32, count: usize) -> HWND {
    let style = WS_VSCROLL
        | LBS_NODATA as u32
        | LBS_NOTIFY as u32
        | LBS_OWNERDRAWFIXED as u32
        | LBS_NOINTEGRALHEIGHT as u32;
    let list = child(h, "LISTBOX", "", style, id);
    send(list, LB_SETITEMHEIGHT, 0, px(row) as _);
    send(list, LB_SETCOUNT, count, 0);
    chrome::see_through(list, h);
    chrome::theme(list, UI.with(|u| u.borrow().dark));
    list
}
/// Height of a row in the folder panel.
const FILE_ROW: i32 = 22;
/// Paint a control again. Without a control, Windows would repaint everything.
unsafe fn redraw(h: HWND) {
    if !h.is_null() {
        InvalidateRect(h, null(), 1);
    }
}
/// Cut and copy that take the whole line when nothing is selected.
const CUT: u32 = 2810;
/// The status of an editor that couldn't use the clipboard.
const BUSY: usize = 1100;
const COPY: u32 = 2519;
/// Ask for files to open, or for one to save to.
unsafe fn dialog(h: HWND, save: bool, name: &str) -> Vec<PathBuf> {
    if save {
        return ask_file(h, &kinds::filter(), save, name, false);
    }
    ask_file(h, "所有文件\0*.*\0文本文件\0*.txt\0", save, name, true)
}
unsafe fn ask_file(h: HWND, filter: &str, save: bool, name: &str, many: bool) -> Vec<PathBuf> {
    let mut b = vec![0u16; 32768];
    for (i, c) in name.encode_utf16().take(260).enumerate() {
        b[i] = c
    }
    let mut d: OPENFILENAMEW = zeroed();
    d.lStructSize = size_of_val(&d) as _;
    d.hwndOwner = h;
    d.lpstrFile = b.as_mut_ptr();
    d.nMaxFile = b.len() as _;
    // Empty for a name without a folder, and then Windows picks one.
    let start = wide(Path::new(name).parent().unwrap_or(Path::new("")));
    let filter = w(filter);
    d.lpstrFilter = filter.as_ptr();
    if save {
        d.nFilterIndex = kinds::place(name, UI.with(|u| u.borrow().lang));
        d.lpstrInitialDir = start.as_ptr();
        // Not null, so a name without an extension gets the one of the chosen type.
        d.lpstrDefExt = [0].as_ptr();
    }
    d.Flags = OFN_EXPLORER
        | OFN_NOCHANGEDIR
        | OFN_PATHMUSTEXIST
        | if save {
            OFN_OVERWRITEPROMPT
        } else {
            OFN_FILEMUSTEXIST
        }
        | if many { OFN_ALLOWMULTISELECT } else { 0 };
    let ok = if save {
        late::GetSaveFileNameW(&mut d)
    } else {
        late::GetOpenFileNameW(&mut d)
    };
    if ok == 0 {
        return vec![];
    }
    let mut parts = b
        .split(|&v| v == 0)
        .take_while(|s| !s.is_empty())
        .map(frombuf);
    let Some(base) = parts.next() else {
        return vec![];
    };
    let files: Vec<_> = parts.map(|s| base.join(s)).collect();
    if files.is_empty() {
        vec![base]
    } else {
        files
    }
}
const CMD: u32 = WM_APP + 1;
// Entries with id 0 are separators. Ids from SUB insert a prepared submenu.
const SUB: usize = 1_000_000;
unsafe fn build(items: &[(usize, &str)], subs: &[HMENU]) -> HMENU {
    let m = CreatePopupMenu();
    for &(id, label) in items {
        if id == 0 {
            AppendMenuW(m, MF_SEPARATOR, 0, null());
        } else if id >= SUB {
            AppendMenuW(m, MF_POPUP, subs[id - SUB] as usize, w(label).as_ptr());
        } else {
            AppendMenuW(m, MF_STRING, id, w(label).as_ptr());
        }
    }
    m
}
unsafe fn menu() {
    let sep = (0, "");
    let recent = CreatePopupMenu();
    let large = build(
        &[
            (45, "编辑此页"),
            (18, "加载整个文件"),
            sep,
            (46, "转到页…\tCtrl+J"),
            (16, "上一页\tAlt+Left"),
            (17, "下一页\tAlt+Right"),
            (39, "第一页"),
            (40, "最后一页"),
        ],
        &[],
    );
    let eol = build(
        &[
            (31, "Windows (CR LF)"),
            (32, "Unix (LF)"),
            (33, "Old Mac (CR)"),
        ],
        &[],
    );
    let case = build(
        &[
            (2341, "大写\tCtrl+Shift+U"),
            (2340, "小写\tCtrl+U"),
            (319, "首字母大写"),
            (320, "反转大小写"),
        ],
        &[],
    );
    let lines = build(
        &[
            (2469, "复制行或选区\tCtrl+D"),
            (2338, "删除行\tCtrl+Shift+L"),
            (2620, "上移\tCtrl+Shift+Up"),
            (2621, "下移\tCtrl+Shift+Down"),
            (318, "合并行\tCtrl+J"),
            sep,
            (26, "升序排序"),
            (310, "降序排序"),
            (311, "按数字排序"),
            (312, "反转顺序"),
            sep,
            (27, "删除重复行"),
            (315, "删除空行"),
        ],
        &[],
    );
    let blanks = build(
        &[
            (313, "删除行尾空格"),
            (314, "删除行首空格"),
            sep,
            (316, "制表符转空格"),
            (317, "行首空格转制表符"),
        ],
        &[],
    );
    let comment = build(
        &[
            (325, "切换行注释\tCtrl+Q"),
            (326, "切换块注释\tCtrl+Shift+Q"),
        ],
        &[],
    );
    let clip = build(
        &[(328, "完整路径"), (329, "文件名"), (330, "文件夹路径")],
        &[],
    );
    let marks = build(
        &[
            (22, "切换书签\tCtrl+F2"),
            (23, "下一个书签\tF2"),
            (324, "上一个书签\tShift+F2"),
            (323, "清除所有书签"),
            sep,
            (321, "复制书签行"),
            (322, "删除书签行"),
        ],
        &[],
    );
    let zoom = build(
        &[
            (2333, "放大\tCtrl+Plus"),
            (2334, "缩小\tCtrl+Minus"),
            (28, "重置缩放\tCtrl+0"),
        ],
        &[],
    );
    let tab = build(&[(381, "2"), (382, "4"), (383, "8")], &[]);
    let subs = [
        recent, large, eol, case, lines, blanks, comment, clip, marks, zoom, tab,
    ];
    let languages: Vec<_> = lang::all().iter().map(|l| l.name).collect();
    let languages: Vec<_> = (400..).zip(languages).collect();
    let mut themes = vec![(15, "切换浅色/深色主题"), sep];
    for dark in [true, false] {
        let all = themes::THEMES.iter().enumerate();
        themes.extend(
            all.filter(|t| t.1.dark == dark)
                .map(|(i, t)| (themes::FIRST + i, t.name)),
        );
        if dark {
            themes.push(sep)
        }
    }
    let menus: [&[(usize, &str)]; 12] = [
        &[
            (1, "新建\tCtrl+N"),
            (510, "新建窗口\tCtrl+Shift+N"),
            (2, "打开…\tCtrl+O"),
            (3, "打开文件夹…\tCtrl+Shift+O"),
            (SUB, "最近打开的文件"),
            (307, "重新打开关闭的标签页\tCtrl+Shift+T"),
            sep,
            (4, "保存\tCtrl+S"),
            (5, "另存为…\tCtrl+Shift+S"),
            (302, "另存副本为…"),
            (6, "全部保存"),
            (301, "从磁盘重新加载"),
            sep,
            (308, "在文件资源管理器中显示"),
            (349, "用默认应用打开"),
            (348, "在此处打开 PowerShell"),
            (SUB + 1, "大文件"),
            sep,
            (54, "保存会话"),
            (55, "恢复会话"),
            (305, "导入 Notepad++ 的标签页"),
            sep,
            (346, "打印…"),
            sep,
            (7, "关闭\tCtrl+W"),
            (303, "全部关闭\tCtrl+Shift+W"),
            (304, "关闭其他标签页"),
            (8, "退出\tAlt+F4"),
        ],
        &[
            (2176, "撤销\tCtrl+Z"),
            (2011, "重做\tCtrl+Y"),
            sep,
            (2177, "剪切\tCtrl+X"),
            (2178, "复制\tCtrl+C"),
            (2179, "粘贴\tCtrl+V"),
            (2013, "全选\tCtrl+A"),
            (338, "选择下一个匹配项\tCtrl+Shift+D"),
            (502, "列编辑…\tAlt+C"),
            sep,
            (SUB + 4, "行"),
            (SUB + 3, "转换大小写"),
            (SUB + 6, "注释"),
            (SUB + 5, "空白"),
            (SUB + 2, "换行符"),
            sep,
            (347, "补全单词\tCtrl+Space"),
            (327, "插入日期和时间"),
            (SUB + 7, "复制到剪贴板"),
            sep,
            (344, "只读"),
        ],
        &[
            (10, "查找…\tCtrl+F"),
            (11, "替换…\tCtrl+H"),
            (48, "在文件中查找…\tCtrl+Shift+F"),
            (505, "在文件中替换…\tCtrl+Shift+H"),
            (508, "撤销在文件中的替换…"),
            (20, "查找下一个\tF3"),
            (21, "查找上一个\tShift+F3"),
            sep,
            (336, "查找选中的词\tCtrl+F3"),
            (337, "向上查找选中的词\tCtrl+Shift+F3"),
            (333, "统计匹配数"),
            (331, "标记所有匹配项"),
            (332, "清除标记"),
            sep,
            (12, "转到行…\tCtrl+G"),
            (334, "转到匹配的括号\tCtrl+B"),
            (335, "选中到匹配的括号"),
            (SUB + 8, "书签"),
            sep,
            (42, "按名称筛选文件…\tCtrl+P"),
            (43, "刷新文件夹\tF5"),
        ],
        &[
            (14, "文件夹面板"),
            (374, "文档缩略图"),
            (500, "函数列表"),
            (49, "分屏\tF6"),
            sep,
            (13, "自动换行"),
            (24, "显示空白字符"),
            (25, "显示换行符"),
            (372, "显示缩进参考线"),
            (373, "显示行号"),
            (378, "显示 CSV 列\tF9"),
            (395, "显示 Markdown 预览\tF9"),
            sep,
            (58, "全部折叠"),
            (59, "全部展开"),
            (SUB + 9, "缩放"),
            sep,
            (9, "下一个标签页\tCtrl+Tab"),
            (377, "上一个标签页\tCtrl+Shift+Tab"),
            sep,
            (375, "跟随文件变化"),
            (370, "窗口置顶"),
            (371, "全屏\tF11"),
        ],
        &[
            (394, "ANSI"),
            (34, "UTF-8"),
            (35, "UTF-8（带 BOM）"),
            (37, "UTF-16 BE（带 BOM）"),
            (36, "UTF-16 LE（带 BOM）"),
        ],
        &languages,
        &[
            (379, "快捷键映射…"),
            (380, "编辑器字体…"),
            (390, "增大字号"),
            (391, "减小字号"),
            sep,
            (SUB + 10, "制表符宽度"),
            (384, "用空格代替制表符"),
            (385, "自动缩进"),
            (386, "输入时提示单词"),
            (387, "自动闭合括号和引号"),
            sep,
            (388, "记住标签页和未保存的文本"),
            (389, "随 Windows 启动"),
            #[cfg(not(feature = "offline"))]
            (399, "检查更新"),
            sep,
            (509, "Windows 中的文本文件…"),
        ],
        &[
            (514, "比较两个文件…\tF8"),
            (515, "与已保存的版本比较"),
            (516, "下一处差异\tF7"),
            (517, "上一处差异\tShift+F7"),
            (518, "比较时忽略空格"),
            sep,
            (511, "整理 JSON 或 XML\tCtrl+Shift+J"),
            (512, "压缩 JSON 或 XML"),
            (513, "检查 JSON 或 XML"),
            sep,
            (339, "文档摘要"),
            sep,
            (340, "复制 MD5"),
            (341, "复制 SHA-1"),
            (342, "复制 SHA-256"),
            (343, "复制 SHA-512"),
        ],
        &[
            (51, "开始/停止录制\tCtrl+Shift+R"),
            (52, "播放一次\tCtrl+Shift+P"),
            (53, "播放十次"),
        ],
        &[
            (plugin::ADD, "添加插件…"),
            (plugin::FOLDER, "打开插件文件夹"),
        ],
        &themes,
        &[
            #[cfg(not(feature = "offline"))]
            (398, "检查更新…"),
            #[cfg(not(feature = "offline"))]
            sep,
            (41, "关于 SwiftPad"),
        ],
    ];
    let bar = CreateMenu();
    let own = menus.map(|items| build(items, &subs));
    for (name, m) in chrome::MENUS.iter().zip(own) {
        AppendMenuW(bar, MF_POPUP, m as usize, w(name).as_ptr());
    }
    keys::collect(bar);
    UI.with(|u| {
        let s = &mut u.borrow_mut().skin;
        s.menu = bar;
        s.own = own;
        s.recent = recent;
        s.large = large;
        s.eol = eol;
    });
}
#[derive(Default)]
struct Ui {
    skin: chrome::Skin,
    font: HFONT,
    dark: bool,
    tabs: Vec<String>,
    active: usize,
    first: usize,
    status: String,
    entries: Vec<Entry>,
    rows: Vec<usize>,
    side: i32,
    folder: String,
    paged: bool,
    prefs: prefs::Prefs,
    lang: &'static lang::Lang,
    noted: Option<std::time::Instant>,
}
thread_local! {static UI:RefCell<Ui>=RefCell::new(Ui::default());}
// What had the keyboard when someone went to another program.
thread_local! {static FOCUS:std::cell::Cell<HWND>=const{std::cell::Cell::new(null_mut())};}
thread_local! {static PACE:std::cell::Cell<u8>=const{std::cell::Cell::new(8)};}
fn px(i: i32) -> i32 {
    i * chrome::DPI.get() / 96
}
/// 1234567 as 1,234,567.
fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',')
        }
        out.push(c)
    }
    out
}
fn rgb(v: u32) -> u32 {
    v.swap_bytes() >> 8
}
unsafe fn rect(dc: HDC, x: i32, y: i32, r: i32, b: i32, color: u32) {
    let brush = CreateSolidBrush(rgb(color));
    FillRect(
        dc,
        &RECT {
            left: x,
            top: y,
            right: r,
            bottom: b,
        },
        brush,
    );
    DeleteObject(brush);
}
unsafe fn size(h: HWND) -> (i32, i32) {
    let mut a = zeroed();
    GetClientRect(h, &mut a);
    (a.right, a.bottom)
}
/// WM_SYSTIMER, which Windows uses to blink the caret.
const BLINK: u32 = 0x118;
/// The timer that stops the caret from blinking.
const REST: usize = 3;
/// The timer that gives memory back when nothing happens.
const LEND: usize = 4;
thread_local! {
    /// The editor whose caret has stopped blinking, and its usual speed.
    static STILL: std::cell::Cell<(HWND, isize)> = const { std::cell::Cell::new((null_mut(), 0)) };
}
/// The window updates every 65 ms while something is happening and for half a
/// second afterwards. Then it does nothing until something happens again.
unsafe fn stir(h: HWND) {
    if PACE.replace(8) == 0 {
        SetTimer(h, 1, 65, None);
    }
    session::arm(h);
}
/// `watch` keeps a slow update going, for example to follow a log.
unsafe fn settle(h: HWND, watch: bool) {
    let pace = PACE.get();
    PACE.set(pace.saturating_sub(1));
    if pace > 1 {
        return;
    }
    if pace == 1 {
        tidy();
        session::come_back();
    }
    if !watch {
        KillTimer(h, 1);
        lend_soon(h);
    } else if pace == 1 {
        SetTimer(h, 1, 500, None);
    }
}
/// Give memory that was freed back to Windows. Loading a file, for example, needs
/// some that is of no use afterwards.
unsafe fn tidy() {
    use windows_sys::Win32::System::Memory::HeapSetInformation;
    // HeapOptimizeResources for every pool, version 1, no flags.
    let what = [1u32, 0];
    HeapSetInformation(null_mut(), 3, what.as_ptr().cast(), size_of_val(&what));
}
fn small() -> bool {
    use windows_sys::Win32::System::ProcessStatus::*;
    unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS = zeroed();
        let n = size_of_val(&m) as u32;
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, n) != 0
            && m.PagefileUsage < 32 * 1024 * 1024
    }
}
unsafe fn lend_soon(h: HWND) {
    SetTimer(h, LEND, if small() { 5000 } else { 60_000 }, None);
}
/// Nothing has happened for a while, so let Windows have the memory. The next key
/// or click brings back the little it needs within a few milliseconds. With a very
/// large file that takes longer, so then only while another window is in use.
unsafe fn lend(h: HWND) {
    KillTimer(h, LEND);
    if PACE.get() == 0 && (small() || GetActiveWindow().is_null()) {
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
/// The caret blinks for a while after a key, a click or a change of focus, and
/// then stays still, like in other Windows text boxes.
unsafe fn blink(h: HWND) {
    let (editor, speed) = STILL.replace((null_mut(), 0));
    if !editor.is_null() && IsWindow(editor) != 0 {
        send(editor, 2076, speed as usize, 0);
        ShowCaret(editor);
    }
    let mut time = 5000u32;
    SystemParametersInfoW(SPI_GETCARETTIMEOUT, 0, &mut time as *mut _ as _, 0);
    if time != u32::MAX {
        SetTimer(h, REST, time.max(1000), None);
    }
}
unsafe fn rest(h: HWND) {
    KillTimer(h, REST);
    let editor = GetFocus();
    if GetDlgCtrlID(editor) == 99 {
        STILL.set((editor, send(editor, 2075, 0, 0)));
        send(editor, 2076, 0, 0);
        // The editor also has an invisible caret, which tells screen readers and
        // the magnifier where the text cursor is. It blinks as well.
        HideCaret(editor);
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, a: usize, b: isize) -> isize {
    // A blinking caret only causes timers and painting.
    let quiet = m == WM_NOTIFY && InSendMessageEx(null()) == ISMEX_NOSEND && features::painted(b);
    if !quiet && !matches!(m, WM_TIMER | WM_PAINT | WM_ERASEBKGND) {
        stir(h)
    }
    if plugin::on() {
        match m {
            answer::FIRST..=2199 | answer::FILE..=4099 => return answer::reply(h, m, a, b),
            plugin::STAND_IN if b != 0 => return plugin::from_thread(a & 1, b),
            WM_COMMAND if b == 0 && plugin::command(h, a, b) => return 0,
            WM_SIZE | WM_MOVE | WM_ACTIVATE | WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => {
                plugin::relay(m, a, b)
            }
            _ => {}
        }
    }
    match m {
        WM_NCCALCSIZE if a != 0 => {
            if IsZoomed(h) != 0 {
                let r = &mut *(b as *mut RECT);
                let edge = |i| GetSystemMetricsForDpi(i, GetDpiForWindow(h));
                let pad = edge(SM_CXSIZEFRAME) + edge(SM_CXPADDEDBORDER);
                InflateRect(r, -pad, -pad);
            }
            return 0;
        }
        // Plugins can find the menus in the window, but it draws them itself.
        WM_NCCALCSIZE if plugin::on() => return 0,
        WM_SYSCOMMAND if a & 0xfff0 == SC_KEYMENU as usize && b != 32 && plugin::on() => {}
        WM_NCHITTEST => return chrome::test(h, b),
        WM_GETMINMAXINFO => {
            let mm = &mut *(b as *mut MINMAXINFO);
            mm.ptMinTrackSize = POINT {
                x: px(515),
                y: px(368),
            };
            return 0;
        }
        WM_PAINT => chrome::paint(h),
        WM_TIMER if a == 6 => chrome::tip(h),
        // Only a dialog's own message loop brings this one here.
        WM_TIMER if a == 1 => {
            KillTimer(h, 1);
            PACE.set(0);
        }
        WM_TIMER if a == session::TIMER => session::soon(),
        #[cfg(not(feature = "offline"))]
        WM_TIMER if a == update::TIMER => update::timer(h),
        WM_TIMER if a == markdown::TIMER => markdown::settle(h),
        WM_MENUSELECT => chrome::menu_select(a, b),
        // Windows gives the keyboard to the window itself when someone comes back to it.
        WM_ACTIVATE if a & 0xffff == 0 => {
            let f = GetFocus();
            if IsChild(h, f) != 0 {
                FOCUS.set(f)
            }
        }
        WM_SETFOCUS => {
            let f = FOCUS.get();
            if IsChild(h, f) != 0 && IsWindowVisible(f) != 0 {
                SetFocus(f);
            } else {
                plugin::look(|a| SetFocus(a.d().h));
            }
        }
        WM_ACTIVATEAPP if a != 0 => {
            PostMessageW(h, CMD, 107, 0);
        }
        WM_CONTEXTMENU => {
            if GetDlgCtrlID(a as HWND) == 99 {
                PostMessageW(h, CMD, 106, b);
            }
        }
        WM_ERASEBKGND => return 1,
        WM_CTLCOLORLISTBOX | WM_CTLCOLOREDIT => {
            let c = UI.with(|u| chrome::colors(u.borrow().dark));
            let bg = if m == WM_CTLCOLORLISTBOX {
                c.pane
            } else {
                c.rail
            };
            SetTextColor(a as _, rgb(c.ink));
            SetBkColor(a as _, rgb(bg));
            SetDCBrushColor(a as _, rgb(bg));
            return GetStockObject(DC_BRUSH) as _;
        }
        WM_DRAWITEM => {
            let item = &*(b as *const DRAWITEMSTRUCT);
            if item.CtlType == 1 {
                menus::draw(item)
            } else if item.CtlID == 50 {
                chrome::row(item)
            } else {
                chrome::symbol(item)
            }
            return 1;
        }
        WM_MEASUREITEM => {
            let item = &mut *(b as *mut MEASUREITEMSTRUCT);
            if item.CtlType != 1 {
                return DefWindowProcW(h, m, a, b);
            }
            menus::measure(item);
            return 1;
        }
        WM_MENUCHAR => return menus::letter((a & 65535) as _, b as _),
        WM_NCRBUTTONUP if a == HTCAPTION as usize => {
            menus::window(h, Some((b as i16 as i32, (b >> 16) as i16 as i32)))
        }
        WM_SYSCOMMAND if a & 0xfff0 == SC_KEYMENU as usize && b == 32 => menus::window(h, None),
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP
        | WM_LBUTTONDBLCLK => chrome::pointer(h, m, b),
        0x02a3 => chrome::move_to(h, 0),
        WM_CAPTURECHANGED => chrome::cancel_press(),
        WM_NOTIFY => {
            // A plugin's thread may have asked for the change that an editor reports.
            let own =
                InSendMessageEx(null()) == ISMEX_NOSEND || plugin::on() && plugin::on_stack(b);
            if a == 99 && own {
                if features::focused(b) {
                    blink(h)
                }
                features::notify(h, b);
            } else if a == 99 {
                // Another program is talking to the editor. What `b` points to can't
                // be trusted then.
                session::unsure();
            } else if own && b != 0 && plugin::on() {
                // An editor that a plugin made.
                plugin::editor(&*(b as *const features::Notice));
            }
        }
        2028 if b != 0 && InSendMessageEx(null()) == ISMEX_NOSEND => {
            *(b as *mut i32) = 0;
            return 1;
        }
        WM_COMMAND => {
            let id = a & 65535;
            if id == 73 && a >> 16 == 1 {
                PostMessageW(h, CMD, 501, 0);
            }
            if id == 50 && a >> 16 == 2 || id != 50 && id != 73 && a >> 16 == 0 {
                PostMessageW(h, CMD, id, 0);
            }
        }
        WM_CLOSE => {
            PostMessageW(h, CMD, 8, 0);
        }
        WM_COPYDATA => return session::receive(h, b),
        WM_QUERYENDSESSION => {
            let safe = session::ending();
            if !safe {
                ShutdownBlockReasonCreate(h, w("有未保存的文本。").as_ptr());
            }
            return safe as isize;
        }
        WM_ENDSESSION => {
            if a != 0 {
                session::ending();
                plugin::end();
            } else {
                ShutdownBlockReasonDestroy(h);
            }
        }
        WM_SIZE => {
            PostMessageW(h, CMD, 101, 0);
        }
        WM_MOVE => prompt::follow(h),
        // The window is on a monitor with another scale now.
        WM_DPICHANGED => {
            let dpi = a & 0xffff;
            chrome::rescale(dpi as i32);
            if let Some(r) = (b as *const RECT).as_ref() {
                let (width, height) = (r.right - r.left, r.bottom - r.top);
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                SetWindowPos(h, null_mut(), r.left, r.top, width, height, flags);
            }
            PostMessageW(h, CMD, 110, dpi as _);
        }
        // The main loop handles commands itself, so this is another one.
        CMD if matches!(a, 101 | 110) => session::resized(if a == 110 { b } else { 0 }),
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, a, b),
    }
    0
}

/// Make a lexer, which tells an editor what to colour. 0 if there is none.
unsafe fn lexer(name: &str) -> isize {
    if name.is_empty() {
        return 0;
    }
    let added = lang::named(name).and_then(|l| l.added.as_ref());
    let name = CString::new(name).unwrap_or_default();
    if let Some(new) = added {
        return plugin::guard(new.create, name.as_ptr() as usize, 0, 0).0;
    }
    let dll = std::env::current_exe().unwrap();
    let dll = LoadLibraryW(wide(&dll.with_file_name("Lexilla.dll")).as_ptr());
    let Some(f) = GetProcAddress(dll, c"CreateLexer".as_ptr().cast()) else {
        return 0;
    };
    let create: unsafe extern "system" fn(*const i8) -> isize = transmute(f);
    create(name.as_ptr())
}
struct Doc {
    h: HWND,
    path: Option<PathBuf>,
    stamp: Option<SystemTime>,
    /// Newest disk version that the user already declined to load.
    seen: Option<SystemTime>,
    enc: Encoding,
    changed: bool,
    page: Option<u64>,
    range: std::ops::Range<u64>,
    len: u64,
    lang: &'static lang::Lang,
    /// The language was picked from the menu, so keep it.
    picked: bool,
    tail: bool,
    /// Whether the loaded text is indented with spaces, when that is clear.
    spaced: Option<bool>,
    /// What to call a tab without a file.
    title: Option<String>,
}
impl Doc {
    fn view(h: HWND, lang: &'static lang::Lang) -> Self {
        Self {
            h,
            path: None,
            stamp: None,
            seen: None,
            enc: Encoding::Utf8,
            changed: false,
            page: None,
            range: 0..0,
            len: 0,
            lang,
            picked: false,
            tail: false,
            spaced: None,
            title: None,
        }
    }
    /// An empty editor for a test, and the turn to use it. The engine expects all of its
    /// windows on one thread, but every test has its own.
    #[cfg(test)]
    unsafe fn blank() -> (
        std::sync::LockResult<std::sync::MutexGuard<'static, ()>>,
        Self,
    ) {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let turn = TURN.lock();
        let dll = std::env::current_dir()
            .unwrap()
            .join("vendor/Scintilla.dll");
        assert!(!LoadLibraryW(wide(&dll).as_ptr()).is_null());
        let h = CreateWindowExW(
            0,
            w("Scintilla").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            800,
            600,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!h.is_null());
        let d = Self::view(h, lang::plain());
        d.s(2037, 65001, 0);
        (turn, d)
    }
    unsafe fn s(&self, m: u32, a: usize, b: isize) -> isize {
        send(self.h, m, a, b)
    }
    unsafe fn get(&self, m: u32) -> usize {
        self.s(m, 0, 0) as usize
    }
    unsafe fn dirty(&self) -> bool {
        self.changed || self.get(2159) != 0
    }
    unsafe fn name(&self) -> String {
        format!(
            "{}{}",
            if self.dirty() { "● " } else { "" },
            self.path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy())
                .or(self.title.as_deref().map(Into::into))
                .unwrap_or("new".into())
        )
    }
    /// What to fill in when saving as another file: the whole path, so the window opens
    /// in the same folder. Windows only takes short ones there.
    fn place(&self) -> Option<String> {
        let path = self.path.as_ref()?;
        let all = path.to_string_lossy();
        if all.encode_utf16().count() < 250 {
            return Some(all.into_owned());
        }
        Some(path.file_name()?.to_string_lossy().into_owned())
    }
    /// The name someone gave a tab without a file, as the name for one.
    fn given(&self) -> Option<String> {
        let name = self.title.as_ref().filter(|t| !numbered(t))?;
        let safe = |c| {
            if "\\/:*?\"<>|".contains(c) {
                '-'
            } else {
                c
            }
        };
        Some(name.chars().map(safe).collect())
    }
    /// Whether another tab can take the place of this one.
    unsafe fn spare(&self) -> bool {
        let named = self.title.as_ref().is_some_and(|t| !numbered(t));
        self.path.is_none() && !self.dirty() && !named
    }
    /// Apply display and typing preferences.
    unsafe fn setup(&self) {
        if markdown::sync(self) {
            return self.theme();
        }
        let p = prefs::get();
        let rich = markdown::on(self.h);
        for (m, a) in [
            (2268, (p.wrap || rich) as usize),
            (2021, p.blanks as _),
            (2356, p.ends as _),
            (2132, if p.guides && !rich { 3 } else { 0 }),
            (2036, p.tab as _),
            (2124, !self.spaced.unwrap_or(p.spaces) as _),
        ] {
            self.s(m, a, 0);
        }
        // Ctrl+X, Shift+Delete, Ctrl+C and Ctrl+Insert.
        for (key, m) in [
            (88 | 2 << 16, CUT),
            (308 | 1 << 16, CUT),
            (67 | 2 << 16, COPY),
            (309 | 2 << 16, COPY),
        ] {
            self.s(2070, key, m as _);
        }
        self.margin(&p);
        table::dress(self);
        compare::dress(self);
    }
    /// Fit the margins to the scale of the display.
    unsafe fn rescaled(&self) {
        let dpi = chrome::DPI.get() as usize;
        send(self.h, WM_DPICHANGED, dpi | dpi << 16, 0);
        for (i, n) in [(1, 14), (2, 13), (3, 3)] {
            if self.s(2243, i, 0) > 0 {
                self.s(2242, i, px(n) as _);
            }
        }
        self.theme();
    }
    unsafe fn margin(&self, p: &prefs::Prefs) {
        let n = if p.numbers {
            let digits = (self.get(2154).max(1).ilog10() as usize + 1).max(3);
            let label = CString::new("9".repeat(digits)).unwrap();
            self.s(2276, 33, label.as_ptr() as _) + px(16) as isize
        } else {
            0
        };
        if self.s(2243, 0, 0) != n {
            self.s(2242, 0, n);
        }
    }
    unsafe fn theme(&self) {
        let (dark, p) = UI.with(|u| {
            let u = u.borrow();
            (u.dark, u.prefs.clone())
        });
        let look = themes::look(dark);
        let color = |v| rgb(v) as isize;
        let error = color(lang::Role::Error.color(dark));
        chrome::theme(self.h, dark);
        let c = chrome::colors(dark);
        let font = CString::new(p.font.as_str()).unwrap_or_default();
        self.s(2056, 32, font.as_ptr() as _);
        self.s(2055, 32, p.size as _);
        // With a font like Cascadia Mono, the engine then needn't measure each text.
        self.s(2254, 32, 1);
        self.s(2051, 32, color(look.text));
        self.s(2052, 32, rgb(c.sheet) as _);
        self.get(2050);
        self.s(2055, 33, (p.size - 1) as _);
        self.s(2051, 33, color(look.numbers));
        self.s(2052, 33, rgb(c.sheet) as _);
        self.s(2051, 34, rgb(c.accent) as _);
        self.s(2052, 34, rgb(c.active) as _);
        self.s(2051, 35, error);
        self.s(2051, 37, rgb(c.line) as _);
        self.s(2051, tidy::WARN, error);
        self.s(2052, tidy::WARN, color(look.warn));
        self.s(2290, 1, rgb(c.sheet) as _);
        self.s(2291, 1, rgb(c.sheet) as _);
        self.s(2069, rgb(c.accent) as _, 0);
        self.s(2188, px(1).max(1) as _, 0);
        self.s(2068, 1, color(look.select));
        self.s(2096, 1, 0);
        self.s(2098, color(look.row) as _, 0);
        self.s(2525, px(1) as _, 0);
        self.s(2527, px(1) as _, 0);
        self.s(2611, 3, 0);
        self.s(2155, 0, px(6) as _);
        self.s(2084, 1, color(look.guides));
        // Suggestion list: text, background, selected text, selected background. The
        // last one is the selection while the popup has the caret.
        for (i, v) in [
            (0, c.ink),
            (1, c.rail),
            (2, c.ink),
            (3, c.active),
            (17, look.found),
        ] {
            self.s(2753, i, (rgb(v) | 0xff000000) as _);
        }
        // Boxes joined by lines, as in Notepad++.
        for (i, symbol) in [
            (25, 13),
            (26, 15),
            (27, 11),
            (28, 10),
            (29, 9),
            (30, 12),
            (31, 14),
        ] {
            self.s(2040, i, symbol);
            self.s(2041, i, rgb(c.sheet) as _);
            self.s(2042, i, color(look.folds));
        }
        self.s(2040, edit::BOOKMARK, 31);
        self.s(2041, edit::BOOKMARK, rgb(c.accent) as _);
        self.s(2042, edit::BOOKMARK, rgb(c.accent) as _);
        // Change history: restored, saved, edited, and restored to an edit.
        for (i, v) in [
            (21, 0x4a90c2),
            (22, 0x4fa56b),
            (23, 0xdc9a3c),
            (24, 0x8fa84a),
        ] {
            self.s(2040, i, 26);
            self.s(2041, i, rgb(v) as _);
            self.s(2042, i, rgb(v) as _);
        }
        let rich = markdown::theme(self, dark);
        for &(role, ids) in self.lang.styles.iter().filter(|_| !rich) {
            for &i in ids {
                self.s(2051, i, rgb(role.color(dark)) as _);
            }
        }
        if let Some(new) = &self.lang.added {
            // What is the same as in the basic style follows the theme.
            let basic = new.looks.iter().find(|l| l.style == 0);
            let (ink, back) = basic.map_or((None, None), |l| (l.ink, l.back));
            for l in new.looks.iter().filter(|l| l.style != 0) {
                if let Some(v) = l.ink.filter(|_| l.ink != ink) {
                    self.s(2051, l.style, rgb(v) as _);
                }
                if let Some(v) = l.back.filter(|_| l.back != back) {
                    self.s(2052, l.style, rgb(v) as _);
                }
                for (bit, message) in [(1, 2053), (2, 2054), (4, 2059)] {
                    self.s(message, l.style, (l.font & bit != 0) as _);
                }
            }
        }
        if self.lang.lexer == "markdown" && !rich {
            for i in [2, 3, 6, 7, 8, 9, 10, 11] {
                self.s(2053, i, 1);
            }
            for i in [4, 5] {
                self.s(2054, i, 1);
            }
        }
        edit::indicators(self, dark);
        self.setup();
    }
    unsafe fn syntax(&mut self) {
        let plain = self.page.is_some() || self.get(2006) > 8 * 1024 * 1024;
        let want = if plain {
            lang::plain()
        } else if self.picked {
            self.lang
        } else {
            lang::detect(self.path.as_deref())
        };
        if !eq(self.lang, want) {
            self.set_lang(want)
        }
    }
    unsafe fn set_lang(&mut self, lang: &'static lang::Lang) {
        self.lang = lang;
        self.lex()
    }
    /// Let the engine colour the text in its language.
    unsafe fn lex(&self) {
        markdown::forget(self.h);
        let lang = self.lang;
        let ptr = lexer(lang.lexer);
        self.s(4033, 0, ptr);
        self.get(2005);
        self.s(2242, 2, if ptr != 0 { px(13) as _ } else { 0 });
        if ptr == 0 {
            return;
        }
        for (k, v) in [
            (c"fold", c"1"),
            (c"fold.compact", c"0"),
            (c"fold.html", c"1"),
            (c"lexer.cpp.track.preprocessor", c"0"),
            (c"lexer.markdown.header.eolfill", c"1"),
        ] {
            self.s(4004, k.as_ptr() as _, v.as_ptr() as _);
        }
        self.s(2240, 2, 0);
        self.s(2244, 2, 0xfe000000u32 as _);
        self.s(2246, 2, 1);
        self.s(2663, 7, 0);
        for &(set, words) in lang.words {
            let words = CString::new(words).unwrap();
            self.s(4005, set, words.as_ptr() as _);
        }
        // Clearing the styles counts as styling the text, so ask for it again. Most
        // languages do that when their settings change, but Markdown doesn't.
        self.s(2032, 0, 0);
    }
    /// Mark edited lines beside the text, from the version on disk onwards.
    unsafe fn history(&self, on: bool) {
        let on = on && self.page.is_none() && self.get(2006) < 8 * 1024 * 1024;
        self.s(2780, if on { 3 } else { 0 }, 0);
        self.s(2242, 3, if on { px(3) as _ } else { 0 });
    }
    unsafe fn set_data(&mut self, d: Data) {
        session::replaced(self.h);
        self.page = d.page;
        self.range = d.range;
        self.enc = d.enc;
        self.len = d.len;
        self.stamp = Some(d.stamp);

        self.history(false);
        // Plain large documents need no per-byte syntax styling buffer.
        if d.bytes.len() > 8 * 1024 * 1024 && self.get(2379) & 1 == 0 {
            let doc = self.s(2375, d.bytes.len() + 1, 1);
            if doc != 0 {
                self.s(2358, 0, doc);
                self.s(2377, 0, doc);
                self.s(2037, 65001, 0);
                self.s(2036, 4, 0);
            }
        }
        self.s(2171, 0, 0);
        self.s(2012, 0, 0);
        self.get(2004);
        let b = d.bytes;
        let eol = match b.iter().position(|&x| x == 10 || x == 13) {
            Some(i) if b[i] == 10 => 2,
            Some(i) if b.get(i + 1) != Some(&10) => 1,
            _ => 0,
        };
        self.s(2031, eol, 0);
        self.s(2446, b.len() + 1, 0);
        self.s(2001, b.len(), b.as_ptr() as _);
        if self.get(2006) != b.len() {
            self.s(2171, 1, 0);
            self.page = Some(0);
            sheet::tell(
                self.h,
                Tone::Fail,
                "文件未完全加载",
                "已禁用保存，以保持原文件不变。",
            );
            return;
        }
        self.s(2025, 0, 0);
        self.s(2012, 1, 0);
        self.get(2175);
        self.get(2014);
        self.history(true);
        self.spaced = edit::indent_style(&self.slice(0, self.get(2006).min(65536)));
        self.s(2171, self.page.is_some() as _, 0);
        self.syntax();
        self.theme();
    }
}
struct App {
    h: HWND,
    docs: Vec<Doc>,
    i: usize,
    // Controls that not every window needs are made when they first show up.
    list: std::cell::OnceCell<HWND>,
    landing: std::cell::OnceCell<HWND>,
    prompt: prompt::Prompt,
    root: Option<PathBuf>,
    rx: Option<mpsc::Receiver<std::io::Result<Vec<Entry>>>>,
    panes: Option<(HWND, HWND)>,
    scanning: Option<find::Stop>,
    /// What the latest search in files couldn't read.
    missed: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    closed: Vec<(PathBuf, usize)>,
    map: HWND,
    map_look: (isize, &'static str, usize, i32),
    full: Option<(isize, RECT, bool)>,
    /// Two files being compared, and the overview beside them.
    compare: Option<compare::Pair>,
    strip: std::cell::OnceCell<HWND>,
    top: bool,
    looked: std::time::Instant,
    outline: outline::Outline,
    plan: Option<replace::Plan>,
    work: Option<mpsc::Receiver<replace::Report>>,
    /// Files that the last replace in files can put back.
    undo: Vec<replace::Change>,
}
impl App {
    fn d(&self) -> &Doc {
        &self.docs[self.i]
    }
    unsafe fn layout(&self) {
        let (w, h) = size(self.h);
        let map = self.map_shown();
        let wanted = prefs::get().outline;
        let (side, map, right) = UI.with(|u| {
            let mut u = u.borrow_mut();
            let side = chrome::visible_side(&u, w);
            // The function list only takes space that the editor can spare.
            let room = wanted && w - side > px(chrome::OUTLINE + 380);
            u.skin.outline = if room { px(chrome::OUTLINE) } else { 0 };
            let w = w - u.skin.outline;
            u.skin.split = self.panes.is_some();
            u.skin.map = if map && w - side > px(420) {
                px(104)
            } else {
                0
            };
            (side, u.skin.map, w)
        });
        let pair = self.comparing();
        let strip = if pair { px(compare::STRIP) } else { 0 };
        UI.with(|u| u.borrow_mut().skin.strip = strip);
        let top = px(chrome::TOP);
        let bottom = h - px(chrome::FOOT);
        if side > 0 {
            self.make_file_list();
        }
        let list = self.file_list();
        MoveWindow(
            list,
            px(6),
            top + px(2),
            (side - px(12)).max(1),
            (bottom - top - px(4)).max(1),
            1,
        );
        ShowWindow(list, if side > 0 { SW_SHOW } else { SW_HIDE });
        if right < w {
            self.make_symbol_list();
        }
        let list = self.symbol_list();
        MoveWindow(
            list,
            right + px(5),
            top + px(28),
            (w - right - px(9)).max(1),
            (bottom - top - px(32)).max(1),
            1,
        );
        let listed = right < w && UI.with(|u| u.borrow().skin.about.is_empty());
        ShowWindow(list, if listed { SW_SHOWNA } else { SW_HIDE });
        // The panels of plugins are around the text.
        let area = RECT {
            left: side,
            top,
            right,
            bottom,
        };
        let dock = dock::place(area);
        UI.with(|u| u.borrow_mut().skin.dock = dock);
        let (side, w) = (side + dock[0], right - dock[1]);
        let (top, bottom) = (top + dock[2], bottom - dock[3]);
        let y = top + px(if pair { compare::HEAD } else { 4 });
        let high = (bottom - y).max(1);
        let half = ((w - strip - side) / 2).max(1);
        let rest = (w - strip - side - half - 1).max(1);
        let places = [(side, y, half - 1, high), (side + half + 1, y, rest, high)];
        self.place_pair(pair.then_some(places), (w - strip, y, strip, high));
        if let Some((l, r)) = self.panes {
            if !pair {
                for (h, (x, y, n, high)) in [l, r].into_iter().zip(places) {
                    MoveWindow(h, x, y, n, high, 1);
                }
            }
            for h in [l, r] {
                ShowWindow(h, SW_SHOW);
                compare::shown(h);
            }
        } else {
            let gap = if map > 0 { map + px(1) } else { 0 };
            MoveWindow(self.d().h, side, y, (w - side - gap).max(1), high, 1);
            ShowWindow(self.d().h, SW_SHOW);
            compare::shown(self.d().h);
        }
        if !self.map.is_null() {
            MoveWindow(self.map, w - map, y, map.max(1), high, 1);
            ShowWindow(self.map, if map > 0 { SW_SHOW } else { SW_HIDE });
        }
        self.landing(true);
        plugin::follow(self, true);
        prompt::follow(self.h);
        InvalidateRect(self.h, null(), 0);
    }
    /// The display scale changed, so make everything the right size again.
    unsafe fn rescaled(&mut self, dpi: i32) {
        chrome::rescale(dpi);
        let font = UI.with(|u| u.borrow().font) as usize;
        for (list, row) in [(self.file_list(), FILE_ROW), (self.symbol_list(), 20)] {
            if !list.is_null() {
                send(list, WM_SETFONT, font, 0);
                send(list, LB_SETITEMHEIGHT, 0, px(row) as _);
            }
        }
        self.rescale_prompt(font);
        for d in &self.docs {
            d.rescaled()
        }
        if !self.map.is_null() {
            Doc::view(self.map, self.d().lang).rescaled();
            self.map_look = (0, "", 0, 0);
        }
        self.layout();
        self.refresh();
    }
    unsafe fn landing(&self, resize: bool) {
        let (width, height) = size(self.h);
        let side = UI.with(|v| chrome::visible_side(&v.borrow(), width));
        let (n, high) = chrome::intro_size();
        let (map, dock) = UI.with(|u| (u.borrow().skin.map, u.borrow().skin.dock));
        let (side, width) = (side + dock[0], width - dock[1]);
        let room = height - px(chrome::TOP + chrome::FOOT) - dock[2] - dock[3];
        let visible = self.docs.len() == 1
            && self.d().path.is_none()
            && self.d().get(2006) == 0
            && room > high + px(40)
            && width - side - map > n + px(120);
        if visible {
            let landing = *self.landing.get_or_init(|| chrome::intro(self.h));
            if resize || IsWindowVisible(landing) == 0 {
                self.d().s(2130, 0, 0);
                self.d().s(2280, 0, 0);
                SetWindowPos(
                    landing,
                    HWND_TOP,
                    side + (width - side - map - n) / 2,
                    px(chrome::TOP) + dock[2] + (room - high) * 2 / 5,
                    n,
                    high,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                InvalidateRect(landing, null(), 0);
            }
        } else if let Some(&landing) = self.landing.get() {
            if IsWindowVisible(landing) != 0 {
                ShowWindow(landing, SW_HIDE);
                self.d().s(2130, 1, 0);
                self.d().s(2280, 1, 0);
            }
        }
    }
    /// The list of files in the folder, or null when no folder was open yet.
    fn file_list(&self) -> HWND {
        self.list.get().copied().unwrap_or(null_mut())
    }
    fn symbol_list(&self) -> HWND {
        self.outline.list.get().copied().unwrap_or(null_mut())
    }
    unsafe fn make_file_list(&self) {
        self.list.get_or_init(|| {
            let count = UI.with(|u| u.borrow().rows.len());
            side_list(self.h, 50, FILE_ROW, count)
        });
    }
    unsafe fn make_symbol_list(&self) {
        self.outline.list.get_or_init(|| {
            let count = UI.with(|u| u.borrow().skin.symbols.len());
            side_list(self.h, 73, 20, count)
        });
    }
    /// Commands shown as switched on, and commands that cannot run right now.
    unsafe fn states(&self) -> (Vec<usize>, Vec<usize>) {
        let d = self.d();
        let p = prefs::get();
        let index = lang::place(d.lang);
        let table = table::kind(d.path.as_deref()).is_some();
        let on = [
            (13, p.wrap),
            (14, chrome::panel_open()),
            (24, p.blanks),
            (25, p.ends),
            (49, self.panes.is_some()),
            (51, features::recording()),
            (344, d.page.is_none() && d.get(2140) != 0),
            (370, self.top),
            (371, self.full.is_some()),
            (372, p.guides),
            (378, table && p.table),
            (395, markdown::on(d.h)),
            (373, p.numbers),
            (374, p.map),
            (500, p.outline),
            (514, self.comparing()),
            (518, compare::spaces()),
            (375, d.tail),
            (381, p.tab == 2),
            (382, p.tab == 4),
            (383, p.tab == 8),
            (384, d.get(2125) == 0),
            (385, p.indent),
            (386, p.complete),
            (387, p.close),
            (388, session::enabled()),
            #[cfg(not(feature = "offline"))]
            (399, p.updates),
            ([31, 33, 32][d.get(2030).min(2)], true),
            (
                match d.enc {
                    Encoding::Utf8 => 34,
                    Encoding::Bom => 35,
                    Encoding::Le => 36,
                    Encoding::Be => 37,
                    Encoding::Ansi | Encoding::Raw => 394,
                },
                d.enc != Encoding::Raw,
            ),
            (400 + index, true),
        ];
        let mut off = vec![];
        let mut unless = |ok: bool, ids: &[usize]| {
            if !ok {
                off.extend_from_slice(ids)
            }
        };
        unless(d.dirty(), &[4]);
        unless(table, &[378]);
        unless(markdown::fits(d), &[395]);
        unless(self.docs.iter().any(|d| d.dirty()), &[6]);
        unless(d.get(2174) != 0, &[2176]);
        unless(d.get(2016) != 0, &[2011]);
        let some = d.get(2006) != 0;
        unless(some, &[2178]);
        unless(some && d.get(2140) == 0, &[2177]);
        unless(d.path.is_some(), &[301, 308, 328, 329, 330, 349, 375]);
        unless(d.path.is_none(), &[prompt::RENAME]);
        unless(d.path.is_some() || self.root.is_some(), &[348]);
        unless(!self.closed.is_empty(), &[307]);
        unless(self.docs.len() > 1, &[304]);
        unless(!self.undo.is_empty(), &[508]);
        unless(d.page.is_some(), &[16, 17, 18, 39, 40, 45, 46]);
        unless(d.page.is_none(), &[344]);
        unless(features::recorded(), &[52, 53]);
        unless(self.comparing(), &[516, 517]);
        unless(d.path.is_some() && d.page.is_none() && d.dirty(), &[515]);
        let on = on.into_iter().filter(|v| v.1).map(|v| v.0);
        (on.chain(plugin::ticks()).collect(), off)
    }
    unsafe fn refresh(&mut self) {
        let d = self.d();
        // The editor says so when it waited for the clipboard in vain.
        if d.get(2383) == BUSY {
            d.s(2382, 0, 0);
            prefs::note("其他程序正在使用剪贴板，请重试。")
        }
        let pos = d.get(2008);
        let line = d.s(2166, pos, 0) + 1;
        let col = d.s(2129, pos, 0) + 1;
        self.landing(false);
        let bytes = d.get(2006);
        let lines = d.get(2154);
        let selected = d.get(2145).abs_diff(d.get(2143));
        let (on, off) = self.states();
        let status = format!(
            "{pos} {col} {bytes} {lines} {selected} {:?} {} {:?} {:?} {} {} {} {} {} {}",
            d.page,
            d.get(2140),
            on,
            off,
            d.enc.label(),
            d.get(2374),
            d.get(2187),
            self.i,
            d.len,
            d.get(2152),
        );
        let tabs: Vec<_> = self.docs.iter().map(|d| d.name()).collect();
        let (width, height) = size(self.h);
        let mut fresh = false;
        let changed = UI.with(|u| {
            let mut u = u.borrow_mut();
            if u.noted.is_some_and(|t| t.elapsed().as_secs() >= 6) {
                u.noted = None;
                u.skin.note.clear();
                u.status.clear();
            }
            let resized = u.tabs != tabs || u.skin.widths.len() != tabs.len();
            if resized {
                u.skin.widths = chrome::tab_widths(u.font, &tabs);
            }
            let first = chrome::first_tab(&u, &u.skin.widths, self.i, width);
            let changed = resized || u.active != self.i || first != u.first;
            if u.active != self.i {
                u.skin.said.clear();
            }
            if changed || u.status != status {
                fresh = true;
                let zoom = d.get(2374) as i32;
                let base = u.prefs.size;
                let page = d
                    .page
                    .map(|n| {
                        format!(
                            "{} {} / {}",
                            if d.get(2140) == 0 { "编辑" } else { "页" },
                            1 + n / PAGE,
                            d.len.div_ceil(PAGE)
                        )
                    })
                    .unwrap_or_default();
                let mut caret = format!("行 {}   列 {}", group(line as _), group(col as _));
                if selected > 0 {
                    let rows = d.s(2166, d.get(2145), 0) - d.s(2166, d.get(2143), 0) + 1;
                    caret += &format!("   选区 {} | {}", group(selected), group(rows as _));
                }
                u.skin.stats = vec![
                    match table::kind(d.path.as_deref()) {
                        Some(kind) if d.lang.lexer.is_empty() => kind.into(),
                        _ => d.lang.name.into(),
                    },
                    d.enc.label().into(),
                    ["CRLF", "CR", "LF"][d.get(2030).min(2)].into(),
                    format!("{} 字节   {}", group(bytes), plural(lines, "行")),
                    caret,
                    format!("{}%", ((base + zoom).max(2) * 100 + base / 2) / base),
                    page,
                    if d.get(2187) != 0 { "改写" } else { "插入" }.into(),
                ];
                for (part, text) in u.skin.said.clone() {
                    u.skin.stats[part] = text
                }
                u.skin.current = tabs[self.i].trim_start_matches("● ").to_owned();
                u.skin.paths = self
                    .docs
                    .iter()
                    .map(|d| {
                        d.path
                            .as_ref()
                            .map_or("尚未保存".into(), |p| p.display().to_string())
                    })
                    .collect();
                let dir = self
                    .root
                    .as_deref()
                    .or_else(|| d.path.as_ref().and_then(|p| p.parent()));
                u.skin.path = dir
                    .map(|p| {
                        let mut v: Vec<_> = p
                            .components()
                            .rev()
                            .filter(|c| !matches!(c, std::path::Component::RootDir))
                            .take(3)
                            .map(|p| p.as_os_str().to_string_lossy().into_owned())
                            .collect();
                        v.reverse();
                        v.join("\n")
                    })
                    .unwrap_or_default();
                u.active = self.i;
                u.tabs = tabs;
                u.first = first;
                u.lang = d.lang;
                let tools = u.skin.on != on || u.skin.off != off;
                u.skin.on = on;
                u.skin.off = off;
                u.status = status;
                let all = changed || u.paged || d.page.is_some() || u.skin.redraw;
                u.skin.redraw = false;
                u.paged = d.page.is_some();
                for (top, bottom, needed) in [
                    (0, height, all),
                    (0, px(chrome::STRIP), tools && !all),
                    (height - px(chrome::FOOT), height, !all),
                ] {
                    if needed {
                        let r = RECT {
                            left: 0,
                            top,
                            right: width,
                            bottom,
                        };
                        InvalidateRect(self.h, &r, 0);
                    }
                }
            }
            changed
        });
        if fresh {
            d.margin(&prefs::get());
            d.highlight(!self.searching_here());
            self.light_up();
            self.sync_map();
        }
        self.sync_outline();
        self.sync_compare();
        self.sync_prompt();
        let d = self.d();
        if changed {
            redraw(self.file_list());
            title(
                self.h,
                &format!(
                    "{}{} — SwiftPad",
                    if d.dirty() { "*" } else { "" },
                    d.path
                        .as_ref()
                        .map(|p| p.to_string_lossy())
                        .or(d.title.as_deref().map(Into::into))
                        .unwrap_or("new".into())
                ),
            );
        }
        plugin::watch(self);
    }
    /// Close one tab, asking about unsaved text. False means cancelled.
    unsafe fn close(&mut self, i: usize) -> bool {
        self.select(i);
        self.refresh();
        if !self.confirm() {
            return false;
        }
        self.stop_recording();
        let h = self.d().h;
        self.tell(plugin::CLOSING, h);
        let mut next = None;
        if let Some((l, r)) = self.compares(h) {
            // The other file of a comparison stays.
            next = Some(if l == h { r } else { l });
            if self.partner(next.unwrap()).is_some() {
                next = None;
            }
            self.end_compare(Some(h));
        }
        let i = self.docs.iter().position(|d| d.h == h).unwrap_or(i);
        session::forget(h);
        markdown::forget(h);
        self.panes = None;
        let d = self.docs.remove(i);
        if let Some(p) = &d.path {
            self.closed.push((p.clone(), d.get(2008)));
        }
        plugin::forget(h);
        DestroyWindow(h);
        plugin::note(plugin::CLOSED, h as usize);
        if self.docs.is_empty() {
            self.i = 0;
            self.open(None, false)
        } else {
            let next = self.docs.iter().position(|d| Some(d.h) == next);
            self.i = next.unwrap_or(i.min(self.docs.len() - 1));
            self.select(self.i)
        }
        true
    }
    unsafe fn close_many(&mut self, keep: Option<HWND>) {
        for h in self.docs.iter().map(|d| d.h).collect::<Vec<_>>() {
            if Some(h) == keep {
                continue;
            }
            let Some(i) = self.docs.iter().position(|d| d.h == h) else {
                continue;
            };
            if !self.close(i) {
                return;
            }
        }
        if let Some(i) = self.docs.iter().position(|d| Some(d.h) == keep) {
            self.select(i)
        }
    }
    /// Tell plugins about something that is about to happen to a tab. They may ask
    /// about it, or even change its text, before this comes back.
    unsafe fn tell(&mut self, code: u32, h: HWND) {
        std::hint::black_box(self as *mut App);
        plugin::note_now(code, h as usize);
    }
    /// Reload a tab from disk, perhaps after asking. False if nothing was done.
    unsafe fn load_again(&mut self, i: usize, ask: bool) -> bool {
        let d = &self.docs[i];
        let fine = !ask
            || !d.dirty()
            || sheet::confirm(
                self.h,
                Tone::Warn,
                "从磁盘重新加载？",
                "未保存的更改将会丢失。",
                "重新加载",
                "取消",
            );
        let done = fine && self.docs[i].path.is_some();
        if done {
            self.reload(i);
            self.refresh();
        }
        done
    }
    /// Show a tab in another language from now on.
    unsafe fn set_language(&mut self, i: usize, lang: &'static lang::Lang) {
        let d = &mut self.docs[i];
        if d.page.is_some() || d.get(2006) > 8 * 1024 * 1024 {
            prefs::note("超过 8 MiB 的文件不显示语法高亮");
        } else {
            d.picked = true;
            d.set_lang(lang);
            d.theme();
        }
    }
    /// Reload a tab in place, keeping the caret and scroll position.
    unsafe fn reload(&mut self, i: usize) {
        let d = &mut self.docs[i];
        let Some(path) = d.path.clone() else { return };
        let (caret, top) = (d.get(2008), d.get(2152));
        let end = d.tail;
        match d.read(&path, d.page.unwrap_or(0), d.page.is_none()) {
            Ok(()) => {
                d.changed = false;
                d.seen = None;
                if end {
                    d.s(2025, d.get(2006), 0);
                } else {
                    d.s(2025, caret.min(d.get(2006)), 0);
                    d.s(2613, top, 0);
                }
            }
            Err(e) => prefs::note(e.to_string()),
        }
    }
    /// Look for files changed by other programs.
    unsafe fn check_disk(&mut self, tails: bool) {
        for i in 0..self.docs.len() {
            let d = &self.docs[i];
            if tails && !d.tail {
                continue;
            }
            let (Some(path), Some(stamp)) = (d.path.clone(), d.stamp) else {
                continue;
            };
            let Ok(now) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
                continue;
            };
            if now == stamp || d.seen == Some(now) {
                continue;
            }
            if d.tail && !d.dirty() {
                self.reload(i);
                continue;
            }
            self.docs[i].seen = Some(now);
            self.select(i);
            self.refresh();
            let dirty = self.docs[i].dirty();
            let mut body = format!("{}\n\n重新加载即可查看新版本。", path.display());
            if dirty {
                body += " 未保存的更改将会丢失。"
            }
            if sheet::confirm(
                self.h,
                if dirty { Tone::Warn } else { Tone::Ask },
                "其他程序修改了此文件",
                &body,
                "重新加载",
                "保留我的版本",
            ) {
                self.reload(i)
            }
        }
    }
    unsafe fn save_copy(&self) {
        let d = self.d();
        if d.page.is_some() {
            return prefs::note("请先加载整个文件");
        }
        let name = d
            .place()
            .unwrap_or(d.name().trim_start_matches("● ").to_owned());
        let Some(p) = dialog(self.h, true, &name).into_iter().next() else {
            return;
        };
        if self.docs.iter().any(|d| d.path.as_ref() == Some(&p)) {
            self.taken(&p);
            return;
        }
        match d.text().and_then(|b| save(&p, b, d.enc)) {
            Ok(()) => prefs::note(format!("已保存副本到 {}", p.display())),
            Err(e) => sheet::tell(
                self.h,
                Tone::Fail,
                "无法保存副本",
                &format!("{}\n\n{e}", p.display()),
            ),
        }
    }
    unsafe fn taken(&self, p: &Path) {
        sheet::tell(
            self.h,
            Tone::Warn,
            "该文件已在另一个标签页中打开",
            &format!(
                "{}\n\n请先关闭它的标签页，或另选一个名称。",
                p.display()
            ),
        );
    }
    /// Commands added around the original editor core.
    unsafe fn extra(&mut self, id: usize, arg: isize) {
        let flip = |f: fn(&mut prefs::Prefs) -> &mut bool| {
            prefs::change(|p| {
                let v = f(p);
                *v = !*v
            })
        };
        match id {
            301 => {
                if self.d().path.is_some() {
                    self.load_again(self.i, true);
                }
            }
            302 => self.save_copy(),
            305 => self.join_npp(),
            303 => self.close_many(None),
            304 => self.close_many(Some(self.d().h)),
            307 => {
                if let Some((p, caret)) = self.closed.pop() {
                    self.open(Some(p.clone()), false);
                    if self.d().path.as_ref() == Some(&p) {
                        self.d().s(2025, caret, 0);
                    }
                }
            }
            308 | 348 | 349 => self.shell(id),
            346 => self.print(),
            350..=359 => {
                let p = UI.with(|u| u.borrow().skin.recents.get(id - 350).cloned());
                if let Some(p) = p {
                    if p.exists() {
                        self.open(Some(p), false)
                    } else {
                        prefs::note(format!("{} 已不存在", p.display()));
                        let mut v = UI.with(|u| u.borrow().skin.recents.clone());
                        v.remove(id - 350);
                        prefs::set_recent(v);
                    }
                }
            }
            360 => prefs::set_recent(vec![]),
            370 => self.on_top(),
            371 => self.full_screen(),
            372 => flip(|p| &mut p.guides),
            373 => flip(|p| &mut p.numbers),
            395 if !markdown::fits(self.d()) => {
                prefs::note("格式化显示仅适用于 Markdown 文件");
                return;
            }
            395 if self.comparing() => {
                prefs::note(match keys::now(514, "F8") {
                    k if k.is_empty() => "请先停止比较".into(),
                    k => format!("请先停止比较，按 {k}"),
                });
                return;
            }
            395 => {
                flip(|p| &mut p.markdown);
                prefs::note(if prefs::get().markdown {
                    "正在显示格式化文本"
                } else {
                    "正在显示 Markdown 源文"
                });
            }
            378 if table::kind(self.d().path.as_deref()).is_none() => {
                prefs::note("列对齐仅适用于 CSV 和 TSV 文件");
                return;
            }
            378 => {
                flip(|p| &mut p.table);
                prefs::note(if prefs::get().table {
                    "正在显示列对齐"
                } else {
                    "正在显示纯文本"
                });
            }
            374 => {
                flip(|p| &mut p.map);
                self.sync_map();
            }
            375 => {
                let d = &mut self.docs[self.i];
                d.tail = d.path.is_some() && !d.tail;
                if d.tail {
                    prefs::note("正在跟随此文件的变化");
                    self.reload(self.i)
                }
            }
            377 => self.select((self.i + self.docs.len() - 1) % self.docs.len()),
            380 => self.choose_font(),
            381..=383 => prefs::change(|p| p.tab = [2, 4, 8][id - 381]),
            384 | 38 => {
                let spaces = self.d().get(2125) != 0;
                prefs::change(|p| p.spaces = spaces);
                for d in &mut self.docs {
                    d.spaced = None
                }
            }
            385 => flip(|p| &mut p.indent),
            386 => flip(|p| &mut p.complete),
            387 => flip(|p| &mut p.close),
            379 => sheet::shortcuts(self.h),
            388 => {
                let on = !session::enabled();
                session::toggle(on);
                prefs::change(|p| p.remember = on);
                if on {
                    session::announce(self.h);
                    session::arm(self.h)
                }
                prefs::note(if on {
                    "标签页和未保存的文本存储在本机，未加密"
                } else {
                    "关闭 SwiftPad 后不保留任何内容"
                })
            }
            #[cfg(not(feature = "offline"))]
            398 => update::check(self),
            #[cfg(not(feature = "offline"))]
            399 => {
                flip(|p| &mut p.updates);
                prefs::note(if prefs::get().updates {
                    "SwiftPad 有新版本时会通知你"
                } else {
                    "SwiftPad 仅在你要求时检查更新"
                });
                update::arm(self.h)
            }
            389 => {
                let on = !shell::early();
                prefs::note(match shell::set_early(on) {
                    Ok(()) if on => "登录后首次启动会更快".into(),
                    Ok(()) => "SwiftPad 不再随 Windows 启动而预加载".into(),
                    Err(e) => format!("无法更改 Windows 设置：{e}"),
                })
            }
            510 => {
                if let Err(e) = std::env::current_exe()
                    .and_then(|exe| std::process::Command::new(exe).arg("--new").spawn())
                {
                    prefs::note(format!("无法打开新窗口：{e}"))
                }
            }
            390 | 391 => prefs::change(|p| {
                p.size = (p.size + if id == 390 { 1 } else { -1 }).clamp(6, 40);
            }),
            393 => {
                let d = self.d();
                d.s(2186, 1 - d.get(2187).min(1), 0);
            }
            400..=499 => {
                if let Some(l) = lang::get(id - 400) {
                    self.set_language(self.i, l)
                }
            }
            102 => {
                let (from, to) = (arg as usize & 0xffff, arg as usize >> 16);
                if from < self.docs.len() && to < self.docs.len() {
                    self.docs.swap(from, to);
                    if self.i == from {
                        self.i = to
                    } else if self.i == to {
                        self.i = from
                    }
                    let id = self.docs[to].h as usize;
                    plugin::note_from(plugin::ORDER, to, id);
                }
            }
            105 => {
                self.select(arg as usize);
                self.refresh();
                chrome::context(
                    self.h,
                    &[
                        (7, "关闭"),
                        (304, "关闭其他标签页"),
                        (303, "全部关闭"),
                        (0, ""),
                        (4, "保存"),
                        (5, "另存为…"),
                        (prompt::RENAME, "重命名…"),
                        (301, "从磁盘重新加载"),
                        (0, ""),
                        (328, "复制完整路径"),
                        (329, "复制文件名"),
                        (308, "在文件资源管理器中显示"),
                        (0, ""),
                        (514, "与…比较"),
                        (344, "只读"),
                    ],
                    None,
                );
            }
            106 => {
                let at = POINT {
                    x: arg as i16 as i32,
                    y: (arg >> 16) as i16 as i32,
                };
                // The keyboard menu key reports -1, so open beside the caret.
                let at = if arg as i32 == -1 {
                    let d = self.d();
                    let pos = d.get(2008) as isize;
                    let mut p = POINT {
                        x: d.s(2164, 0, pos) as i32,
                        y: d.s(2165, 0, pos) as i32 + px(18),
                    };
                    ClientToScreen(d.h, &mut p);
                    p
                } else {
                    at
                };
                chrome::context(
                    self.h,
                    &[
                        (2176, "撤销"),
                        (2011, "重做"),
                        (0, ""),
                        (2177, "剪切"),
                        (2178, "复制"),
                        (2179, "粘贴"),
                        (2013, "全选"),
                        (0, ""),
                        (336, "查找选中的词"),
                        (331, "标记所有匹配项"),
                        (325, "切换注释"),
                        (2341, "大写"),
                        (2340, "lowercase"),
                        (0, ""),
                        (22, "切换书签"),
                    ],
                    Some(at),
                );
            }
            107 => self.check_disk(false),
            108 => {
                let i = arg as usize;
                if i < self.docs.len() {
                    let current = self.d().h;
                    if self.close(i) {
                        if let Some(i) = self.docs.iter().position(|d| d.h == current) {
                            self.select(i)
                        }
                    }
                }
            }
            109 => {
                let d = self.d();
                let middle = d.s(2220, arg.max(0) as _, 0) - d.s(2370, 0, 0) / 2;
                d.s(2613, middle.max(0) as _, 0);
            }
            _ => {}
        }
        if matches!(id, 38 | 372..=374 | 378 | 381..=391 | 395) {
            self.apply()
        }
        if matches!(id, 380 | 390 | 391) {
            plugin::note(plugin::STYLES, self.d().h as usize)
        }
    }
    unsafe fn select(&mut self, i: usize) {
        if i >= self.docs.len() {
            return;
        }
        if i != self.i {
            self.stop_recording()
        }
        if self.compare.is_some() {
            // Other tabs show up alone, and the pair is back with either of its own.
            self.panes = self.compares(self.docs[i].h);
        } else if let Some((l, r)) = self.panes {
            let next = self.docs[i].h;
            if next != l && next != r {
                self.panes = Some(if self.d().h == l {
                    (next, r)
                } else {
                    (l, next)
                })
            }
        }
        for d in &self.docs {
            ShowWindow(d.h, SW_HIDE);
        }
        self.i = i;
        self.layout();
        SetFocus(self.d().h);
        self.refresh();
    }
    /// An empty editor that isn't a tab yet.
    unsafe fn blank(&self) -> Option<Doc> {
        let h = child(
            self.h,
            "Scintilla",
            "",
            WS_VSCROLL | WS_HSCROLL | WS_TABSTOP | WS_CLIPSIBLINGS,
            99,
        );
        if h.is_null() {
            return None;
        }
        chrome::see_through(h, self.h);
        let doc = Doc::view(h, lang::plain());
        for (m, a, b) in [
            (2037, 65001, 0),
            (2240, 0, 1),
            (2242, 1, px(14) as isize),
            (2246, 1, 1),
            (2244, 1, edit::BOOKMARKS),
            (2242, 2, 0),
            (2244, 3, 0x01e00000),
            (2563, 1, 0),
            (2565, 1, 0),
            (2274, 1, 0),
            (2516, 1, 0),
            (2371, 0, 0),
            (2210, 8, 0),
        ] {
            doc.s(m, a, b);
        }
        Some(doc)
    }
    /// Name a tab without a file, such as "new 1". It gets the name it had before if no
    /// other tab uses that now, or else the lowest free number.
    fn call(&self, d: &mut Doc, before: Option<String>) {
        if d.path.is_some() {
            return;
        }
        let free = |n: &String| {
            let mut all = self.docs.iter().filter(|d| d.path.is_none());
            !all.any(|d| d.title.as_ref() == Some(n))
        };
        d.title = before
            .filter(free)
            .or_else(|| (1..).map(|i| format!("新建 {i}")).find(free));
    }
    unsafe fn open(&mut self, p: Option<PathBuf>, full: bool) {
        if let Some(path) = &p {
            if path.is_dir() {
                self.folder(path.clone());
                return;
            }
            if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(path)) {
                self.select(i);
                return;
            }
        }
        let Some(mut doc) = self.blank() else {
            sheet::tell(
                self.h,
                Tone::Fail,
                "无法打开新标签页",
                "请关闭一些标签页或重启 SwiftPad 后再试。",
            );
            if self.docs.is_empty() {
                std::process::exit(1)
            }
            return;
        };
        let h = doc.h;
        doc.path = p;
        let file = doc.path.is_some();
        if let Some(path) = doc.path.clone() {
            plugin::note(plugin::LOADING, 0);
            match doc.read(&path, 0, full) {
                Ok(()) => prefs::add_recent(&path),
                Err(e) => {
                    DestroyWindow(h);
                    plugin::note(plugin::FAILED_TO_LOAD, h as usize);
                    sheet::tell(
                        self.h,
                        Tone::Fail,
                        "无法打开文件",
                        &format!("{}\n\n{e}", path.display()),
                    );
                    return;
                }
            }
        } else {
            doc.theme()
        }
        if self.docs.len() == 1 && self.d().spare() && doc.path.is_some() {
            let old = self.docs.pop().unwrap().h;
            plugin::forget(old);
            DestroyWindow(old);
            plugin::note(plugin::CLOSED, old as usize);
        }
        self.call(&mut doc, None);
        self.docs.push(doc);
        if file {
            plugin::note(plugin::OPENING, h as usize);
            plugin::note(plugin::OPENED, h as usize);
        }
        self.select(self.docs.len() - 1)
    }
    unsafe fn folder(&mut self, p: PathBuf) {
        self.folder_worker(p, None)
    }
    unsafe fn folder_worker(
        &mut self,
        p: PathBuf,
        early: Option<mpsc::Receiver<std::io::Result<Vec<Entry>>>>,
    ) {
        self.make_file_list();
        self.cancel_scan();
        self.rx = if early.is_some() {
            early
        } else {
            let (tx, rx) = mpsc::channel();
            let dir = p.clone();
            let hwnd = self.h as usize;
            std::thread::spawn(move || {
                if tx.send(folder(&dir)).is_ok() {
                    PostMessageW(hwnd as HWND, WM_APP + 2, 0, 0);
                }
            });
            Some(rx)
        };
        self.root = Some(p);
        UI.with(|u| {
            let mut u = u.borrow_mut();
            u.status.clear();
            u.skin.redraw = true
        });
        send(self.file_list(), LB_SETCOUNT, 0, 0);
        let side = chrome::panel_width();
        UI.with(|u| {
            let mut u = u.borrow_mut();
            u.entries.clear();
            u.rows.clear();
            u.side = side;
            u.folder = "正在加载…".into()
        });
        self.layout();
    }
    unsafe fn filter(&self) {
        let q = self.prompt.typed(0).to_lowercase();
        let count = UI.with(|u| {
            let mut u = u.borrow_mut();
            u.rows = u
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    q.is_empty()
                        || if q.is_ascii() && e.name.is_ascii() {
                            e.name
                                .as_bytes()
                                .windows(q.len())
                                .any(|s| s.eq_ignore_ascii_case(q.as_bytes()))
                        } else {
                            e.name.to_lowercase().contains(&q)
                        }
                })
                .map(|(i, _)| i)
                .collect();
            u.rows.len()
        });
        send(self.file_list(), LB_SETCOUNT, count, 0);
        if !q.is_empty() {
            send(self.file_list(), LB_SETCURSEL, 0, 0);
        }
        redraw(self.file_list());
    }
    /// Whether something needs regular updates without any input.
    fn watching(&self) -> bool {
        self.docs.iter().any(|d| d.tail) || UI.with(|u| u.borrow().noted.is_some())
    }
    unsafe fn tick(&mut self) {
        if self.looked.elapsed().as_millis() >= 450 {
            self.looked = std::time::Instant::now();
            self.check_disk(true);
        }
        self.arrivals();
        #[cfg(not(feature = "offline"))]
        update::finished(self);
        if let Some(Ok(res)) = self.rx.as_ref().map(mpsc::Receiver::try_recv) {
            self.rx = None;
            match res {
                Ok(v) => {
                    let n = v.len();
                    let name = self
                        .root
                        .as_ref()
                        .unwrap()
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    let mut found = None;
                    UI.with(|u| {
                        let mut u = u.borrow_mut();
                        u.folder = format!(
                            "{}   ·   {}",
                            name,
                            n - v.first().is_some_and(|e| e.name == "..   上级文件夹") as usize
                        );
                        if self.scanning.is_some() {
                            let files = v.iter().filter(|e| !e.line).count();
                            u.folder = match keys::now(43, "F5") {
                                k if k.is_empty() => plural(files, "个文件"),
                                k => format!("{}   ·   {k} 返回", plural(files, "个文件")),
                            };
                            found = Some((files, v.iter().map(|e| e.count).sum()));
                        }
                        u.entries = v;
                        u.rows = (0..n).collect();
                    });
                    send(self.file_list(), LB_SETCOUNT, n, 0);
                    if self.prompt.mode == prompt::FILTER {
                        self.filter()
                    }
                    if let Some((files, matches)) = found {
                        self.found(files, matches)
                    }
                    redraw(self.file_list());
                    InvalidateRect(self.h, null(), 0);
                    if self.plan.is_some() {
                        UpdateWindow(self.h);
                        self.confirm_replace();
                    }
                }
                Err(e) => {
                    self.plan = None;
                    UI.with(|u| u.borrow_mut().folder = "不可用".into());
                    sheet::tell(
                        self.h,
                        Tone::Fail,
                        "无法读取文件夹",
                        &e.to_string(),
                    );
                }
            }
        }
        self.finish_replace();
        self.refresh()
    }
    unsafe fn save(&mut self, as_new: bool) -> bool {
        if self.d().page.is_some() && (as_new || self.d().get(2140) != 0) {
            sheet::tell(
                self.h,
                Tone::Info,
                "本页为只读",
                "请通过「文件 > 大文件」编辑此页或加载整个文件。另存为需要加载整个文件。",
            );
            return false;
        }
        let Some(p) = self.d().path.clone().filter(|_| !as_new).or_else(|| {
            let d = self.d();
            let name = d.place().or_else(|| d.given()).unwrap_or_default();
            dialog(self.h, true, &name).into_iter().next()
        }) else {
            return false;
        };
        self.store(p)
    }
    /// Save the current tab to this file, which becomes its own.
    unsafe fn store(&mut self, p: PathBuf) -> bool {
        if self
            .docs
            .iter()
            .enumerate()
            .any(|(i, d)| i != self.i && d.path.as_ref() == Some(&p))
        {
            self.taken(&p);
            return false;
        }
        let d = &mut self.docs[self.i];
        if d.path.as_ref() == Some(&p)
            && std::fs::metadata(&p).and_then(|m| m.modified()).ok() != d.stamp
            && !sheet::confirm(
                self.h,
                Tone::Warn,
                "替换较新的版本？",
                &format!(
                    "{}\n\n你打开此文件后，另一个程序修改了它。保存将覆盖这些更改。",
                    p.display()
                ),
                "替换",
                "取消",
            )
        {
            return false;
        }
        let there = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
        if d.path.as_ref() == Some(&p) && !d.dirty() && there.is_some() && there == d.stamp {
            // The file already has this text.
            return true;
        }
        let h = d.h;
        self.tell(plugin::SAVING, h);
        let d = &mut self.docs[self.i];
        if let Err(e) = d.write_file(&p) {
            sheet::tell(
                self.h,
                Tone::Fail,
                "无法保存文件",
                &format!("{}\n\n{e}", p.display()),
            );
            return false;
        }
        if let Some(off) = d.page {
            match load(&p, off, false) {
                Ok(data) => {
                    d.set_data(data);
                    plugin::note(plugin::SAVED, h as usize);
                    return true;
                }
                Err(e) => {
                    sheet::tell(
                        self.h,
                        Tone::Fail,
                        "已保存，但无法再次显示该页",
                        &e.to_string(),
                    );
                    return false;
                }
            }
        }
        d.stamp = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
        prefs::add_recent(&p);
        d.path = Some(p);
        d.changed = false;
        d.seen = None;
        d.get(2014);
        d.syntax();
        d.theme();
        plugin::note(plugin::SAVED, h as usize);
        true
    }
    unsafe fn confirm(&mut self) -> bool {
        if !self.d().dirty() {
            return true;
        }
        let name = self.d().name();
        match sheet::choose(
            self.h,
            Tone::Ask,
            &format!("是否保存对 {} 的更改？", name.trim_start_matches("● ")),
            "如果不保存，你的更改将丢失。",
            &[(IDYES, "保存"), (IDNO, "不保存"), (IDCANCEL, "取消")],
            IDYES,
        ) {
            IDYES => self.save(false),
            IDNO => true,
            _ => false,
        }
    }

    unsafe fn command(&mut self, id: usize, arg: isize) {
        // Files are being rewritten, so stay open until that is done.
        if id == 8 && self.work.is_some() {
            prefs::note("仍在替换文件中的文本，请稍后再试。");
            return;
        }
        if self.prompt_command(id, arg) {
            return self.refresh();
        }
        let d = self.d();
        match id {
            120..=122 => {
                let dir = self
                    .root
                    .as_deref()
                    .or_else(|| self.d().path.as_ref().and_then(|p| p.parent()));
                if let Some(path) = dir.and_then(|p| p.ancestors().nth(id - 120)) {
                    self.folder(path.to_owned());
                }
            }
            1 => self.open(None, false),
            2 => {
                for p in dialog(self.h, false, "") {
                    self.open(Some(p), false)
                }
            }
            3 => {
                if let Some(p) = sheet::folder(self.h) {
                    self.folder(p)
                }
            }
            4 | 5 => {
                self.save(id == 5);
            }
            6 | 8 => {
                if id == 8 {
                    self.tell(plugin::LEAVING, null_mut());
                }
                if id == 8 && session::keeps() {
                    match self.remember(true) {
                        Ok(()) => {
                            std::hint::black_box(self as *mut App);
                            plugin::end();
                            DestroyWindow(self.h);
                            return;
                        }
                        Err(e) => sheet::tell(
                            self.h,
                            Tone::Warn,
                            "无法保存未保存的文本",
                            &format!("请在关闭 SwiftPad 前保存。\n\n{e}"),
                        ),
                    }
                }
                let prev = self.i;
                for i in 0..self.docs.len() {
                    if self.docs[i].dirty() {
                        self.select(i);
                        if !(if id == 6 {
                            self.save(false)
                        } else {
                            self.confirm()
                        }) {
                            if id == 8 {
                                self.tell(plugin::STAYING, null_mut());
                            }
                            return;
                        }
                    }
                }
                if id == 8 {
                    self.discard();
                    std::hint::black_box(self as *mut App);
                    plugin::end();
                    DestroyWindow(self.h);
                    return;
                }
                self.select(prev)
            }
            7 => {
                self.close(self.i);
            }
            9 => self.select((self.i + 1) % self.docs.len()),
            // A closed panel stays closed.
            43 => {
                if let Some(p) = self.root.clone().filter(|_| chrome::panel_open()) {
                    self.folder(p)
                }
            }
            49 => self.split(),
            51..=53 => self.macro_action(id),
            54 | 55 => self.session(id == 55),
            // Folded lines would push the two sides apart.
            58 | 59 if self.comparing() => {}
            58 | 59 => {
                d.s(2662, (id == 59) as _, 0);
            }
            103 => {
                if let Some((l, r)) = self.panes {
                    let h = arg as HWND;
                    if (h == l || h == r) && GetFocus() == h && h != d.h {
                        self.stop_recording();
                        if let Some(i) = self.docs.iter().position(|d| d.h == h) {
                            self.i = i;
                        }
                    }
                }
            }
            13 | 24 | 25 => {
                prefs::change(|p| {
                    let v = match id {
                        13 => &mut p.wrap,
                        24 => &mut p.blanks,
                        _ => &mut p.ends,
                    };
                    *v = !*v
                });
                self.apply();
            }
            14 => {
                if self.root.is_none() {
                    if let Some(p) = d.path.as_ref().and_then(|p| p.parent()) {
                        self.folder(p.into())
                    } else {
                        self.command(3, 0)
                    }
                } else {
                    let open = !chrome::panel_open();
                    let side = if open { chrome::panel_width() } else { 0 };
                    if !open && self.prompt.mode == prompt::FILTER {
                        self.close_prompt()
                    }
                    // The hidden list would keep the keyboard.
                    if !open && GetFocus() == self.file_list() {
                        SetFocus(self.d().h);
                    }
                    UI.with(|u| u.borrow_mut().side = side);
                    self.layout()
                }
            }
            15 | themes::FIRST.. if id == 15 || id - themes::FIRST < themes::THEMES.len() => {
                let dark = themes::choose(match id {
                    15 => themes::other(),
                    id => id - themes::FIRST,
                });
                UI.with(|u| u.borrow_mut().dark = dark);
                chrome::menu_theme(dark);
                for list in [self.file_list(), self.symbol_list()] {
                    if !list.is_null() {
                        chrome::theme(list, dark);
                    }
                }
                redraw(self.symbol_list());
                redraw(self.landing.get().copied().unwrap_or(null_mut()));
                for d in &self.docs {
                    d.theme()
                }
                InvalidateRect(self.h, null(), 1);
                redraw(self.file_list());
                prompt::frame();
                redraw(prompt::window());
                if plugin::on() {
                    dock::recolor();
                    plugin::note(plugin::DARK, 0);
                    plugin::note(plugin::STYLES, self.d().h as usize);
                }
            }
            45 => {
                if d.page.is_some() {
                    if matches!(d.enc, Encoding::Utf8 | Encoding::Bom) && d.range.end > 0 {
                        d.s(2171, 0, 0);
                        SetFocus(d.h);
                    } else {
                        sheet::tell(
                            self.h,
                            Tone::Info,
                            "无法编辑此页",
                            "逐页编辑仅支持 UTF-8 文本。",
                        );
                    }
                }
            }
            16..=18 | 39 | 40 | 47 => {
                if let Some(off) = d.page {
                    if d.dirty() {
                        sheet::tell(
                            self.h,
                            Tone::Info,
                            "本页有未保存的编辑",
                            "转到其他页之前，请保存或撤销这些编辑。",
                        );
                        return;
                    }
                    let offset = match id {
                        47 => (arg.max(1) as u64 - 1).min((d.len - 1) / PAGE) * PAGE,
                        16 => off.saturating_sub(PAGE),
                        17 => off + PAGE,
                        40 => d.len - 1,
                        _ => 0,
                    };
                    if id == 18
                        && !sheet::confirm(
                            self.h,
                            Tone::Ask,
                            &format!("加载全部 {} MiB？", group((d.len / PAGE) as usize)),
                            "之后即可编辑整个文件。它占用的内存可能是文件大小的数倍。",
                            "加载文件",
                            "取消",
                        )
                    {
                        return;
                    }
                    let path = d.path.clone().unwrap();
                    match self.docs[self.i].read(&path, offset, id == 18) {
                        Ok(()) => {}
                        Err(e) => sheet::tell(
                            self.h,
                            Tone::Fail,
                            "无法读取文件",
                            &e.to_string(),
                        ),
                    }
                }
            }
            22 | 23 => {
                let line = d.s(2166, d.get(2008), 0) as usize;
                if id == 22 {
                    d.s(
                        if d.s(2046, line, 0) & edit::BOOKMARKS == 0 {
                            2043
                        } else {
                            2044
                        },
                        line,
                        edit::BOOKMARK as _,
                    );
                } else {
                    let mut l = d.s(2047, line + 1, edit::BOOKMARKS);
                    if l < 0 {
                        l = d.s(2047, 0, edit::BOOKMARKS)
                    }
                    if l >= 0 {
                        d.s(2024, l as _, 0);
                    }
                }
            }
            26 | 27 | 310..=344 | 347 => self.edit_command(id),
            2340 | 2341 if d.change_case(id == 2341) => {}
            28 => {
                d.get(2373);
            }
            31..=33 => {
                let v = [0, 2, 1][id - 31];
                d.line_ends(v);
                d.s(2031, v, 0);
            }
            34..=37 => {
                if d.page.is_none() {
                    let doc = &mut self.docs[self.i];
                    doc.enc = [Encoding::Utf8, Encoding::Bom, Encoding::Le, Encoding::Be][id - 34];
                    doc.changed = true;
                }
            }
            396 | 397 => markdown::toggle(self.d(), id == 396),
            394 => {
                if d.page.is_none() {
                    let doc = &mut self.docs[self.i];
                    doc.enc = Encoding::Ansi;
                    doc.changed = true;
                }
            }
            500 => {
                prefs::change(|p| p.outline = !p.outline);
                self.layout()
            }
            501 => self.jump_symbol(),
            508 => self.undo_replace(),
            509 => shell::ask(self.h),
            514..=539 => self.compare_command(id),
            511 => self.tidy(tidy::Job::Tidy),
            512 => self.tidy(tidy::Job::Shrink),
            513 => self.tidy(tidy::Job::Check),
            #[cfg(not(feature = "offline"))]
            113 => update::accept(self),
            #[cfg(not(feature = "offline"))]
            112 => {
                update::restart(true);
                // Compare what is stored with the text in every tab once more.
                session::unsure();
                if !session::keeps() && session::carry(self) {
                    self.tell(plugin::LEAVING, null_mut());
                    plugin::end();
                    DestroyWindow(self.h);
                    return;
                }
                self.command(8, 0);
                // Someone may want to save first and keep the window open.
                update::restart(IsWindow(self.h) == 0);
            }
            110 => self.rescaled((arg as i32).clamp(96, 960)),
            38 | 102 | 105..=109 | 301..=308 | 346..=393 | 395 | 398..=499 => self.extra(id, arg),
            41 => {
                sheet::about(self.h);
            }
            50 => {
                let i = send(self.file_list(), LB_GETCURSEL, 0, 0) as usize;
                let p = UI.with(|u| {
                    let u = u.borrow();
                    let &j = u.rows.get(i)?;
                    let hit = u.entries.get(j)?.hit();
                    // A line belongs to the last file above it.
                    let e = u.entries[..=j].iter().rfind(|e| !e.line)?;
                    let p = if e.path.as_os_str().is_empty() {
                        self.root.as_ref()?.join(&e.name)
                    } else {
                        e.path.clone()
                    };
                    Some((p, hit))
                });
                if let Some((p, hit)) = p {
                    if self.prompt.mode == prompt::FILTER {
                        self.close_prompt();
                    }
                    self.open(Some(p.clone()), false);
                    if let Some(hit) = hit {
                        self.reveal(&p, hit)
                    }
                }
            }
            100 => self.select(arg as usize - 1),
            101 => self.layout(),
            2177 => {
                d.get(CUT);
            }
            2178 => {
                d.get(COPY);
            }
            2000..=3000 => {
                d.get(id as _);
            }
            _ => {}
        }
        self.refresh();
    }
    /// Use the keys that someone chose. None leaves them to the usual shortcuts.
    unsafe fn chosen(&self, keys: keys::Keys, usual: usize, held: bool) -> Option<bool> {
        let focus = GetFocus();
        let d = self.d();
        let editing = focus == d.h;
        let field = self.prompt.mode != 0 && self.prompt.holds(focus);
        // These keys change the text in a field.
        if field && keys[..2] == [1, 0] && b"ACVXYZ\x08\x23\x24\x25\x27\x2e".contains(&keys[3]) {
            return None;
        }
        match keys::find(keys, usual, editing) {
            keys::Act::Usual => None,
            keys::Act::Nothing => Some(true),
            keys::Act::Run(id) => {
                let esc = keys == [0, 0, 0, 27];
                // A list of suggestions, a hint and more than one caret go away first.
                let busy = d.get(2102) != 0 || d.get(2202) != 0 || d.get(2570) > 1;
                if esc && editing && busy {
                    return Some(false);
                }
                // Holding the key down must not close one tab after the other.
                let once = esc || matches!(id, 7 | 8 | 303);
                let works = !matches!(id, 396 | 397) || markdown::on(d.h);
                if works && !(once && held) {
                    PostMessageW(self.h, CMD, id, 0);
                }
                Some(true)
            }
        }
    }
    /// Handle a key. `held` means it repeats because it stays down.
    unsafe fn key(&mut self, k: usize, held: bool) -> bool {
        let ctrl = GetKeyState(17) < 0;
        let shift = GetKeyState(16) < 0;
        let alt = GetKeyState(18) < 0;
        // AltGr reports as Ctrl+Alt and types characters on many layouts.
        let keys = [ctrl as u8, alt as u8, shift as u8, k as u8];
        if ctrl && alt {
            return GetKeyState(0xa5) >= 0 && self.chosen(keys, 0, held).unwrap_or(false);
        }
        let focus = GetFocus();
        let editing = focus == self.d().h;
        if let Some(cmd) = self.prompt_key(k, ctrl, shift, alt) {
            if cmd != 0 {
                self.command(cmd, 0)
            }
            return true;
        }
        // Esc has other things to do first.
        let busy = k == 27 && self.prompt.mode != 0;
        let shown = k == 27 && !ctrl && !alt && editing && self.d().excuse() != (0, 0);
        if shown {
            return true;
        }
        let cmd = if ctrl {
            match k {
                84 if shift => 307,
                87 if shift => 303,
                9 if shift => 377,
                114 => 336 + shift as usize,
                187 | 107 => 2333,
                189 | 109 => 2334,
                48 | 96 => 28,
                66 | 73 if editing && !shift && markdown::on(self.d().h) => {
                    if k == 66 {
                        396
                    } else {
                        397
                    }
                }
                66 if editing => 334,
                32 if editing => 347,
                68 if editing && shift => 338,
                74 if editing && shift => 511,
                74 if editing && self.d().page.is_none() => 318,
                76 if editing && shift => 2338,
                81 if editing => 325 + shift as usize,
                85 if editing => 2340 + shift as usize,
                38 if editing && shift => 2620,
                40 if editing && shift => 2621,
                78 if shift => 510,
                78 => 1,
                79 => {
                    if shift {
                        3
                    } else {
                        2
                    }
                }
                83 => {
                    if shift {
                        5
                    } else {
                        4
                    }
                }
                87 => 7,
                9 => 9,
                74 => 46,
                70 if shift => 48,
                72 if shift => 505,
                82 if shift => 51,
                80 if shift => 52,
                70 => 10,
                80 => 42,
                72 => 11,
                71 => 12,
                113 => 22,
                68 => 2469,
                _ => 0,
            }
        } else if alt {
            match k {
                _ if keys::MENU_KEYS.contains(&(k as u8)) => {
                    let i = keys::MENU_KEYS.iter().position(|&v| v as usize == k);
                    800 + i.unwrap_or(0)
                }
                67 => 502,
                37 if self.d().page.is_some() => 16,
                39 if self.d().page.is_some() => 17,
                _ => 0,
            }
        } else {
            match k {
                113 if shift => 324,
                113 => 23,
                120 if markdown::fits(self.d()) => 395,
                120 => 378,
                122 => 371,
                121 => 800,
                116 => 43,
                118 => 516 + shift as usize,
                119 => 514,
                117 => 49,
                114 => {
                    if shift {
                        21
                    } else {
                        20
                    }
                }
                27 if self.prompt.mode != 0 => 67,
                13 if !focus.is_null() && focus == self.file_list() => 50,
                _ => 0,
            }
        };
        if !busy {
            if let Some(done) = self.chosen(keys, cmd, held) {
                return done;
            }
        }
        if (800..800 + chrome::MENUS.len()).contains(&cmd) {
            chrome::popup(self.h, cmd);
            true
        } else if cmd != 0 {
            self.command(cmd, 0);
            true
        } else {
            false
        }
    }
}
#[cfg(feature = "setup")]
fn main() {
    std::process::exit(unsafe { install::setup() })
}
#[cfg(not(feature = "setup"))]
fn main() {
    unsafe {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let mut paths = args.into_iter().peekable();
        if let Some(on) = paths.peek().and_then(|p| match p.to_str() {
            Some("--register") => Some(true),
            Some("--unregister") => Some(false),
            _ => None,
        }) {
            std::process::exit(shell::register(on).is_err() as i32)
        }
        if paths.peek().is_some_and(|p| p == shell::WARM) {
            return shell::warm();
        }
        if paths.peek().is_some_and(|p| p == "--uninstall") {
            std::process::exit(install::uninstall(paths.any(|p| p == "--quiet")))
        }
        let prefs = prefs::Prefs::load();
        keys::load();
        let separate = paths.peek().is_some_and(|p| p == "--new");
        if separate {
            paths.next();
        }
        let files: Vec<String> = paths
            .clone()
            .map(|p| {
                if p == "--full" {
                    return "--full".into();
                }
                let path = std::path::absolute(&p).unwrap_or_else(|_| p.into());
                path.to_string_lossy().into_owned()
            })
            .collect();
        #[cfg(not(feature = "offline"))]
        let resumed = files.is_empty() && !separate && session::resume();
        #[cfg(feature = "offline")]
        let resumed = false;
        if !resumed && prefs.remember && session::start(&files, separate) {
            return;
        }
        let early = paths
            .peek()
            .and_then(|p| std::path::absolute(p).ok())
            .filter(|p| p.is_dir())
            .map(|dir| {
                paths.next();
                let (tx, rx) = mpsc::channel();
                let p = dir.clone();
                let hwnd = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
                let notify = hwnd.clone();
                std::thread::spawn(move || {
                    if tx.send(folder(&p)).is_ok() {
                        let h = notify.load(std::sync::atomic::Ordering::SeqCst);
                        if h != 0 {
                            PostMessageW(h as _, WM_APP + 2, 0, 0);
                        }
                    }
                });
                (dir, rx, hwnd)
            });
        // Sharp on every monitor. Windows before 2017 only knows one scale for all.
        if late::SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
            SetProcessDPIAware();
        }
        chrome::init(GetDpiForSystem() as i32);

        if LoadLibraryW(
            wide(
                &std::env::current_exe()
                    .unwrap()
                    .with_file_name("Scintilla.dll"),
            )
            .as_ptr(),
        )
        .is_null()
        {
            sheet::tell(
                null_mut(),
                Tone::Fail,
                "SwiftPad 无法启动",
                "缺少 Scintilla.dll。请解压整个 ZIP 文件并保持所有文件在一起。",
            );
            return;
        }
        let class = w("SwiftPadWindow");
        let mut wc: WNDCLASSW = zeroed();
        wc.style = CS_DBLCLKS;
        wc.lpszClassName = class.as_ptr();
        wc.hInstance = GetModuleHandleW(null());
        wc.lpfnWndProc = Some(proc);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hIcon = chrome::icon(32);
        UI.with(|u| u.borrow_mut().prefs = prefs);
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            w("SwiftPad").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            px(1150).min(GetSystemMetrics(SM_CXSCREEN)),
            px(760).min(GetSystemMetrics(SM_CYSCREEN) - 60),
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        let dpi = GetDpiForWindow(h) as i32;
        if dpi != 0 && dpi != chrome::DPI.get() {
            // It opened on a monitor with another scale than the main one.
            chrome::rescale(dpi);
            let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(h, null_mut(), 0, 0, px(1150), px(760), flags);
        }
        prefs::show_recent(prefs::load_recent());
        SetWindowPos(
            h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        // The same as DragAcceptFiles, without loading the Windows shell for it.
        SetWindowLongPtrW(
            h,
            GWL_EXSTYLE,
            GetWindowLongPtrW(h, GWL_EXSTYLE) | WS_EX_ACCEPTFILES as isize,
        );
        let app = Box::into_raw(Box::new(App {
            h,
            docs: vec![],
            i: 0,
            list: Default::default(),
            landing: Default::default(),
            prompt: prompt::Prompt::new(),
            root: None,
            rx: None,
            panes: None,
            scanning: None,
            missed: Default::default(),
            closed: vec![],
            map: null_mut(),
            map_look: (0, "", 0, 0),
            full: None,
            compare: None,
            strip: Default::default(),
            top: false,
            looked: std::time::Instant::now(),
            outline: Default::default(),
            plan: None,
            work: None,
            undo: vec![],
        }));
        let a = &mut *app;
        session::attach(app);

        replace::tidy();
        session::announce(h);
        let zoomed = session::place(h);
        a.reopen();
        let mut files = files;
        if let Some((dir, rx, hwnd)) = early {
            files.remove(0);
            if a.docs.is_empty() {
                a.open(None, false);
            }
            a.folder_worker(dir, Some(rx));
            hwnd.store(h as usize, std::sync::atomic::Ordering::SeqCst);
            a.tick();
        }
        a.launch(files);
        if a.docs.is_empty() {
            a.open(None, false)
        }
        ShowWindow(h, if zoomed { SW_SHOWMAXIMIZED } else { SW_SHOW });
        UpdateWindow(h);
        SetFocus(a.d().h);
        SetTimer(h, 1, 65, None);
        #[cfg(not(feature = "offline"))]
        update::arm(h);
        if plugin::any() {
            PostMessageW(h, CMD, plugin::START, 0);
        }
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !matches!(msg.message, WM_TIMER | WM_PAINT | BLINK) {
                stir(h)
            }
            #[cfg(not(feature = "offline"))]
            if matches!(msg.message, WM_KEYFIRST..=WM_KEYLAST) {
                update::typed()
            }
            if matches!(msg.message, WM_KEYFIRST..=WM_KEYLAST | WM_LBUTTONDOWN..=WM_MOUSELAST) {
                blink(h)
            }
            if plugin::handled(&msg) {
                continue;
            }
            // Plugins use the app as well, so take it only for a moment each time.
            let with = |f: &mut dyn FnMut(&mut App)| plugin::with(f);
            match msg.message {
                #[cfg(not(feature = "offline"))]
                WM_TIMER if msg.wParam == update::WAIT && msg.hwnd == h => {
                    with(&mut |a| update::restart_soon(a));
                }
                CMD if plugin::owns(msg.wParam) => plugin::run(h, msg.wParam),
                CMD => {
                    with(&mut |a| a.command(msg.wParam, msg.lParam));
                }
                m if (m == WM_TIMER && msg.wParam == 1 || m == WM_APP + 2) && msg.hwnd == h => {
                    with(&mut |a| a.tick());
                    if msg.message == WM_TIMER {
                        with(&mut |a| settle(h, a.watching()));
                    }
                }
                WM_TIMER if msg.wParam == session::TIMER && msg.hwnd == h => {
                    with(&mut |a| a.remember_soon());
                    if PACE.get() == 0 {
                        lend_soon(h);
                    }
                }
                WM_TIMER if msg.wParam == prompt::TIMER && msg.hwnd == h => {
                    with(&mut |a| a.count_on());
                }
                WM_TIMER if msg.wParam == LEND && msg.hwnd == h => lend(h),
                WM_TIMER if msg.wParam == REST && msg.hwnd == h => rest(h),
                WM_KEYDOWN | WM_SYSKEYDOWN if plugin::key(h, &msg) => {}
                WM_KEYDOWN | WM_SYSKEYDOWN
                    if plugin::with(|a| a.key(msg.wParam, msg.lParam & 1 << 30 != 0))
                        == Some(true) => {}
                WM_DROPFILES => {
                    let drop = msg.wParam as HDROP;
                    for i in 0..late::DragQueryFileW(drop, u32::MAX, null_mut(), 0) {
                        let mut b = vec![0u16; 32768];
                        late::DragQueryFileW(drop, i, b.as_mut_ptr(), 32768);
                        with(&mut |a| a.open(Some(frombuf(&b)), false));
                    }
                    late::DragFinish(drop);
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        plugin::unload();
        prompt::stored();
        #[cfg(not(feature = "offline"))]
        update::start_again()
    }
}
