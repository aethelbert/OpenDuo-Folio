//! Folio's app drawer: its settings, `$XDG_CONFIG_HOME/duo-folio/dock.json` (the name from the
//! dock, which went on 2026-11-21).
//!
//! Duo Settings ("App drawer") writes the grids, the icon size, the labels, the icon shape and
//! the hidden apps; the drawer itself writes the favourites (`pinned`, the dock's pinned apps
//! before) and the apps hidden from its menu. Each writer keeps the keys it does not know, writes
//! the whole file and renames it into place; duo-wc reads it again when its time changes. A
//! missing or bad field falls back to its default on its own (one bad value never resets the
//! rest). Pure apart from the file reads and writes.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::{json, Map, Value};

/// The drawer's icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconSize {
    /// 40 logical px.
    Small,
    /// 48.
    #[default]
    Medium,
    /// 56.
    Large,
}

impl IconSize {
    /// The icon's side in logical px.
    pub fn px(self) -> f64 {
        match self {
            IconSize::Small => 40.0,
            IconSize::Medium => 48.0,
            IconSize::Large => 56.0,
        }
    }

    fn name(self) -> &'static str {
        match self {
            IconSize::Small => "small",
            IconSize::Medium => "medium",
            IconSize::Large => "large",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        match word {
            "small" => Some(IconSize::Small),
            "medium" => Some(IconSize::Medium),
            "large" => Some(IconSize::Large),
            _ => None,
        }
    }
}

/// How icons are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Shape {
    /// As each app draws it.
    App,
    /// On a rounded-square plate (the default: every app the same shape on the interface's
    /// cards, the owner's "theme appropriate" icons, 2026-12-12).
    #[default]
    Squircle,
    /// On a round plate.
    Circle,
}

impl Shape {
    fn name(self) -> &'static str {
        match self {
            Shape::App => "app",
            Shape::Squircle => "squircle",
            Shape::Circle => "circle",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        match word {
            "app" => Some(Shape::App),
            "squircle" => Some(Shape::Squircle),
            "circle" => Some(Shape::Circle),
            _ => None,
        }
    }
}

/// Icons across: at least this many, at most [`MAX_COLUMNS`].
pub const MIN_COLUMNS: u32 = 3;
/// Icons across at most.
pub const MAX_COLUMNS: u32 = 8;
/// Rows shown: at least this many, at most [`MAX_ROWS`].
pub const MIN_ROWS: u32 = 3;
/// Rows shown at most.
pub const MAX_ROWS: u32 = 12;

/// The drawer's grid in one posture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    /// Icons across.
    pub columns: u32,
    /// Rows shown before it scrolls.
    pub rows: u32,
}

/// The settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    /// The drawer's favourites (desktop IDs), in order (the file's `pinned`: the dock's pinned
    /// apps, before the dock went).
    pub pinned: Vec<String>,
    /// The drawer's grid stacked (over both panels).
    pub stacked: Grid,
    /// The drawer's grid side by side (one panel), and with one panel in use.
    pub side: Grid,
    /// The drawer's icon size.
    pub icon_size: IconSize,
    /// Names under the drawer's icons.
    pub labels: bool,
    /// Icon shape.
    pub shape: Shape,
    /// Apps left out of the drawer (desktop IDs; search still finds them).
    pub hidden: Vec<String>,
    /// The dock is a thin line beside an app ([`crate::thinbar`]).
    pub thin_beside_apps: bool,
    /// ... and on the home screens (pushed away there).
    pub thin_at_home: bool,
}

/// The stacked grid's default (over both panels).
pub const STACKED: Grid = Grid { columns: 5, rows: 8 };
/// The side-by-side grid's default (one panel).
pub const SIDE: Grid = Grid { columns: 4, rows: 6 };

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            pinned: Vec::new(),
            stacked: STACKED,
            side: SIDE,
            icon_size: IconSize::Medium,
            labels: true,
            shape: Shape::Squircle,
            hidden: Vec::new(),
            thin_beside_apps: true,
            thin_at_home: false,
        }
    }
}

