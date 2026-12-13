//! What a browser is told about its windows: whether each has room for a desktop page.
//!
//! The owner (2026-12-13): on one panel a browser loads the phone's version of a site, spanned the
//! desktop's. The size of the window alone does not tell: stacked, Folio's keyboard holds a
//! spanning window on the upper panel while one types (crate::fkstate), which looks like a window
//! of one panel. So duo-wc says it ([`crate::events::WindowSummary::wide`]), and this passes it on:
//! `duo-wc --web-host`, started by the browser itself (the native messaging of Firefox and
//! Chromium: JSON after its length, on stdin and stdout) for the extension that asks sites for
//! the one or the other (`shell/duo-apps/browsers`).
//!
//! It reads the state any app of the session may read (the control socket, docs/hardware/security.md)
//! and passes on the windows of that browser only.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;

use anyhow::{Context, Result};
use serde_json::{json, Value};

/// The browser that started this with `args`: Chromium gives the extension's origin, Firefox the
/// path of its manifest.
pub fn browser_of(args: &[String]) -> &'static str {
    if args.iter().any(|a| a.starts_with("chrome-extension://")) {
        "chromium"
    } else {
        "firefox"
    }
}

/// What the extension is told of duo-wc's `state`: `browser`'s windows, the front one first, each
/// with its title (how the extension knows it) and whether it has room for a desktop page.
pub fn report(state: &Value, browser: &str) -> Value {
    let windows: Vec<Value> = state["windows"]
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .filter(|w| w["app_id"].as_str().is_some_and(|id| id.to_lowercase().contains(browser)))
        .filter(|w| w["minimized"] != true)
        .map(|w| json!({ "title": w["title"].as_str().unwrap_or(""), "wide": w["wide"] == true }))
        .collect();
    json!({ "windows": windows })
}

/// A native message: its length (the machine's byte order), then the JSON.
pub fn message(value: &Value) -> Vec<u8> {
    let text = value.to_string();
    let mut out = (text.len() as u32).to_ne_bytes().to_vec();
    out.extend(text.into_bytes());
    out
}

/// The state in one line of the event stream: the answer to `subscribe`, then the events.
fn state_in(line: &str) -> Option<Value> {
    let mut v: Value = serde_json::from_str(line).ok()?;
    if v["event"] == "state" {
        return Some(v["state"].take());
    }
    let state = v["ok"]["state"].take();
    state.is_object().then_some(state)
}

fn socket() -> std::path::PathBuf {
    if let Some(path) = std::env::var_os("DUO_WC_SOCKET").filter(|p| !p.is_empty()) {
        return path.into();
    }
    let shared = std::path::PathBuf::from("/run/duo-wc/duo-wc.sock");
    if shared.exists() {
        return shared;
    }
    std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default()).join("duo-wc.sock")
}

/// Tell the browser that started this (with `args`) until it closes its end or duo-wc is gone.
pub fn run(args: &[String]) -> Result<()> {
    let browser = browser_of(args);
    // the browser closes stdin when the extension lets go, and nothing more is to be said
    std::thread::spawn(|| {
        let mut rest = [0; 256];
        while matches!(std::io::stdin().read(&mut rest), Ok(n) if n > 0) {}
        std::process::exit(0);
    });
    let path = socket();
    let mut stream =
        UnixStream::connect(&path).with_context(|| format!("no duo-wc at {}", path.display()))?;
    stream.write_all(b"{\"id\":1,\"request\":\"subscribe\"}\n")?;
    let mut last = Value::Null;
    for line in BufReader::new(stream).lines() {
        let Some(now) = state_in(&line?).map(|s| report(&s, browser)) else {
            continue;
        };
        if now != last {
            let mut out = std::io::stdout().lock();
            out.write_all(&message(&now))?;
            out.flush()?;
            last = now;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(all: &[&str]) -> Vec<String> {
        all.iter().map(|a| (*a).to_owned()).collect()
    }

    #[test]
    fn who_asks() {
        assert_eq!(browser_of(&args(&["chrome-extension://abcdef/"])), "chromium");
        let firefox = ["/usr/lib/mozilla/native-messaging-hosts/org.duo2os.web.json", "@duo2-web"];
        assert_eq!(browser_of(&args(&firefox)), "firefox");
    }

    #[test]
    fn its_own_windows_front_first_and_no_others() {
        // the state's windows are back to front
        let state = json!({ "windows": [
            { "app_id": "firefox-esr", "title": "Kites", "wide": false, "minimized": false },
            { "app_id": "org.gnome.Nautilus", "title": "Papers", "wide": true, "minimized": false },
            { "app_id": "firefox-esr", "title": "Away", "wide": false, "minimized": true },
            { "app_id": "firefox-esr", "title": "News", "wide": true, "minimized": false },
            { "app_id": null, "title": null, "wide": false, "minimized": false },
        ]});
        let want = json!({ "windows": [
            { "title": "News", "wide": true }, { "title": "Kites", "wide": false },
        ]});
        assert_eq!(report(&state, "firefox"), want);
        assert_eq!(report(&state, "chromium"), json!({ "windows": [] }));
        assert_eq!(report(&json!({}), "firefox"), json!({ "windows": [] }));
    }

    #[test]
    fn the_first_answer_and_the_events_have_the_state() {
        let first = r#"{"id":1,"ok":{"subscribed":true,"state":{"windows":[]}}}"#;
        let event = r#"{"event":"state","changed":["windows"],"state":{"windows":[1]}}"#;
        assert_eq!(state_in(first), Some(json!({ "windows": [] })));
        assert_eq!(state_in(event), Some(json!({ "windows": [1] })));
        assert_eq!(state_in(r#"{"event":"laptop","on":true}"#), None);
        assert_eq!(state_in("half a li"), None);
    }

    #[test]
    fn a_message_has_its_length_first() {
        let m = message(&json!({ "windows": [] }));
        assert_eq!(m[..4], 14u32.to_ne_bytes());
        assert_eq!(&m[4..], br#"{"windows":[]}"#);
    }
}
