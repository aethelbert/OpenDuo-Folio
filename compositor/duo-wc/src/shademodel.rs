//! Folio's notification shade: what it holds (pure). The readings come from
//! [`crate::shadeinfo`] (duo-wc reads them itself), the notifications from OpenDuo's
//! notification service (`set_notifications`); this turns them into the quick icons of the first
//! pull, the setting tiles of the second, the cards, and decides which face each panel shows
//! (mockup board 9, as Folio's Python shade had it: shell/duo-folio shademodel.py before
//! 2026-11-21).

use serde_json::Value;

/// Mobile network as the shade shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mobile {
    /// A SIM is there.
    pub present: bool,
    /// The SIM wants its PIN.
    pub locked: bool,
    /// Mobile data is on.
    pub data_on: bool,
    /// The access technology (ModemManager's word: lte, 5gnr, umts, ...).
    pub tech: String,
}

/// What plays (MPRIS).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Player {
    /// The player's bus name (org.mpris.MediaPlayer2.*).
    pub bus: String,
    /// The title (and the artist).
    pub title: String,
    /// Playing (not paused).
    pub playing: bool,
    /// Where in the track, 0 .. 1.
    pub progress: f64,
}

/// What duo-wc reads for the shade; None: the phone has no such thing (or it cannot be read).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Readings {
    /// Wi-Fi radio on.
    pub wifi: Option<bool>,
    /// The network joined.
    pub wifi_name: String,
    /// Bluetooth radio on.
    pub bluetooth: Option<bool>,
    /// Airplane mode.
    pub airplane: bool,
    /// Do not disturb.
    pub dnd: bool,
    /// The torch lit.
    pub torch: Option<bool>,
    /// Automatic rotation.
    pub rotate_auto: Option<bool>,
    /// The finger writes in the Journal (Folio's setting).
    pub finger_writes: bool,
    /// The mobile network.
    pub mobile: Mobile,
    /// The backlight, percent.
    pub brightness: Option<u32>,
    /// Automatic brightness.
    pub auto_brightness: Option<bool>,
    /// The battery, percent.
    pub battery: Option<u32>,
    /// What plays.
    pub player: Option<Player>,
}

/// A round icon of the first pull.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    /// What it switches.
    pub key: &'static str,
    /// Its symbolic icon.
    pub icon: &'static str,
    /// Its accessible name.
    pub label: &'static str,
    /// On.
    pub on: bool,
    /// The phone has it.
    pub available: bool,
    /// Amber when on (the pen), else Tide.
    pub accent: bool,
}

/// A tile of the second pull: a title and what it is set to.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    /// What it switches.
    pub key: &'static str,
    /// Its title.
    pub title: &'static str,
    /// What it is set to.
    pub subtitle: String,
    /// On.
    pub on: bool,
    /// The phone has it.
    pub available: bool,
    /// Amber when on.
    pub accent: bool,
}

/// A notification card.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    /// The notification service's id.
    pub id: u32,
    /// The app (and who or what).
    pub app: String,
    /// The summary.
    pub summary: String,
    /// The first line of the body.
    pub body: String,
    /// When ("now", "09:12").
    pub time: String,
    /// An icon name or an absolute path.
    pub icon: Option<String>,
    /// Its own buttons: (key, label), at most three.
    pub actions: Vec<(String, String)>,
}

/// The most cards kept.
pub const MAX_NOTES: usize = 50;
/// The most buttons on a card.
pub const MAX_ACTIONS: usize = 3;
/// The longest text kept (characters).
pub const MAX_TEXT: usize = 200;

/// The quick icons of the first pull.
pub fn quick(r: &Readings) -> Vec<Tile> {
    let tile = |key, icon, label, on: bool, available: bool, accent: bool| Tile {
        key,
        icon,
        label,
        on,
        available,
        accent,
    };
    vec![
        tile("wifi", "network-wireless-symbolic", "Wi-Fi", r.wifi == Some(true), r.wifi.is_some(), false),
        tile(
            "bluetooth",
            "bluetooth-active-symbolic",
            "Bluetooth",
            r.bluetooth == Some(true),
            r.bluetooth.is_some(),
            false,
        ),
        tile("dnd", "notifications-disabled-symbolic", "Do not disturb", r.dnd, true, false),
        tile(
            "torch",
            "display-brightness-symbolic",
            "Flashlight",
            r.torch == Some(true),
            r.torch.is_some(),
            false,
        ),
        tile(
            "rotate",
            "rotation-allowed-symbolic",
            "Rotation",
            r.rotate_auto == Some(true),
            r.rotate_auto.is_some(),
            false,
        ),
        tile("pen", "document-edit-symbolic", "Finger writes", r.finger_writes, true, true),
    ]
}