/// Pinned when there is nothing to seed from: the first four of these that are installed
/// (the classic dock's own defaults, duo-shell's `dockmodel.DEFAULT_PINNED`, after Outlook for
/// Android).
pub const DEFAULT_PINNED: [&str; 8] = [
    "waydroid.com.microsoft.office.outlook.desktop",
    "foot.desktop",
    "org.gnome.Console.desktop",
    "org.gnome.TextEditor.desktop",
    "org.gnome.Nautilus.desktop",
    "firefox-esr.desktop",
    "firefox.desktop",
    "org.gnome.Epiphany.desktop",
];

/// The settings in `text` (defaults for anything missing or bad).
pub fn parse(text: &str) -> Prefs {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let d = Prefs::default();
    let ids = |key: &str| -> Vec<String> {
        v.get(key)
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default()
    };
    let grid = |name: &str, default: Grid| -> Grid {
        let g = v.get("grid").and_then(|g| g.get(name));
        let n = |key: &str, low: u32, high: u32, default: u32| {
            g.and_then(|g| g.get(key))
                .and_then(Value::as_u64)
                .filter(|n| *n > 0)
                .map(|n| (n.min(u32::MAX as u64) as u32).clamp(low, high))
                .unwrap_or(default)
        };
        Grid {
            columns: n("columns", MIN_COLUMNS, MAX_COLUMNS, default.columns),
            rows: n("rows", MIN_ROWS, MAX_ROWS, default.rows),
        }
    };
    let word = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or("");
    let yes = |key: &str, default: bool| v.get(key).and_then(Value::as_bool).unwrap_or(default);
    Prefs {
        pinned: ids("pinned"),
        stacked: grid("stacked", STACKED),
        side: grid("side", SIDE),
        icon_size: IconSize::parse(word("icon_size")).unwrap_or(d.icon_size),
        labels: yes("labels", d.labels),
        shape: Shape::parse(word("shape")).unwrap_or(d.shape),
        hidden: ids("hidden"),
        thin_beside_apps: yes("thin_beside_apps", d.thin_beside_apps),
        thin_at_home: yes("thin_at_home", d.thin_at_home),
    }
}

/// The settings' own keys, as JSON values (merged into a file's other keys).
fn fields(p: &Prefs) -> Map<String, Value> {
    let grid = |g: Grid| json!({ "columns": g.columns, "rows": g.rows });
    let v = json!({
        "v": 1,
        "pinned": p.pinned,
        "grid": { "stacked": grid(p.stacked), "side": grid(p.side) },
        "icon_size": p.icon_size.name(),
        "labels": p.labels,
        "shape": p.shape.name(),
        "hidden": p.hidden,
        "thin_beside_apps": p.thin_beside_apps,
        "thin_at_home": p.thin_at_home,
    });
    match v {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// The settings as the file's JSON.
pub fn to_json(p: &Prefs) -> String {
    Value::Object(fields(p)).to_string()
}

/// The settings file.
pub fn path() -> PathBuf {
    config_home().join("duo-folio").join("dock.json")
}

/// `$XDG_CONFIG_HOME`, else `~/.config`.
pub fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
}

/// The settings file's time, when it exists.
pub fn mtime() -> Option<SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

/// The settings; without a file, the pinned apps come from the classic dock
/// (`$XDG_CONFIG_HOME/duo-shell/dock.json`), else from [`DEFAULT_PINNED`].
pub fn load(installed: &dyn Fn(&str) -> bool) -> Prefs {
    load_from(&path(), &config_home().join("duo-shell").join("dock.json"), installed)
}

/// [`load`] from these files.
pub fn load_from(file: &Path, classic: &Path, installed: &dyn Fn(&str) -> bool) -> Prefs {
    if let Ok(text) = std::fs::read_to_string(file) {
        return parse(&text);
    }
    let seeded = std::fs::read_to_string(classic)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v.get("pinned").and_then(Value::as_array).cloned())
        .map(|a| a.iter().filter_map(Value::as_str).filter(|id| installed(id)).map(str::to_owned).collect());
    let pinned = seeded.unwrap_or_else(|| {
        DEFAULT_PINNED.iter().filter(|id| installed(id)).take(4).map(|id| (*id).to_owned()).collect()
    });
    Prefs { pinned, ..Prefs::default() }
}

/// Write the settings, the file's other keys kept.
pub fn save(p: &Prefs) -> std::io::Result<()> {
    save_to(&path(), p)
}

