//! What Folio's shade shows of the phone, read by duo-wc itself (no shell on the way: the owner,
//! 2026-11-21, "In Rust. No python."), and the switches it flips.
//!
//! - **Read on a thread of its own** while a panel is lit: sysfs every few seconds (rfkill:
//!   Wi-Fi, Bluetooth, airplane = both blocked; the torch LED; the backlight; the battery), the
//!   config files (`/etc/duo2/brightness.conf` auto, duo-posed's `auto_rotate`, Folio's
//!   `finger_writes`), wpa_supplicant's control socket (the network joined); now and then (and
//!   at once when the shade comes or a switch was flipped) the slower ones through small
//!   commands: Do not disturb (`gsettings`), mobile data (`mmcli -J`), what plays (MPRIS through
//!   `busctl --json` on the session's bus, its address from session.env). Finished readings come
//!   back to the event loop through a calloop channel.
//! - **Switches** go where the shell's went: the root helper (`sudo -n duo-shell-helper ...`:
//!   Wi-Fi, Bluetooth, mobile data, airplane mode, auto-rotate, brightness, auto-brightness),
//!   the torch's LED directly (the video group's), `gsettings set` for Do not disturb,
//!   `duo-appearance` for the dark mode (Settings' own tool, everything's), `busctl
//!   call` for play/pause; never on the event loop.
//!
//! The parsers are pure (tests); the network's name is shown, never logged.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::shademodel::{Mobile, Player, Readings};

/// The shell's root helper.
pub const HELPER: &str = "/usr/local/lib/duo-shell/duo-shell-helper";
/// The sysfs readings this often while lit.
const QUICK_EVERY: Duration = Duration::from_secs(3);
/// The command readings this often (and at once when asked).
const SLOW_EVERY: Duration = Duration::from_secs(15);

/// `ssid=` from wpa_supplicant's STATUS reply when it is connected.
pub fn wpa_status_ssid(status: &str) -> Option<String> {
    let completed = status.lines().any(|l| l.trim() == "wpa_state=COMPLETED");
    completed
        .then(|| status.lines().find_map(|l| l.trim().strip_prefix("ssid=").map(str::to_owned)))
        .flatten()
}

/// `key = on|off` in a config file (comments after `#`).
pub fn conf_flag(text: &str, key: &str) -> Option<bool> {
    text.lines().find_map(|line| {
        let line = line.split('#').next()?.trim();
        let (k, v) = line.split_once('=')?;
        if k.trim() != key {
            return None;
        }
        match v.trim() {
            "on" | "true" | "yes" | "1" => Some(true),
            "off" | "false" | "no" | "0" => Some(false),
            _ => None,
        }
    })
}

/// `export NAME='value'` from session.env.
pub fn session_var(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("export ")?.strip_prefix(name)?.strip_prefix('=')?;
        let v = rest.trim().trim_matches('\'').trim_matches('"');
        (!v.is_empty()).then(|| v.to_owned())
    })
}

/// The mobile network from `mmcli -m any -J`.
pub fn mmcli_mobile(json: &str) -> Mobile {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    let g = &v["modem"]["generic"];
    let state = g["state"].as_str().unwrap_or("");
    let sim = g["sim"].as_str().unwrap_or("--");
    Mobile {
        present: !sim.is_empty() && sim != "--",
        locked: state == "locked",
        data_on: state == "connected",
    }
}

/// The MPRIS players' bus names from `busctl --json=short call ... ListNames`.
pub fn mpris_names(json: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    let list = v["data"].get(0).and_then(Value::as_array).cloned().unwrap_or_default();
    list.iter()
        .filter_map(Value::as_str)
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .map(str::to_owned)
        .collect()
}

