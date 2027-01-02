//! Folders in the folder panel that show what is in them, below their own row.
use super::*;

/// Show or hide what is in the folder of a row.
pub const TOGGLE: usize = 732;
/// How much further to the right each folder inside another one is.
pub const STEP: i32 = 14;
/// The width of the arrow, which every row leaves room for.
pub const ARROW: i32 = 14;
/// Rows deeper than this don't move any further.
const DEEP: u16 = 12;
type News = (PathBuf, std::io::Result<Vec<Entry>>);

pub struct Tree {
    /// The open folders. They stay open when the panel is read again.
    open: Vec<PathBuf>,
    send: mpsc::Sender<News>,
    news: mpsc::Receiver<News>,
}
impl Default for Tree {
    fn default() -> Self {
        let (send, news) = mpsc::channel();
        Self {
            open: vec![],
            send,
            news,
        }
    }
}
/// How far to the right a row starts.
pub fn indent(e: &Entry) -> i32 {
    px(STEP * e.level.min(DEEP) as i32)
}
/// Whether a row has an arrow. The first one leads to the folder above.
pub fn has_arrow(e: &Entry) -> bool {
    e.dir && !e.line && e.name != PARENT
}
/// The file or folder of a row. Rows right in the folder only have a name.
pub fn path(root: &Path, e: &Entry) -> PathBuf {
    if e.path.as_os_str().is_empty() {
        root.join(&e.name)
    } else {
        e.path.clone()
    }
}
/// The rows after this one that are inside its folder.
fn inside(all: &[Entry], at: usize) -> std::ops::Range<usize> {
    let level = all[at].level;
    let n = all[at + 1..].iter().take_while(|e| e.level > level).count();
    at + 1..at + 1 + n
}
/// Put what is in a folder below its row. Gives the folders among it.
fn insert(all: &mut Vec<Entry>, root: &Path, dir: &Path, new: Vec<Entry>) -> Vec<PathBuf> {
    let found = all
        .iter()
        .position(|e| has_arrow(e) && e.open && path(root, e) == dir);
    let Some(at) = found else { return vec![] };
    let level = all[at].level + 1;
    let mut dirs = vec![];
    let new: Vec<_> = new
        .into_iter()
        .filter(|e| e.name != PARENT)
        .map(|mut e| {
            e.level = level;
            e.path = path(dir, &e);
            if e.dir {
                dirs.push(e.path.clone())
            }
            e
        })
        .collect();
    let old = inside(all, at);
    all.splice(old, new);
    dirs
}
/// Keys and clicks in the list that are about the arrows.
unsafe extern "system" fn list(h: HWND, m: u32, a: usize, b: isize, _: usize, _: usize) -> isize {
    let tree = UI.with(|u| u.borrow().tree);
    let row = |i: usize| {
        UI.with(|u| {
            let u = u.borrow();
            let e = u.entries.get(*u.rows.get(i)?)?;
            Some((has_arrow(e), e.open, e.level, indent(e)))
        })
    };
    let toggle = |i: usize| PostMessageW(GetParent(h), CMD, TOGGLE, i as isize);
    match m {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if tree => {
            let (x, y) = (b as i16 as i32, (b >> 16) as i16 as i32);
            // Windows itself only tells the first 65536 rows apart here.
            let high = send(h, LB_GETITEMHEIGHT, 0, 0).max(1);
            let i = (send(h, LB_GETTOPINDEX, 0, 0) + y.max(0) as isize / high) as usize;
            if let Some((true, _, _, left)) = row(i) {
                if x < left + px(ARROW + 4) {
                    SetFocus(h);
                    send(h, LB_SETCURSEL, i, 0);
                    toggle(i);
                    return 0;
                }
            }
        }
        WM_KEYDOWN if tree && matches!(a as u16, VK_LEFT | VK_RIGHT) => {
            let i = send(h, LB_GETCURSEL, 0, 0) as usize;
            let Some((arrow, open, level, _)) = row(i) else {
                return 0;
            };
            let right = a as u16 == VK_RIGHT;
            if arrow && open != right {
                toggle(i);
            } else if right && open {
                send(h, LB_SETCURSEL, i + 1, 0);
            } else if !right && level > 0 {
                // To the folder that this is in.
                let up = (0..i).rev().find(|&i| row(i).is_some_and(|r| r.2 < level));
                send(h, LB_SETCURSEL, up.unwrap_or(0), 0);
            }
            return 0;
        }
        _ => {}
    }
    hook::next(h, m, a, b)
}
pub unsafe fn watch(h: HWND) {
    hook::add(h, list, 5, 0);
}
impl App {
    unsafe fn read_branch(&self, dir: PathBuf) {
        let send = self.tree.send.clone();
        let hwnd = self.h as usize;
        std::thread::spawn(move || {
            let all = folder(&dir);
            if send.send((dir, all)).is_ok() {
                PostMessageW(hwnd as HWND, WM_APP + 2, 0, 0);
            }
        });
    }
    /// Show the rows again after some came or went. The same one stays selected.
    unsafe fn rows_changed(&self, chosen: Option<PathBuf>) {
        let list = self.file_list();
        let top = send(list, LB_GETTOPINDEX, 0, 0);
        send(list, WM_SETREDRAW, 0, 0);
        self.filter();
        send(list, LB_SETTOPINDEX, top as _, 0);
        let root = self.root.as_deref().unwrap_or(Path::new(""));
        let at = UI.with(|u| {
            let u = u.borrow();
            let same = |&i: &usize| Some(path(root, &u.entries[i])) == chosen;
            u.rows.iter().position(same)
        });
        if let Some(i) = at {
            send(list, LB_SETCURSEL, i, 0);
        }
        send(list, WM_SETREDRAW, 1, 0);
        redraw(list)
    }
    unsafe fn chosen_row(&self) -> Option<PathBuf> {
        let i = send(self.file_list(), LB_GETCURSEL, 0, 0) as usize;
        let root = self.root.as_deref()?;
        UI.with(|u| {
            let u = u.borrow();
            Some(path(root, u.entries.get(*u.rows.get(i)?)?))
        })
    }
    /// Open or close the folder in this row of the list.
    pub unsafe fn toggle_folder(&mut self, row: usize) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let chosen = self.chosen_row();
        let dir = UI.with(|u| {
            let u = &mut *u.borrow_mut();
            let at = *u.rows.get(row).filter(|_| u.tree)?;
            let e = u.entries.get_mut(at).filter(|e| has_arrow(e))?;
            e.open = !e.open;
            let (dir, open) = (path(&root, e), e.open);
            if !open {
                u.entries.drain(inside(&u.entries, at));
            }
            Some((dir, open))
        });
        let Some((dir, open)) = dir else { return };
        self.tree.open.retain(|p| *p != dir);
        if open {
            self.tree.open.push(dir.clone());
            self.read_branch(dir)
        }
        self.rows_changed(chosen)
    }
    /// Another folder is in the panel, or the same one again.
    pub unsafe fn branch_root(&mut self, before: Option<&Path>) {
        if before != self.root.as_deref() {
            self.tree.open.clear()
        }
    }
    /// Open the folders that were open before.
    pub unsafe fn branch_again(&self, dirs: Vec<PathBuf>) {
        for dir in dirs {
            if !self.tree.open.contains(&dir) {
                continue;
            }
            let root = self.root.as_deref().unwrap_or(Path::new(""));
            UI.with(|u| {
                let mut u = u.borrow_mut();
                let mut all = u.entries.iter_mut();
                if let Some(e) = all.find(|e| has_arrow(e) && path(root, e) == dir) {
                    e.open = true
                }
            });
            self.read_branch(dir)
        }
    }
    /// The folders right in the one of the panel.
    pub unsafe fn branch_start(&self) {
        let root = self.root.as_deref().unwrap_or(Path::new(""));
        if self.tree.open.is_empty() {
            return;
        }
        let dirs = UI.with(|u| {
            let u = u.borrow();
            let dirs = u.entries.iter().filter(|e| has_arrow(e));
            dirs.map(|e| path(root, e)).collect()
        });
        self.branch_again(dirs)
    }
    /// Show the folders that were read since the last time.
    pub unsafe fn branches(&mut self) {
        while let Ok((dir, all)) = self.tree.news.try_recv() {
            let Some(root) = self.root.clone().filter(|_| UI.with(|u| u.borrow().tree)) else {
                continue;
            };
            let chosen = self.chosen_row();
            let all = match all {
                Ok(all) => all,
                Err(e) => {
                    self.tree.open.retain(|p| *p != dir);
                    UI.with(|u| {
                        let mut u = u.borrow_mut();
                        let mut all = u.entries.iter_mut();
                        if let Some(e) = all.find(|e| has_arrow(e) && path(&root, e) == dir) {
                            e.open = false
                        }
                    });
                    redraw(self.file_list());
                    prefs::note(e.to_string());
                    continue;
                }
            };
            let dirs = UI.with(|u| insert(&mut u.borrow_mut().entries, &root, &dir, all));
            self.rows_changed(chosen);
            self.branch_again(dirs)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puts_folders_inside_folders() {
        let entry = |name: &str, dir| Entry {
            name: name.into(),
            dir,
            ..Default::default()
        };
        let root = Path::new("C:\\r");
        let mut all = vec![
            entry(PARENT, true),
            entry("a", true),
            entry("b", true),
            entry("c.txt", false),
        ];
        // A folder that was closed again in the meantime stays closed.
        assert!(insert(&mut all, root, &root.join("a"), vec![entry("x", false)]).is_empty());
        assert_eq!(all.len(), 4);
        all[1].open = true;
        let new = || vec![entry(PARENT, true), entry("deep", true), entry("x", false)];
        let dirs = insert(&mut all, root, &root.join("a"), new());
        assert_eq!(dirs, [root.join("a\\deep")]);
        all[2].open = true;
        insert(&mut all, root, &dirs[0], new());
        // Reading the same one again doesn't show it twice.
        insert(&mut all, root, &dirs[0], new());
        let rows: Vec<_> = all.iter().map(|e| (&*e.name, e.level)).collect();
        let want = [
            (PARENT, 0),
            ("a", 0),
            ("deep", 1),
            ("deep", 2),
            ("x", 2),
            ("x", 1),
            ("b", 0),
            ("c.txt", 0),
        ];
        assert_eq!(rows, want);
        assert_eq!(path(root, &all[4]), root.join("a\\deep\\x"));
        assert_eq!(path(root, &all[7]), root.join("c.txt"));
        assert_eq!((inside(&all, 1), inside(&all, 7)), (2..6, 8..8));
    }
}