/// [`save`] to this file.
pub fn save_to(file: &Path, p: &Prefs) -> std::io::Result<()> {
    let mut map = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| match v {
            Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default();
    map.extend(fields(p));
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, Value::Object(map).to_string())?;
    std::fs::rename(&tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("duo-wc-dockprefs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_when_missing_or_bad() {
        let d = Prefs::default();
        assert_eq!((d.stacked, d.side), (Grid { columns: 5, rows: 8 }, Grid { columns: 4, rows: 6 }));
        assert_eq!((d.icon_size, d.labels, d.shape), (IconSize::Medium, true, Shape::Squircle));
        assert!(d.pinned.is_empty() && d.hidden.is_empty());
        assert!(d.thin_beside_apps && !d.thin_at_home);
        assert_eq!(parse(""), d);
        assert_eq!(parse("{\"grid\":7}"), d);
        assert_eq!(parse("[1,2]"), d);
        assert_eq!(IconSize::Small.px(), 40.0);
        assert_eq!(IconSize::Medium.px(), 48.0);
        assert_eq!(IconSize::Large.px(), 56.0);
    }

    #[test]
    fn grids_per_posture_round_trip() {
        let p = Prefs {
            pinned: vec!["a.desktop".into(), "b.desktop".into()],
            stacked: Grid { columns: 6, rows: 9 },
            side: Grid { columns: 3, rows: 5 },
            icon_size: IconSize::Large,
            labels: false,
            shape: Shape::Circle,
            hidden: vec!["c.desktop".into()],
            thin_beside_apps: false,
            thin_at_home: true,
        };
        assert_eq!(parse(&to_json(&p)), p);
    }

    #[test]
    fn bad_fields_fall_back_one_by_one() {
        let p = parse(
            r#"{"icon_size":"huge","shape":"squircle","labels":"yes",
                "grid":{"stacked":{"columns":0,"rows":40},"side":{"columns":7,"rows":2}},
                "pinned":["a.desktop",3,"b.desktop"]}"#,
        );
        assert_eq!(p.icon_size, IconSize::Medium);
        assert_eq!(p.shape, Shape::Squircle);
        assert!(p.labels);
        assert_eq!(p.stacked, Grid { columns: 5, rows: 12 }); // 0: the default; 40 clamped
        assert_eq!(p.side, Grid { columns: 7, rows: 3 }); // 2 clamped up
        assert_eq!(p.pinned, vec!["a.desktop".to_owned(), "b.desktop".to_owned()]);
    }

    #[test]
    fn seeds_pinned_from_the_classic_dock() {
        let dir = temp("seed");
        let classic = dir.join("duo-shell/dock.json");
        std::fs::create_dir_all(classic.parent().unwrap()).unwrap();
        std::fs::write(&classic, r#"{"pinned":["a.desktop","gone.desktop"]}"#).unwrap();
        let p = load_from(&dir.join("duo-folio/dock.json"), &classic, &|id| id == "a.desktop");
        assert_eq!(p.pinned, vec!["a.desktop".to_owned()]);
        // nothing to seed from: the classic defaults that are installed, four at most
        let all = |_: &str| true;
        let p = load_from(&dir.join("none.json"), &dir.join("none-either.json"), &all);
        assert_eq!(p.pinned.len(), 4);
        assert_eq!(p.pinned[0], "waydroid.com.microsoft.office.outlook.desktop");
        // Outlook first when Android has it, else the classic defaults
        let no_outlook = |id: &str| !id.starts_with("waydroid.");
        let p = load_from(&dir.join("none.json"), &dir.join("none-either.json"), &no_outlook);
        assert_eq!(p.pinned[0], "foot.desktop");
        // a file that exists is taken as it is, even with nothing pinned
        let file = dir.join("dock.json");
        std::fs::write(&file, r#"{"pinned":[]}"#).unwrap();
        assert!(load_from(&file, &classic, &all).pinned.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_keeps_unknown_keys() {
        let dir = temp("save");
        let file = dir.join("duo-folio/dock.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, r#"{"v":1,"future":{"x":1},"labels":true}"#).unwrap();
        let p = Prefs { labels: false, ..Prefs::default() };
        save_to(&file, &p).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["future"]["x"], 1);
        assert_eq!(v["labels"], false);
        assert_eq!(parse(&text), p);
        assert!(!file.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