/// A player from `busctl --json=short get-property` replies: PlaybackStatus, Metadata, Position.
pub fn mpris_player(bus: &str, status: &str, metadata: &str, position: &str) -> Option<Player> {
    let status: Value = serde_json::from_str(status).ok()?;
    let meta: Value = serde_json::from_str(metadata).unwrap_or(Value::Null);
    let pos: Value = serde_json::from_str(position).unwrap_or(Value::Null);
    let playback = status["data"].as_str()?;
    if playback == "Stopped" {
        return None;
    }
    let m = &meta["data"];
    let title = m["xesam:title"]["data"].as_str().unwrap_or("").to_owned();
    let artist = m["xesam:artist"]["data"].get(0).and_then(Value::as_str).unwrap_or("");
    let length = m["mpris:length"]["data"].as_f64().unwrap_or(0.0);
    let at = pos["data"].as_f64().unwrap_or(0.0);
    let title = match (title.is_empty(), artist.is_empty()) {
        (true, _) => "Playing".to_owned(),
        (false, true) => title,
        (false, false) => format!("{title} · {artist}"),
    };
    Some(Player {
        bus: bus.to_owned(),
        title,
        playing: playback == "Playing",
        progress: if length > 0.0 { (at / length).clamp(0.0, 1.0) } else { 0.0 },
    })
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

/// rfkill: (Wi-Fi on, Bluetooth on) from `root` (/sys/class/rfkill).
pub fn rfkill(root: &Path) -> (Option<bool>, Option<bool>) {
    let (mut wifi, mut bt) = (None, None);
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let dir = entry.path();
        let on =
            read(&dir.join("soft")).map(|s| s == "0" && read(&dir.join("hard")).is_none_or(|h| h == "0"));
        match read(&dir.join("type")).as_deref() {
            Some("wlan") => wifi = on.or(wifi),
            Some("bluetooth") => bt = on.or(bt),
            _ => {}
        }
    }
    (wifi, bt)
}

/// The first backlight's percent (`root`: /sys/class/backlight).
pub fn backlight(root: &Path) -> Option<u32> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).collect();
    dirs.sort();
    let dir = dirs.first()?;
    let b: f64 = read(&dir.join("brightness"))?.parse().ok()?;
    let max: f64 = read(&dir.join("max_brightness"))?.parse().ok()?;
    (max > 0.0).then(|| ((b / max) * 100.0).round().clamp(1.0, 100.0) as u32)
}

/// The phone's battery percent (`root`: /sys/class/power_supply).
pub fn battery(root: &Path) -> Option<u32> {
    std::fs::read_dir(root).ok()?.flatten().find_map(|e| {
        let dir = e.path();
        (read(&dir.join("type")).as_deref() == Some("Battery")
            && read(&dir.join("scope")).as_deref() != Some("Device"))
        .then(|| read(&dir.join("capacity"))?.parse().ok())
        .flatten()
    })
}

/// The torch's LED directory (`root`: /sys/class/leds): a `:torch`, else a `:flash` one.
pub fn torch_led(root: &Path) -> Option<PathBuf> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    [":torch", ":flash"]
        .iter()
        .find_map(|suffix| names.iter().find(|n| n.ends_with(suffix)).map(|n| root.join(n)))
}

/// The torch lit (None: no torch).
pub fn torch_on(led: Option<&Path>) -> Option<bool> {
    let led = led?;
    read(&led.join("brightness"))?.parse::<u32>().ok().map(|b| b > 0)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
}

/// The session's environment for the commands (session.env's exports).
pub(crate) fn session_env() -> Vec<(String, String)> {
    let run = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/run/duo-wc".to_owned());
    let text = std::fs::read_to_string(Path::new(&run).join("session.env")).unwrap_or_default();
    ["DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR"]
        .iter()
        .filter_map(|n| session_var(&text, n).map(|v| (n.to_string(), v)))
        .collect()
}