fn on_off(on: bool) -> String {
    if on { "On" } else { "Off" }.to_owned()
}

/// (subtitle, on, available) of mobile data.
fn data(m: &Mobile) -> (String, bool, bool) {
    if !m.present {
        return ("No SIM".into(), false, false);
    }
    if m.locked {
        return ("SIM locked".into(), false, true);
    }
    if !m.data_on {
        return ("Off".into(), false, true);
    }
    let tech = match m.tech.to_ascii_lowercase().as_str() {
        "lte" => "LTE",
        "5gnr" => "5G",
        "umts" | "hspa" => "3G",
        "gsm" | "edge" => "2G",
        _ => "On",
    };
    (tech.into(), true, true)
}

/// The setting tiles of the second pull.
pub fn settings(r: &Readings) -> Vec<Setting> {
    let set = |key, title, subtitle: String, on: bool, available: bool, accent: bool| Setting {
        key,
        title,
        subtitle,
        on,
        available,
        accent,
    };
    let wifi_sub = match r.wifi {
        Some(true) if !r.wifi_name.is_empty() => r.wifi_name.clone(),
        Some(true) => "On".into(),
        Some(false) => "Off".into(),
        None => "Not here".into(),
    };
    let (data_sub, data_on, data_ok) = data(&r.mobile);
    let rotate_sub = match r.rotate_auto {
        Some(true) => "Automatic",
        Some(false) => "Locked",
        None => "Not here",
    };
    let torch_sub = r.torch.map(on_off).unwrap_or_else(|| "Not here".into());
    vec![
        set("wifi", "Wi-Fi", wifi_sub, r.wifi == Some(true), r.wifi.is_some(), false),
        set(
            "bluetooth",
            "Bluetooth",
            r.bluetooth.map(on_off).unwrap_or_else(|| "Not here".into()),
            r.bluetooth == Some(true),
            r.bluetooth.is_some(),
            false,
        ),
        set("data", "Mobile data", data_sub, data_on, data_ok, false),
        set("airplane", "Airplane mode", on_off(r.airplane), r.airplane, true, false),
        set("dnd", "Do not disturb", on_off(r.dnd), r.dnd, true, false),
        set("torch", "Flashlight", torch_sub, r.torch == Some(true), r.torch.is_some(), false),
        set(
            "rotate",
            "Rotation",
            rotate_sub.into(),
            r.rotate_auto == Some(true),
            r.rotate_auto.is_some(),
            false,
        ),
        set(
            "pen",
            "Pen",
            if r.finger_writes { "Ink anywhere" } else { "Pen only" }.into(),
            r.finger_writes,
            true,
            true,
        ),
    ]
}

/// A text cut to [`MAX_TEXT`] characters.
fn text(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or("").chars().take(MAX_TEXT).collect()
}

/// The notification service's list (`set_notifications`), newest first.
pub fn parse_notes(v: &Value) -> Vec<Note> {
    let Some(list) = v.as_array() else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|n| {
            let id = u32::try_from(n.get("id")?.as_u64()?).ok()?;
            let body = text(n.get("body"));
            let actions = n
                .get("actions")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|pair| {
                            let pair = pair.as_array()?;
                            Some((text(pair.first()), text(pair.get(1))))
                        })
                        .filter(|(k, l)| !k.is_empty() && !l.is_empty())
                        .take(MAX_ACTIONS)
                        .collect()
                })
                .unwrap_or_default();
            Some(Note {
                id,
                app: text(n.get("app")),
                summary: text(n.get("summary")),
                body: body.lines().next().unwrap_or("").to_owned(),
                time: text(n.get("time")),
                icon: Some(text(n.get("icon"))).filter(|i| !i.is_empty()),
                actions,
            })
        })
        .take(MAX_NOTES)
        .collect()
}

/// Which face a panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// The first pull: the quick icons, the notifications, what plays.
    Notes,
    /// The second: brightness and every setting.
    Settings,
}

/// The face `panel` shows when the shade comes down over the lit `panels` (reading order: side
/// by side left then right, stacked upper then lower): side by side the notes on the first
/// panel and every setting on the second; stacked the controls on the upper panel, where the
/// shade starts, and the notifications below (as the Surface Duo's Android); one panel the
/// notes (a second pull turns it to settings).
pub fn face(panel: &str, panels: &[String], stacked: bool) -> Face {
    if panels.len() < 2 {
        return Face::Notes;
    }
    let settings_on = if stacked { &panels[0] } else { &panels[panels.len() - 1] };
    if panel == settings_on {
        Face::Settings
    } else {
        Face::Notes
    }
}

