use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ViewMode {
    Icons,
    List,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Tab {
    pub title: String,
    pub view: ViewMode,
    pub portal: Option<String>,
    pub items: Vec<String>,
    #[serde(default)]
    pub query: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Fence {
    pub id: u64,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub collapsed: bool,
    pub alpha: u8,
    /// 0xRRGGBB
    pub color: u32,
    pub active_tab: usize,
    pub tabs: Vec<Tab>,
    #[serde(default)]
    pub selected: Option<usize>,
    #[serde(default)]
    pub scroll: i32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct LooseIcon {
    pub path: String,
    pub label: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct AppState {
    pub fences: Vec<Fence>,
    pub hide_desktop_icons: bool,
    pub privacy: bool,
    #[serde(default)]
    pub welcomed: bool,
    pub next_id: u64,
    /// One list of groups per desktop screen. The live screen is `fences`.
    #[serde(default)]
    pub pages: Vec<Vec<Fence>>,
    #[serde(default)]
    pub page: usize,
    /// Icons carried off the real desktop onto a later screen.
    #[serde(default)]
    pub page_icons: Vec<Vec<LooseIcon>>,
    #[serde(default)]
    pub original_wallpaper: String,
}

impl Tab {
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            view: ViewMode::Icons,
            portal: None,
            items: Vec::new(),
            query: String::new(),
        }
    }

    pub fn portal(title: &str, folder: PathBuf) -> Self {
        Self {
            title: title.to_string(),
            view: ViewMode::List,
            portal: Some(folder.to_string_lossy().to_string()),
            items: Vec::new(),
            query: String::new(),
        }
    }
}

impl AppState {
    pub fn fresh(work_right: i32, work_top: i32) -> Self {
        let w = 420;
        let x = 24;
        let mut y = work_top + 16;
        let mut next_id = 1u64;
        let mut fence = |h: i32, color: u32, tabs: Vec<Tab>| {
            let f = Fence {
                id: next_id,
                x,
                y,
                w,
                h,
                collapsed: false,
                alpha: 232,
                color,
                active_tab: 0,
                tabs,
                selected: None,
                scroll: 0,
            };
            next_id += 1;
            y += h + 14;
            f
        };
        let fences = vec![
            fence(
                168,
                0x1B1E27,
                vec![Tab::new("Folders")],
            ),
            fence(
                250,
                0x171717,
                vec![Tab::new("Files"), Tab::new("Apps"), Tab::new("Other")],
            ),
            fence(
                230,
                0x16181C,
                vec![Tab::portal(
                    "Downloads",
                    dirs_downloads(),
                )],
            ),
        ];
        let pages = vec![fences.clone()];
        Self {
            fences,
            hide_desktop_icons: false,
            privacy: false,
            welcomed: false,
            next_id,
            pages,
            page: 0,
            page_icons: vec![Vec::new()],
            original_wallpaper: String::new(),
        }
    }

    pub fn align_pages(&mut self) {
        if self.pages.is_empty() {
            self.pages.push(self.fences.clone());
        }
        while self.page_icons.len() < self.pages.len() {
            self.page_icons.push(Vec::new());
        }
    }

    /// Extra desktops stay only while they hold an icon or a group.
    pub fn prune_empty_pages(&mut self) -> bool {
        self.align_pages();
        let before = self.pages.len();
        let mut index = self.pages.len();
        while index > 1 {
            index -= 1;
            let no_fences = self.pages.get(index).is_some_and(|page| page.is_empty());
            let no_icons = self.page_icons.get(index).is_none_or(|icons| icons.is_empty());
            if no_fences && no_icons {
                self.pages.remove(index);
                if index < self.page_icons.len() {
                    self.page_icons.remove(index);
                }
                if self.page > index {
                    self.page -= 1;
                } else if self.page >= self.pages.len() {
                    self.page = self.pages.len().saturating_sub(1);
                }
            }
        }
        self.pages.len() != before
    }

    pub fn tab_mut_by_title(&mut self, title: &str) -> Option<&mut Tab> {
        for fence in &mut self.fences {
            for tab in &mut fence.tabs {
                if tab.title.eq_ignore_ascii_case(title) {
                    return Some(tab);
                }
            }
        }
        None
    }

    pub fn contains_path(&self, path: &str) -> bool {
        let needle = norm(path);
        self.fences.iter().any(|f| {
            f.tabs.iter().any(|t| {
                t.items.iter().any(|p| norm(p) == needle)
                    || t.portal.as_ref().is_some_and(|portal| norm(portal) == needle)
            })
        })
    }
}

pub fn norm(path: &str) -> String {
    Path::new(path)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect::<Vec<_>>()
        .join("\\")
}

pub fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Pagar").join("layout.json")
}

pub fn load_state(work_right: i32, work_top: i32) -> AppState {
    let path = config_path();
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(mut state) = serde_json::from_str::<AppState>(&text) {
            if state.pages.is_empty() && !state.fences.is_empty() {
                state.pages.push(state.fences.clone());
            }
            if state.pages.is_empty() {
                return AppState::fresh(work_right, work_top);
            }
            if state.page >= state.pages.len() {
                state.page = 0;
            }
            if state.prune_empty_pages() {
                save_state(&state);
            }
            state.fences = state.pages[state.page].clone();
            return state;
        }
    }
    AppState::fresh(work_right, work_top)
}

