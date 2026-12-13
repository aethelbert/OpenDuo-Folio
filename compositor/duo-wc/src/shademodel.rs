//! Folio's notification shade: what it holds (pure). The readings come from
//! [`crate::shadeinfo`] (duo-wc reads them itself), the notifications from OpenDuo's
//! notification service (`set_notifications`); this turns them into the sheet's rows, its
//! switches and the icons beside the taskbar's clock (the canvas's "B: Out of the clock", the
//! owner, 2026-12-13).

use crate::lineicons::Glyph;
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

/// One of the sheet's switches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    /// What it switches.
    pub key: &'static str,
    /// Its picture.
    pub glyph: Glyph,
    /// On.
    pub on: bool,
    /// The phone has it (now).
    pub available: bool,
}

/// A notification.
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
}

/// The most notifications kept.
pub const MAX_NOTES: usize = 50;
/// The most apps shown waiting beside the taskbar's clock.
pub const MAX_WAITING: usize = 3;
/// The longest text kept (characters).
pub const MAX_TEXT: usize = 200;

/// The sheet's switches, in their order along its foot.
pub fn settings(r: &Readings) -> [Setting; 8] {
    let set =
        |key, glyph, on: Option<bool>| Setting { key, glyph, on: on == Some(true), available: on.is_some() };
    // no SIM: nothing to switch; a locked one asks for its PIN (off until then)
    let m = &r.mobile;
    let data = m.present.then_some(m.data_on && !m.locked);
    [
        set("wifi", Glyph::Wifi, r.wifi),
        set("bluetooth", Glyph::Bluetooth, r.bluetooth),
        set("data", Glyph::Signal, data),
        set("airplane", Glyph::Plane, Some(r.airplane)),
        set("dnd", Glyph::Moon, Some(r.dnd)),
        set("torch", Glyph::Torch, r.torch),
        set("rotate", Glyph::Rotate, r.rotate_auto),
        set("pen", Glyph::Pen, Some(r.finger_writes)),
    ]
}

/// The apps with something waiting, for the taskbar: one icon each (None: the app gave none),
/// the newest first, at most [`MAX_WAITING`].
pub fn waiting(notes: &[Note]) -> Vec<Option<String>> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for n in notes {
        if out.len() == MAX_WAITING {
            break;
        }
        if !seen.contains(&n.app.as_str()) {
            seen.push(&n.app);
            out.push(n.icon.clone());
        }
    }
    out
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
            Some(Note {
                id,
                app: text(n.get("app")),
                summary: text(n.get("summary")),
                body: body.lines().next().unwrap_or("").to_owned(),
                time: text(n.get("time")),
                icon: Some(text(n.get("icon"))).filter(|i| !i.is_empty()),
            })
        })
        .take(MAX_NOTES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switches_as_drawn_and_what_they_are_set_to() {
        let r = Readings {
            wifi: Some(true),
            bluetooth: Some(false),
            torch: None,
            rotate_auto: Some(true),
            mobile: Mobile { present: true, locked: false, data_on: true },
            ..Readings::default()
        };
        let s = settings(&r);
        let order = ["wifi", "bluetooth", "data", "airplane", "dnd", "torch", "rotate", "pen"];
        assert_eq!(s.map(|t| t.key), order);
        let on: Vec<&str> = s.iter().filter(|t| t.on).map(|t| t.key).collect();
        assert_eq!(on, ["wifi", "data", "rotate"]);
        let missing: Vec<&str> = s.iter().filter(|t| !t.available).map(|t| t.key).collect();
        assert_eq!(missing, ["torch"], "no torch to switch");
        // no SIM: dimmed; a locked one: off, and a tap asks for its PIN
        let data = |mobile| settings(&Readings { mobile, ..Readings::default() })[2];
        assert!(!data(Mobile::default()).available);
        let locked = data(Mobile { present: true, locked: true, data_on: true });
        assert!(locked.available && !locked.on);
    }

    #[test]
    fn each_app_waits_once_beside_the_clock_the_newest_first() {
        let note = |id, app: &str, icon: Option<&str>| Note {
            id,
            app: app.into(),
            summary: "s".into(),
            body: String::new(),
            time: "now".into(),
            icon: icon.map(str::to_owned),
        };
        let notes = [
            note(5, "Messages", Some("chat")),
            note(4, "Mail", Some("mail")),
            note(3, "Messages", Some("chat")),
            note(2, "Script", None),
            note(1, "Calendar", Some("calendar")),
        ];
        assert_eq!(waiting(&notes), [Some("chat".to_owned()), Some("mail".to_owned()), None]);
        assert!(waiting(&[]).is_empty());
    }

    #[test]
    fn parses_and_caps() {
        let long = "x".repeat(500);
        let v = serde_json::json!([
            {"id": 7, "app": "Messages · Mira", "summary": "Hi", "body": "line one\nline two", "time": "now",
             "icon": "chat"},
            {"id": 8, "app": long, "summary": "", "body": "", "time": "09:12"},
            {"id": "bad"},
            "nonsense"
        ]);
        let n = parse_notes(&v);
        assert_eq!(n.len(), 2);
        assert_eq!(n[0].id, 7);
        assert_eq!(n[0].body, "line one", "the first line only");
        assert_eq!(n[0].icon.as_deref(), Some("chat"));
        assert!(n[1].app.chars().count() <= MAX_TEXT);
        assert!(n[1].icon.is_none());
        let many: Vec<Value> = (0..80).map(|i| serde_json::json!({"id": i, "app": "a"})).collect();
        assert_eq!(parse_notes(&Value::Array(many)).len(), MAX_NOTES);
        assert!(parse_notes(&serde_json::json!({"no": "list"})).is_empty());
    }
}