/// A command's standard output, or None (it failed or is missing); never more than `limit`.
fn output(cmd: &mut Command) -> Option<String> {
    let out = cmd.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// wpa_supplicant's STATUS for `iface` (its control socket), or None.
fn wpa_status(iface: &str) -> Option<String> {
    use std::os::unix::net::UnixDatagram;
    let path = Path::new("/run/wpa_supplicant").join(iface);
    if !path.exists() {
        return None;
    }
    let run = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_owned());
    let local = Path::new(&run).join(format!("duo-wc-wpa-{}", std::process::id()));
    let _ = std::fs::remove_file(&local);
    let sock = UnixDatagram::bind(&local).ok()?;
    let reply = (|| {
        sock.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
        sock.connect(&path).ok()?;
        sock.send(b"STATUS").ok()?;
        let mut buf = [0u8; 4096];
        let n = sock.recv(&mut buf).ok()?;
        Some(String::from_utf8_lossy(&buf[..n]).into_owned())
    })();
    let _ = std::fs::remove_file(&local);
    reply
}

/// The quick readings (files only).
fn read_quick(r: &mut Readings) {
    let (wifi, bt) = rfkill(Path::new("/sys/class/rfkill"));
    r.wifi = wifi;
    r.bluetooth = bt;
    r.airplane = airplane_on(read(Path::new(AIRPLANE)).as_deref());
    r.wifi_name = if wifi == Some(true) {
        wpa_status("wlan0").and_then(|s| wpa_status_ssid(&s)).unwrap_or_default()
    } else {
        String::new()
    };
    r.torch = torch_on(torch_led(Path::new("/sys/class/leds")).as_deref());
    r.brightness = backlight(Path::new("/sys/class/backlight"));
    r.battery = battery(Path::new("/sys/class/power_supply"));
    r.auto_brightness = read(Path::new("/etc/duo2/brightness.conf")).and_then(|t| conf_flag(&t, "auto"));
    r.rotate_auto = read(Path::new("/etc/duo-posed.conf")).and_then(|t| conf_flag(&t, "auto_rotate"));
    r.finger_writes = read(&config_home().join("duo-folio").join("settings.json"))
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["finger_writes"].as_bool())
        .unwrap_or(false);
}

/// The slow readings (commands); BlueZ's adapter powered.
fn read_slow(r: &mut Readings) -> Option<bool> {
    r.dnd = read_dnd();
    r.mobile =
        output(Command::new("mmcli").args(["-m", "any", "-J"])).map(|j| mmcli_mobile(&j)).unwrap_or_default();
    // the tile is the switch, not the connection (the shell's quick menu was the same)
    r.mobile.data_on =
        data_switch(read(Path::new(DATA_SWITCH)).as_deref(), read(Path::new(WWAN_CONF)).as_deref());
    let powered = output(Command::new("busctl").args([
        "--system",
        "get-property",
        "org.bluez",
        "/org/bluez/hci0",
        "org.bluez.Adapter1",
        "Powered",
    ]))
    .and_then(|o| bluez_powered(&o));
    r.player = read_player();
    powered
}

/// Do not disturb is on: no banners.
fn read_dnd() -> bool {
    let mut gs = Command::new("gsettings");
    gs.args(["get", "org.gnome.desktop.notifications", "show-banners"]).envs(session_env());
    output(&mut gs).is_some_and(|o| o.trim() == "false")
}

/// What plays.
fn read_player() -> Option<Player> {
    let env = session_env();
    let addr = env.iter().find(|(k, _)| k == "DBUS_SESSION_BUS_ADDRESS").map(|(_, v)| v.clone())?;
    let busctl = |args: &[&str]| {
        let mut c = Command::new("busctl");
        c.arg(format!("--address={addr}")).arg("--json=short").args(args);
        output(&mut c)
    };
    let names = busctl(&[
        "call",
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "ListNames",
    ])
    .map(|j| mpris_names(&j))
    .unwrap_or_default();
    for bus in names {
        let prop = |p: &str| {
            busctl(&["get-property", &bus, "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player", p])
        };
        let (Some(status), meta, pos) = (prop("PlaybackStatus"), prop("Metadata"), prop("Position")) else {
            continue;
        };
        let player = mpris_player(&bus, &status, &meta.unwrap_or_default(), &pos.unwrap_or_default());
        if player.is_some() {
            return player;
        }
    }
    None
}