pub fn save_state(state: &AppState) {
    let mut copy = state.clone();
    if copy.pages.is_empty() {
        copy.pages.push(Vec::new());
    }
    while copy.pages.len() <= copy.page {
        copy.pages.push(Vec::new());
    }
    copy.pages[copy.page] = copy.fences.clone();
    let path = config_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(&copy) {
        let _ = std::fs::write(path, text);
    }
}

fn dirs_downloads() -> PathBuf {
    std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("Downloads")
}

pub fn classify(path: &Path) -> &'static str {
    if path.is_dir() {
        return "Folders";
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "lnk" | "url" | "exe" | "appref-ms" => "Apps",
        _ => "Files",
    }
}

pub fn desktop_entries() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in desktop_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("desktop.ini") || name.starts_with('.') {
                continue;
            }
            out.push(entry.path());
        }
    }
    out
}

pub fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(p) = known_folder(&windows::Win32::UI::Shell::FOLDERID_Desktop) {
        dirs.push(p);
    }
    if let Some(p) = known_folder(&windows::Win32::UI::Shell::FOLDERID_PublicDesktop) {
        dirs.push(p);
    }
    if dirs.is_empty() {
        if let Ok(home) = std::env::var("USERPROFILE") {
            dirs.push(PathBuf::from(home).join("Desktop"));
        }
    }
    dirs
}

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::SHGetKnownFolderPath;
    unsafe {
        let pw = SHGetKnownFolderPath(id, Default::default(), None).ok()?;
        let mut len = 0usize;
        while *pw.0.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(pw.0, len));
        windows::Win32::System::Com::CoTaskMemFree(Some(pw.0 as *const _));
        Some(PathBuf::from(s))
    }
}

/// Pull new desktop files into Folders / Apps / Files. Returns how many were added.
pub fn collect_desktop(state: &mut AppState) -> usize {
    let mut added = 0;
    let entries = desktop_entries();
    for path in entries {
        let text = path.to_string_lossy().to_string();
        if state.contains_path(&text) {
            continue;
        }
        let group = classify(&path);
        let Some(tab) = state.tab_mut_by_title(group) else { continue };
        if tab.portal.is_some() {
            continue;
        }
        tab.items.push(text);
        added += 1;
    }
    for fence in &mut state.fences {
        for tab in &mut fence.tabs {
            if tab.portal.is_none() {
                tab.items.sort_by(|a, b| {
                    let da = Path::new(a).is_dir();
                    let db = Path::new(b).is_dir();
                    db.cmp(&da).then_with(|| a.to_lowercase().cmp(&b.to_lowercase()))
                });
            }
        }
    }
    added
}