/// How many setting tiles go across a panel: four on a wide one, two on an upright one.
pub fn columns(w: f64, h: f64) -> u32 {
    if w > h && h > 0.0 {
        4
    } else {
        2
    }
}

/// How much of panel `index` of `of` (a chain over stacked panels) the shade covers when it is
/// `raw` (0 .. 1) of the way down the whole chain: the upper panel first, then the lower.
pub fn staged(raw: f64, index: usize, of: usize) -> f64 {
    let of = of.max(1);
    let top = if index + 1 == of { 1.05 } else { 1.0 };
    (raw * of as f64 - index as f64).clamp(0.0, top)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn quick_icons_and_settings_as_folio_had_them() {
        let r = Readings {
            wifi: Some(true),
            wifi_name: "Home".into(),
            bluetooth: Some(false),
            torch: None,
            rotate_auto: Some(false),
            finger_writes: true,
            mobile: Mobile { present: true, locked: false, data_on: true, tech: "lte".into() },
            ..Readings::default()
        };
        let q = quick(&r);
        assert_eq!(
            q.iter().map(|t| t.key).collect::<Vec<_>>(),
            vec!["wifi", "bluetooth", "dnd", "torch", "rotate", "pen"]
        );
        assert!(q[0].on && !q[1].on);
        assert!(!q[3].available, "no torch: not available");
        assert!(q[5].accent && q[5].on);
        let s = settings(&r);
        let sub = |k: &str| s.iter().find(|t| t.key == k).unwrap().subtitle.clone();
        assert_eq!(sub("wifi"), "Home");
        assert_eq!(sub("data"), "LTE");
        assert_eq!(sub("rotate"), "Locked");
        assert_eq!(sub("torch"), "Not here");
        assert_eq!(sub("pen"), "Ink anywhere");
        let off = settings(&Readings { wifi: None, mobile: Mobile::default(), ..Readings::default() });
        let off_sub = |k: &str| off.iter().find(|t| t.key == k).unwrap().subtitle.clone();
        assert_eq!(off_sub("wifi"), "Not here");
        assert_eq!(off_sub("data"), "No SIM");
    }

    #[test]
    fn parses_and_caps() {
        let long = "x".repeat(500);
        let v = serde_json::json!([
            {"id": 7, "app": "Messages · Mira", "summary": "Hi", "body": "line one\nline two", "time": "now",
             "icon": "chat", "actions": [["reply", "Reply"], ["a", "A"], ["b", "B"], ["c", "C"]]},
            {"id": 8, "app": long, "summary": "", "body": "", "time": "09:12"},
            {"id": "bad"},
            "nonsense"
        ]);
        let n = parse_notes(&v);
        assert_eq!(n.len(), 2);
        assert_eq!(n[0].id, 7);
        assert_eq!(n[0].body, "line one", "the first line only");
        assert_eq!(n[0].actions.len(), MAX_ACTIONS);
        assert_eq!(n[0].icon.as_deref(), Some("chat"));
        assert!(n[1].app.chars().count() <= MAX_TEXT);
        assert!(n[1].icon.is_none());
        let many: Vec<Value> = (0..80).map(|i| serde_json::json!({"id": i, "app": "a"})).collect();
        assert_eq!(parse_notes(&Value::Array(many)).len(), MAX_NOTES);
        assert!(parse_notes(&serde_json::json!({"no": "list"})).is_empty());
    }

    #[test]
    fn faces_as_folio_had_them() {
        let side = names(&["DSI-1", "DSI-2"]);
        assert_eq!(face("DSI-1", &side, false), Face::Notes);
        assert_eq!(face("DSI-2", &side, false), Face::Settings);
        let stacked = names(&["DSI-2", "DSI-1"]); // upper first
        assert_eq!(face("DSI-2", &stacked, true), Face::Settings);
        assert_eq!(face("DSI-1", &stacked, true), Face::Notes);
        assert_eq!(face("DSI-1", &names(&["DSI-1"]), false), Face::Notes);
    }

    #[test]
    fn columns_by_shape() {
        assert_eq!(columns(757.0, 538.0), 4);
        assert_eq!(columns(538.0, 757.0), 2);
    }

    #[test]
    fn the_chain_fills_the_upper_then_the_lower() {
        assert_eq!(staged(0.25, 0, 2), 0.5);
        assert_eq!(staged(0.25, 1, 2), 0.0);
        assert_eq!(staged(0.75, 0, 2), 1.0);
        assert_eq!(staged(0.75, 1, 2), 0.5);
        assert_eq!(staged(0.6, 0, 1), 0.6);
        assert!(staged(1.2, 1, 2) <= 1.05, "a little overshoot on the last only");
    }
}