/// A switch the shade flips.
#[derive(Debug, Clone, PartialEq)]
pub enum Switch {
    /// A setting tile (its key), turned to `on`.
    Toggle(String, bool),
    /// The backlight, percent.
    Brightness(u32),
    /// Play or pause (the player's bus name).
    PlayPause(String),
    /// The torch the other way round from what it is as the thread gets to it. For the power key
    /// ([`crate::powerkeys`]), as the next two: the last reading is old on a dark phone.
    TorchOver,
    /// Do not disturb, the other way round.
    DndOver,
    /// What plays, paused or going on.
    PlayOver,
    /// Restart (`reboot`) or switch the phone off (`poweroff`).
    Power(&'static str),
}

/// The command for a switch (pure: what `flip` runs), or None (done another way or unknown).
pub fn switch_command(s: &Switch) -> Option<Vec<String>> {
    let onoff = |on: bool| if on { "on" } else { "off" }.to_owned();
    let helper = |args: &[&str]| {
        let mut v = vec!["sudo".to_owned(), "-n".to_owned(), HELPER.to_owned()];
        v.extend(args.iter().map(|a| a.to_string()));
        v
    };
    match s {
        Switch::Toggle(key, on) => match key.as_str() {
            "wifi" => Some(helper(&["wifi", &onoff(*on)])),
            "bluetooth" => Some(helper(&["bluetooth", &onoff(*on)])),
            "data" => Some(helper(&["mobile-data", &onoff(*on)])),
            "airplane" => Some(helper(&["airplane", &onoff(*on)])),
            "rotate" => Some(helper(&["auto-rotate", &onoff(*on)])),
            "auto" => Some(helper(&["auto-brightness", &onoff(*on)])),
            // everything's: the interface, the apps, Android's (Settings' own tool)
            "dark" => Some(vec![
                "duo-appearance".to_owned(),
                "now".to_owned(),
                if *on { "dark" } else { "light" }.to_owned(),
            ]),
            // Do not disturb on = no banners
            "dnd" => Some(
                [
                    "gsettings",
                    "set",
                    "org.gnome.desktop.notifications",
                    "show-banners",
                    if *on { "false" } else { "true" },
                ]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            ),
            _ => None,
        },
        Switch::Brightness(p) => Some(helper(&["brightness", &p.clamp(&1, &100).to_string()])),
        Switch::Power(how) => Some(helper(&[how])),
        Switch::PlayPause(_) | Switch::TorchOver | Switch::DndOver | Switch::PlayOver => None,
    }
}

/// The helper's words a switch needs a grant for (the helper's GRANTED: the radios, the power), as
/// duo-wc's `grant` takes them ("wifi off"); None: no grant needed.
pub fn grant_action(s: &Switch) -> Option<String> {
    let argv = switch_command(s)?;
    let words = argv.get(3..)?;
    const GRANTED: [&str; 6] = ["wifi", "bluetooth", "mobile-data", "airplane", "reboot", "poweroff"];
    words.first().is_some_and(|w| GRANTED.contains(&w.as_str())).then(|| words.join(" "))
}

/// Airplane mode from the helper's switch file (`/var/lib/duo2/airplane`: on | off).
pub fn airplane_on(text: Option<&str>) -> bool {
    text.is_some_and(|t| t.trim().eq_ignore_ascii_case("on"))
}

/// Mobile data's switch, as the shell reads it (duoshell/mobile.py read_data_switch): the
/// switch file, else wwan.conf's DATA, else on.
pub fn data_switch(file: Option<&str>, wwan_conf: Option<&str>) -> bool {
    if let Some(v) = file.map(|t| t.trim().to_ascii_lowercase()).filter(|v| v == "on" || v == "off") {
        return v == "on";
    }
    if let Some(conf) = wwan_conf {
        for line in conf.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if let Some(v) = line.strip_prefix("DATA=") {
                let v = v.trim().trim_matches(|c| c == '\'' || c == '"').to_ascii_lowercase();
                return matches!(v.as_str(), "1" | "yes" | "true" | "on");
            }
        }
    }
    true
}

