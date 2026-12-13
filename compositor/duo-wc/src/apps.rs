//! The installed apps, for Folio's dock and app drawer: the desktop entries in the XDG data
//! directories' `applications` folders, read by duo-wc itself (no shell on the way).
//!
//! The first file with a desktop ID wins (the user's own over the system's); entries that ask
//! not to be shown (`NoDisplay`, `Hidden`, another desktop's `OnlyShowIn`, GNOME in
//! `NotShowIn`: the session counts as GNOME, as duo-shell does) are left out. The list is A to
//! Z by name. It is read again after a folder's time changed (an app installed or removed):
//! when the drawer opens, and when the power key's double press looks for its app. Pure apart
//! from the reads.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// An app.
#[derive(Debug, Clone, PartialEq)]
pub struct App {
    /// Its desktop ID (`org.gnome.Console.desktop`).
    pub id: String,
    /// Its desktop file.
    pub path: PathBuf,
    /// Its name, in the session's language when the file has it.
    pub name: String,
    /// `Icon=`: a theme name or an absolute path.
    pub icon: Option<String>,
    /// `Keywords=` (search).
    pub keywords: Vec<String>,
    /// `StartupWMClass=` (an open window's app_id).
    pub wm_class: Option<String>,
    /// The program `Exec=` starts (its file name).
    pub exec: Option<String>,
}

/// `XDG_DATA_DIRS` as the session script exported it for apps (`session.env`: with the user's
/// Flatpak exports, which duo-wc's own service environment lacks), or None.
pub fn session_data_dirs(session_env: &str) -> Option<String> {
    session_env.lines().find_map(|line| {
        let value = line.trim().strip_prefix("export XDG_DATA_DIRS=")?;
        let value = value.trim().trim_matches('\'').trim_matches('"');
        (!value.is_empty()).then(|| value.to_owned())
    })
}

/// The XDG data directories, the user's first: the session's for apps (session.env), else
/// duo-wc's own, else the defaults.
pub fn data_dirs() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let home = var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local").join("share")
    });
    let run = var("XDG_RUNTIME_DIR").unwrap_or_else(|| "/run/duo-wc".to_owned());
    let session = std::fs::read_to_string(Path::new(&run).join("session.env"))
        .ok()
        .and_then(|text| session_data_dirs(&text));
    let rest =
        session.or_else(|| var("XDG_DATA_DIRS")).unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    std::iter::once(home).chain(rest.split(':').filter(|d| !d.is_empty()).map(PathBuf::from)).collect()
}

/// The `[Desktop Entry]` group's keys, in file order.
fn entry_keys(text: &str) -> Vec<(&str, &str)> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
            continue;
        }
        if !inside || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            out.push((key.trim(), value.trim()));
        }
    }
    out
}

/// A `;`-separated list.
fn list(value: &str) -> Vec<String> {
    value.split(';').map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned).collect()
}

/// The program an `Exec=` line starts: the first word that is not `env` or a VAR=value.
fn exec_name(exec: &str) -> Option<String> {
    exec.split_whitespace()
        .map(|w| w.trim_matches('"'))
        .find(|w| *w != "env" && !w.contains('='))
        .and_then(|w| Path::new(w).file_name())
        .map(|n| n.to_string_lossy().into_owned())
}

/// Desktop files never shown: Waydroid's whole Android screen (Android's own launcher in one
/// window; every Android app has its own entry, `waydroid.<package>.desktop`).
const NEVER: &[&str] = &["Waydroid.desktop"];