/// BlueZ's adapter powered, from `busctl get-property ... Powered` ("b true").
pub fn bluez_powered(out: &str) -> Option<bool> {
    match out.trim() {
        "b true" => Some(true),
        "b false" => Some(false),
        _ => None,
    }
}

/// Switches queued together, as one go: a drag on the slider is its last value (after the
/// others), every other switch in order.
pub fn coalesce(flips: Vec<(Switch, Option<String>)>) -> Vec<(Switch, Option<String>)> {
    let last = flips.iter().rev().find(|(s, _)| matches!(s, Switch::Brightness(_))).cloned();
    let mut out: Vec<_> = flips.into_iter().filter(|(s, _)| !matches!(s, Switch::Brightness(_))).collect();
    out.extend(last);
    out
}

const AIRPLANE: &str = "/var/lib/duo2/airplane";
const DATA_SWITCH: &str = "/var/lib/duo2/mobile-data";
const WWAN_CONF: &str = "/etc/duo2/wwan.conf";

/// A request to the readings thread.
enum Ask {
    /// Read now (`slow`: the commands too).
    Now { slow: bool },
    /// Flip a switch (with its grant's token), then read again.
    Flip(Switch, Option<String>),
}

/// The readings thread.
pub struct Info {
    asks: mpsc::Sender<Ask>,
    /// Read while this is set (a panel lit, Folio the shell).
    pub active: Arc<AtomicBool>,
    /// The commands (gsettings, mmcli, busctl) are read on their own only while the shade is
    /// shown (else when asked: the pull asks).
    pub shown: Arc<AtomicBool>,
}

impl Info {
    /// Start the thread; `on_ready` runs in the event loop with each reading.
    pub fn new<S: 'static>(
        handle: &calloop::LoopHandle<'static, S>,
        mut on_ready: impl FnMut(&mut S, Readings) + 'static,
    ) -> Self {
        let (asks, inbox) = mpsc::channel::<Ask>();
        let (done, results) = calloop::channel::channel::<Readings>();
        if let Err(err) = handle.insert_source(results, move |event, _, state| {
            if let calloop::channel::Event::Msg(r) = event {
                on_ready(state, r);
            }
        }) {
            tracing::warn!(%err, "shade: no channel back to the event loop");
        }
        let active = Arc::new(AtomicBool::new(false));
        let on = active.clone();
        let shown = Arc::new(AtomicBool::new(false));
        let seen = shown.clone();
        let spawned = std::thread::Builder::new().name("duo-wc-shadeinfo".into()).spawn(move || {
            let mut r = Readings::default();
            let mut slow_at: Option<Instant> = None;
            // BlueZ's adapter powered (the slow reads): rfkill free but powered off is off
            let mut powered: Option<bool> = None;
            loop {
                let first = match inbox.recv_timeout(QUICK_EVERY) {
                    Ok(ask) => Some(ask),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                // what queued meanwhile goes in one go (a drag on the slider: its last value)
                let mut asks: Vec<Ask> = first.into_iter().collect();
                if !asks.is_empty() {
                    while let Ok(more) = inbox.try_recv() {
                        asks.push(more);
                    }
                }
                let mut slow = false;
                let mut flips = Vec::new();
                for ask in asks.drain(..) {
                    match ask {
                        Ask::Flip(s, token) => flips.push((s, token)),
                        Ask::Now { slow: s } => slow |= s,
                    }
                }
                if flips.is_empty() && !slow && !on.load(Ordering::Relaxed) {
                    continue;
                }
                for (s, token) in coalesce(flips) {
                    // the commands read again after any switch but the backlight
                    slow |= !matches!(s, Switch::Brightness(_));
                    flip(&s, token.as_deref());
                }
                read_quick(&mut r);
                let periodic =
                    seen.load(Ordering::Relaxed) && slow_at.is_none_or(|t| t.elapsed() >= SLOW_EVERY);
                if slow || periodic {
                    powered = read_slow(&mut r);
                    slow_at = Some(Instant::now());
                }
                if r.bluetooth == Some(true) && powered == Some(false) {
                    r.bluetooth = Some(false);
                }
                if done.send(r.clone()).is_err() {
                    break;
                }
            }
        });
        if let Err(err) = spawned {
            tracing::warn!(%err, "shade: no readings thread");
        }
        Info { asks, active, shown }
    }

    /// Read now (`slow`: the commands too).
    pub fn now(&self, slow: bool) {
        let _ = self.asks.send(Ask::Now { slow });
    }

    /// Flip a switch (on the thread; `token`: its grant), then read again.
    pub fn flip(&self, s: Switch, token: Option<String>) {
        let _ = self.asks.send(Ask::Flip(s, token));
    }
}

/// Flip a switch (on the readings thread); `token`: the grant the helper redeems (on its
/// standard input).
fn flip(s: &Switch, token: Option<&str>) {
    match s {
        Switch::TorchOver => {
            if let Some(on) = torch_on(torch_led(Path::new("/sys/class/leds")).as_deref()) {
                flip(&Switch::Toggle("torch".into(), !on), None);
            }
        }
        Switch::DndOver => flip(&Switch::Toggle("dnd".into(), !read_dnd()), None),
        Switch::PlayOver => {
            if let Some(player) = read_player() {
                flip(&Switch::PlayPause(player.bus), None);
            }
        }
        Switch::Toggle(key, on) if key == "torch" => {
            if let Some(led) = torch_led(Path::new("/sys/class/leds")) {
                let max = read(&led.join("max_brightness")).and_then(|m| m.parse::<u32>().ok()).unwrap_or(1);
                let value = if *on { max } else { 0 };
                if let Err(err) = std::fs::write(led.join("brightness"), format!("{value}\n")) {
                    tracing::warn!(%err, "shade: the torch");
                }
            }
        }
        Switch::PlayPause(bus) => {
            let env = session_env();
            if let Some(addr) =
                env.iter().find(|(k, _)| k == "DBUS_SESSION_BUS_ADDRESS").map(|(_, v)| v.clone())
            {
                let _ = Command::new("busctl")
                    .arg(format!("--address={addr}"))
                    .args([
                        "call",
                        bus,
                        "/org/mpris/MediaPlayer2",
                        "org.mpris.MediaPlayer2.Player",
                        "PlayPause",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
        other => {
            let Some(argv) = switch_command(other) else {
                return;
            };
            let env = session_env();
            let spawned = Command::new(&argv[0])
                .args(&argv[1..])
                .envs(env.iter().map(|(k, v)| (k, v)))
                .stdin(if token.is_some() { Stdio::piped() } else { Stdio::null() })
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            let status = spawned.and_then(|mut child| {
                if let (Some(token), Some(mut stdin)) = (token, child.stdin.take()) {
                    use std::io::Write;
                    let _ = writeln!(stdin, "{token}");
                }
                child.wait()
            });
            // Bluetooth switched on: BlueZ powers the adapter too (the shell did the same)
            if matches!(other, Switch::Toggle(k, true) if k == "bluetooth") {
                let _ = Command::new("busctl")
                    .args(["--system", "set-property", "org.bluez", "/org/bluez/hci0", "org.bluez.Adapter1"])
                    .args(["Powered", "b", "true"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            match status {
                Ok(s) if s.success() => tracing::info!(switch = ?other, "shade: switched"),
                Ok(s) => tracing::warn!(switch = ?other, code = ?s.code(), "shade: the switch failed"),
                Err(err) => tracing::warn!(switch = ?other, %err, "shade: the switch failed"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_radios_switches_carry_a_grant() {
        let t = |k: &str, on| grant_action(&Switch::Toggle(k.into(), on));
        assert_eq!(t("wifi", false).as_deref(), Some("wifi off"));
        assert_eq!(t("bluetooth", true).as_deref(), Some("bluetooth on"));
        assert_eq!(t("data", true).as_deref(), Some("mobile-data on"));
        assert_eq!(t("airplane", true).as_deref(), Some("airplane on"));
        assert_eq!(t("rotate", true), None, "the helper asks nobody for these");
        assert_eq!(grant_action(&Switch::Brightness(40)), None);
        assert_eq!(grant_action(&Switch::Power("reboot")).as_deref(), Some("reboot"));
        assert_eq!(grant_action(&Switch::Power("poweroff")).as_deref(), Some("poweroff"));
        assert_eq!(grant_action(&Switch::TorchOver), None);
    }

    #[test]
    fn the_switch_files_say_what_the_tiles_show() {
        assert!(airplane_on(Some("on\n")));
        assert!(!airplane_on(Some("off")));
        assert!(!airplane_on(None));
        assert!(!data_switch(Some("off\n"), Some("DATA=1")), "the switch file first");
        assert!(!data_switch(None, Some("# x\nDATA=no\n")));
        assert!(data_switch(None, Some("DATA='yes'")));
        assert!(data_switch(None, None), "on by default, as the shell");
        assert_eq!(bluez_powered("b true\n"), Some(true));
        assert_eq!(bluez_powered("b false"), Some(false));
        assert_eq!(bluez_powered(""), None);
    }

    #[test]
    fn a_drag_on_the_slider_is_one_switch() {
        let flips = vec![
            (Switch::Brightness(10), None),
            (Switch::Toggle("wifi".into(), false), Some("t".to_owned())),
            (Switch::Brightness(20), None),
            (Switch::Brightness(30), None),
        ];
        let got = coalesce(flips);
        assert_eq!(
            got,
            vec![
                (Switch::Toggle("wifi".into(), false), Some("t".to_owned())),
                (Switch::Brightness(30), None)
            ]
        );
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("duo-wc-shadeinfo-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn wpa_status_gives_the_network_when_connected() {
        assert_eq!(wpa_status_ssid("bssid=x\nwpa_state=COMPLETED\nssid=Home\n").as_deref(), Some("Home"));
        assert_eq!(wpa_status_ssid("wpa_state=SCANNING\nssid=Home\n"), None);
    }

    #[test]
    fn config_flags_and_session_vars() {
        assert_eq!(conf_flag("# auto = off\nauto = on\n", "auto"), Some(true));
        assert_eq!(conf_flag("auto_rotate = off # the owner's\n", "auto_rotate"), Some(false));
        assert_eq!(conf_flag("autox = on\n", "auto"), None);
        let env =
            "export DBUS_SESSION_BUS_ADDRESS='unix:path=/run/x/bus'\nexport XDG_RUNTIME_DIR=/run/duo-wc\n";
        assert_eq!(session_var(env, "DBUS_SESSION_BUS_ADDRESS").as_deref(), Some("unix:path=/run/x/bus"));
        assert_eq!(session_var(env, "XDG_RUNTIME_DIR").as_deref(), Some("/run/duo-wc"));
        assert_eq!(session_var(env, "NOPE"), None);
    }

    #[test]
    fn mobile_from_mmcli() {
        let m = mmcli_mobile(
            r#"{"modem":{"generic":{"state":"connected","sim":"/org/freedesktop/ModemManager1/SIM/0","access-technologies":["lte"]}}}"#,
        );
        assert_eq!(m, Mobile { present: true, locked: false, data_on: true });
        let locked =
            mmcli_mobile(r#"{"modem":{"generic":{"state":"locked","sim":"/x","access-technologies":[]}}}"#);
        assert!(locked.locked && !locked.data_on);
        let none = mmcli_mobile(r#"{"modem":{"generic":{"state":"registered","sim":"--"}}}"#);
        assert!(!none.present);
        assert_eq!(mmcli_mobile("not json"), Mobile::default());
    }

    #[test]
    fn players_from_busctl() {
        let names = mpris_names(
            r#"{"type":"as","data":[["org.freedesktop.DBus","org.mpris.MediaPlayer2.amberol",":1.4"]]}"#,
        );
        assert_eq!(names, vec!["org.mpris.MediaPlayer2.amberol".to_owned()]);
        let p = mpris_player(
            "b",
            r#"{"type":"s","data":"Playing"}"#,
            r#"{"type":"a{sv}","data":{"xesam:title":{"type":"s","data":"Song"},"xesam:artist":{"type":"as","data":["Band"]},"mpris:length":{"type":"x","data":200}}}"#,
            r#"{"type":"x","data":50}"#,
        )
        .unwrap();
        assert_eq!(p.title, "Song · Band");
        assert!(p.playing);
        assert!((p.progress - 0.25).abs() < 1e-9);
        assert!(mpris_player("b", r#"{"type":"s","data":"Stopped"}"#, "", "").is_none());
        assert!(mpris_player("b", "garbage", "", "").is_none());
    }

    #[test]
    fn sysfs_readings() {
        let root = temp("sys");
        put(&root.join("rfkill/rfkill0/type"), "bluetooth\n");
        put(&root.join("rfkill/rfkill0/soft"), "1\n");
        put(&root.join("rfkill/rfkill1/type"), "wlan\n");
        put(&root.join("rfkill/rfkill1/soft"), "0\n");
        assert_eq!(rfkill(&root.join("rfkill")), (Some(true), Some(false)));
        put(&root.join("backlight/a/brightness"), "1024\n");
        put(&root.join("backlight/a/max_brightness"), "2048\n");
        assert_eq!(backlight(&root.join("backlight")), Some(50));
        put(&root.join("ps/bat/type"), "Battery\n");
        put(&root.join("ps/bat/capacity"), "88\n");
        put(&root.join("ps/pen/type"), "Battery\n");
        put(&root.join("ps/pen/scope"), "Device\n");
        put(&root.join("ps/pen/capacity"), "10\n");
        assert_eq!(battery(&root.join("ps")), Some(88));
        put(&root.join("leds/white:flash/brightness"), "0\n");
        let led = torch_led(&root.join("leds"));
        assert_eq!(torch_on(led.as_deref()), Some(false));
        assert_eq!(torch_on(None), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn switches_go_where_the_shells_went() {
        let wifi = switch_command(&Switch::Toggle("wifi".into(), false)).unwrap();
        assert_eq!(wifi, vec!["sudo", "-n", HELPER, "wifi", "off"]);
        let dnd = switch_command(&Switch::Toggle("dnd".into(), true)).unwrap();
        assert_eq!(dnd.last().map(String::as_str), Some("false"), "Do not disturb on: no banners");
        assert_eq!(switch_command(&Switch::Brightness(250)).unwrap().last().map(String::as_str), Some("100"));
        assert!(switch_command(&Switch::Toggle("torch".into(), true)).is_none(), "the LED directly");
        assert!(switch_command(&Switch::Toggle("pen".into(), true)).is_none(), "Folio's own");
        // dark for everything, as Settings does it
        let dark = |on| switch_command(&Switch::Toggle("dark".into(), on)).unwrap().join(" ");
        assert_eq!(
            (dark(true), dark(false)),
            ("duo-appearance now dark".into(), "duo-appearance now light".into())
        );
    }
}