/// The app a desktop file describes, or None when it is not one to show.
pub fn parse_entry(id: &str, path: &Path, text: &str, lang: &str) -> Option<App> {
    if NEVER.contains(&id) {
        return None;
    }
    let keys = entry_keys(text);
    let get = |key: &str| keys.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    if get("Type") != Some("Application") || get("NoDisplay") == Some("true") || get("Hidden") == Some("true")
    {
        return None;
    }
    if get("OnlyShowIn").is_some_and(|v| !list(v).iter().any(|d| d == "GNOME")) {
        return None;
    }
    if get("NotShowIn").is_some_and(|v| list(v).iter().any(|d| d == "GNOME")) {
        return None;
    }
    // pt_BR.UTF-8@euro -> pt_BR, then pt
    let full = lang.split(['.', '@']).next().unwrap_or("");
    let short = full.split('_').next().unwrap_or("");
    let localised = |key: &str| {
        [full, short]
            .iter()
            .filter(|l| !l.is_empty() && **l != "C" && **l != "POSIX")
            .find_map(|l| get(&format!("{key}[{l}]")))
            .or_else(|| get(key))
    };
    let name = localised("Name").filter(|n| !n.is_empty())?;
    Some(App {
        id: id.to_owned(),
        path: path.to_path_buf(),
        name: name.to_owned(),
        icon: get("Icon").filter(|v| !v.is_empty()).map(str::to_owned),
        keywords: localised("Keywords").map(list).unwrap_or_default(),
        wm_class: get("StartupWMClass").filter(|v| !v.is_empty()).map(str::to_owned),
        exec: get("Exec").and_then(exec_name),
    })
}

/// The installed apps.
#[derive(Debug, Clone, Default)]
pub struct Apps {
    /// A to Z, ignoring case.
    pub list: Vec<App>,
    /// The folders read and their times then.
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
}

impl Apps {
    /// `apps` read, or read again when an app came or went since. Whether it was.
    pub fn freshen(apps: &mut Option<Apps>, dirs: &[PathBuf], lang: &str) -> bool {
        let due = apps.as_ref().is_none_or(|a| a.stale());
        if due {
            *apps = Some(Apps::scan(dirs, lang));
        }
        due
    }

    /// The apps in `dirs`' `applications` folders.
    pub fn scan(dirs: &[PathBuf], lang: &str) -> Apps {
        let mut seen = std::collections::HashSet::new();
        let mut list = Vec::new();
        let mut stamps = Vec::new();
        for dir in dirs {
            let root = dir.join("applications");
            let mut folders = vec![root.clone()];
            while let Some(folder) = folders.pop() {
                stamps.push((folder.clone(), stamp(&folder)));
                let Ok(read) = std::fs::read_dir(&folder) else {
                    continue;
                };
                let mut entries: Vec<PathBuf> = read.filter_map(|e| e.ok().map(|e| e.path())).collect();
                entries.sort();
                for path in entries {
                    if path.is_dir() {
                        folders.push(path);
                        continue;
                    }
                    if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                        continue;
                    }
                    let Ok(rel) = path.strip_prefix(&root) else {
                        continue;
                    };
                    let id = rel.to_string_lossy().replace('/', "-");
                    // the first file with an ID wins, shown or not (a user's NoDisplay copy hides it)
                    if !seen.insert(id.clone()) {
                        continue;
                    }
                    let Ok(text) = std::fs::read_to_string(&path) else {
                        continue;
                    };
                    if let Some(app) = parse_entry(&id, &path, &text, lang) {
                        list.push(app);
                    }
                }
            }
        }
        list.sort_by_cached_key(|a: &App| (a.name.to_lowercase(), a.id.clone()));
        Apps { list, stamps }
    }

    /// A folder changed since the scan (an app installed or removed).
    pub fn stale(&self) -> bool {
        self.stamps.iter().any(|(folder, then)| stamp(folder) != *then)
    }

    /// The app with this desktop ID.
    pub fn get(&self, id: &str) -> Option<&App> {
        self.list.iter().find(|a| a.id == id)
    }
}

/// The desktop ID of the app an open window (`app_id`) belongs to.
pub fn match_window(apps: &[App], app_id: &str) -> Option<String> {
    if app_id.is_empty() {
        return None;
    }
    let wanted = format!("{app_id}.desktop");
    let same = |a: &str| a.eq_ignore_ascii_case(app_id);
    let stem = |a: &App| a.id.strip_suffix(".desktop").unwrap_or(&a.id).to_owned();
    apps.iter()
        .find(|a| a.id == wanted)
        .or_else(|| apps.iter().find(|a| a.wm_class.as_deref().is_some_and(same)))
        .or_else(|| apps.iter().find(|a| same(&stem(a))))
        .or_else(|| apps.iter().find(|a| a.exec.as_deref().is_some_and(same)))
        .map(|a| a.id.clone())
}

/// A folder's time, or None when it is not there.
fn stamp(folder: &Path) -> Option<SystemTime> {
    std::fs::metadata(folder).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("duo-wc-apps-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("applications")).unwrap();
        dir
    }

    fn entry(name: &str, extra: &str) -> String {
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec={name} %U\n{extra}\n")
    }

    fn write(dir: &Path, file: &str, text: &str) {
        let path = dir.join("applications").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn the_sessions_data_dirs_come_first() {
        // the session script's XDG_DATA_DIRS (with the user's Flatpak exports), not duo-wc's own
        let env = "export WAYLAND_DISPLAY=wayland-1\n\
                   export XDG_DATA_DIRS='/home/u/.local/share/flatpak/exports/share:/usr/local/share:/usr/share'\n";
        assert_eq!(
            session_data_dirs(env).as_deref(),
            Some("/home/u/.local/share/flatpak/exports/share:/usr/local/share:/usr/share")
        );
        assert_eq!(session_data_dirs("export XDG_DATA_DIRS=/a:/b\n").as_deref(), Some("/a:/b"));
        assert_eq!(session_data_dirs("export WAYLAND_DISPLAY=x\n"), None);
        assert_eq!(session_data_dirs("export XDG_DATA_DIRS=''\n"), None);
    }

    #[test]
    fn hidden_and_other_desktops_are_left_out() {
        let p = Path::new("/x.desktop");
        assert!(parse_entry("a.desktop", p, &entry("A", ""), "C").is_some());
        assert!(parse_entry("a.desktop", p, &entry("A", "NoDisplay=true"), "C").is_none());
        assert!(parse_entry("a.desktop", p, &entry("A", "Hidden=true"), "C").is_none());
        assert!(parse_entry("a.desktop", p, &entry("A", "OnlyShowIn=KDE;"), "C").is_none());
        assert!(parse_entry("a.desktop", p, &entry("A", "OnlyShowIn=KDE;GNOME;"), "C").is_some());
        assert!(parse_entry("a.desktop", p, &entry("A", "NotShowIn=GNOME;"), "C").is_none());
        // Waydroid's whole Android screen (its own launcher): every Android app is its own entry
        assert!(parse_entry("Waydroid.desktop", p, &entry("Waydroid", ""), "C").is_none());
        assert!(parse_entry("waydroid.org.x.desktop", p, &entry("X", ""), "C").is_some());
        let link = "[Desktop Entry]\nType=Link\nName=Web\nURL=https://example.org\n";
        assert!(parse_entry("w.desktop", p, link, "C").is_none());
        // keys of another group do not count
        let action = format!("{}[Desktop Action new]\nName=New\nNoDisplay=true\n", entry("A", "Icon=a"));
        let app = parse_entry("a.desktop", p, &action, "C").unwrap();
        assert_eq!(
            (app.name.as_str(), app.icon.as_deref(), app.exec.as_deref()),
            ("A", Some("a"), Some("A"))
        );
    }

    #[test]
    fn localised_name_falls_back() {
        let p = Path::new("/x.desktop");
        let text = entry("Files", "Name[de]=Dateien\nName[pt_BR]=Arquivos\nKeywords=folder;manager;");
        assert_eq!(parse_entry("f.desktop", p, &text, "pt_BR.UTF-8").unwrap().name, "Arquivos");
        assert_eq!(parse_entry("f.desktop", p, &text, "de_AT.UTF-8").unwrap().name, "Dateien");
        assert_eq!(parse_entry("f.desktop", p, &text, "en_GB.UTF-8").unwrap().name, "Files");
        let app = parse_entry("f.desktop", p, &text, "C").unwrap();
        assert_eq!(app.keywords, vec!["folder".to_owned(), "manager".to_owned()]);
    }

    #[test]
    fn first_id_wins_across_dirs() {
        let user = temp("user");
        let system = temp("system");
        write(&user, "org.x.App.desktop", &entry("Mine", ""));
        write(&system, "org.x.App.desktop", &entry("Theirs", ""));
        write(&system, "kde/org.y.desktop", &entry("Sub", ""));
        let apps = Apps::scan(&[user.clone(), system.clone()], "C");
        assert_eq!(apps.get("org.x.App.desktop").unwrap().name, "Mine");
        assert_eq!(apps.get("kde-org.y.desktop").unwrap().name, "Sub");
        assert_eq!(apps.list.len(), 2);
        let _ = std::fs::remove_dir_all(&user);
        let _ = std::fs::remove_dir_all(&system);
    }

    #[test]
    fn a_to_z_ignoring_case() {
        let dir = temp("order");
        write(&dir, "b.desktop", &entry("beta", ""));
        write(&dir, "a.desktop", &entry("Alpha", ""));
        write(&dir, "c.desktop", &entry("Gamma", ""));
        let names: Vec<String> =
            Apps::scan(std::slice::from_ref(&dir), "C").list.into_iter().map(|a| a.name).collect();
        assert_eq!(names, vec!["Alpha", "beta", "Gamma"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rescans_when_a_directory_changes() {
        let dir = temp("stale");
        write(&dir, "a.desktop", &entry("A", ""));
        let apps = Apps::scan(std::slice::from_ref(&dir), "C");
        assert!(!apps.stale());
        std::thread::sleep(std::time::Duration::from_millis(20));
        write(&dir, "b.desktop", &entry("B", ""));
        // some filesystems keep whole seconds: set the time plainly forward
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::open(dir.join("applications")).unwrap().set_modified(later).unwrap();
        assert!(apps.stale());
        assert_eq!(Apps::scan(std::slice::from_ref(&dir), "C").list.len(), 2);
        // a folder that comes into being counts too
        let empty = std::env::temp_dir().join(format!("duo-wc-apps-{}-new", std::process::id()));
        let _ = std::fs::remove_dir_all(&empty);
        let none = Apps::scan(std::slice::from_ref(&empty), "C");
        std::fs::create_dir_all(empty.join("applications")).unwrap();
        assert!(none.stale());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn an_app_installed_since_the_list_was_read_is_found() {
        let dir = temp("fresh");
        write(&dir, "a.desktop", &entry("A", ""));
        let dirs = std::slice::from_ref(&dir);
        let mut apps = None;
        assert!(Apps::freshen(&mut apps, dirs, "C"), "read the first time");
        assert!(!Apps::freshen(&mut apps, dirs, "C"), "not again while nothing changed");
        write(&dir, "camera.desktop", &entry("Camera", ""));
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::open(dir.join("applications")).unwrap().set_modified(later).unwrap();
        assert!(Apps::freshen(&mut apps, dirs, "C"));
        assert!(apps.unwrap().get("camera.desktop").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn window_app_ids_match() {
        let p = Path::new("/x.desktop");
        let apps = vec![
            parse_entry("org.gnome.Console.desktop", p, &entry("Console", ""), "C").unwrap(),
            parse_entry("firefox-esr.desktop", p, &entry("Firefox", "StartupWMClass=firefox-esr"), "C")
                .unwrap(),
            parse_entry(
                "foot.desktop",
                p,
                "[Desktop Entry]\nType=Application\nName=Foot\nExec=/usr/bin/foot\n",
                "C",
            )
            .unwrap(),
        ];
        assert_eq!(match_window(&apps, "org.gnome.Console").as_deref(), Some("org.gnome.Console.desktop"));
        assert_eq!(match_window(&apps, "firefox-esr").as_deref(), Some("firefox-esr.desktop"));
        assert_eq!(match_window(&apps, "Foot").as_deref(), Some("foot.desktop"));
        assert_eq!(match_window(&apps, "nothing.here"), None);
        assert_eq!(match_window(&apps, ""), None);
    }
}
