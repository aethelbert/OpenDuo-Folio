# Folio shade in Rust Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** duo-wc draws and drives Folio's notification shade; Folio sends its contents ahead of time and acts on its taps; the GTK shade goes.

**Architecture:** Pure `shademodel.rs` (the contents from `set_shade`, faces, coverage) and `shadeview.rs` (items and hits per face), live `shadestate.rs` (`impl DuoWc`: pull, settle, touches, scroll, slider, drawing, glass, events); `input.rs` routes the top-edge swipe to it in Folio; Folio's `shadefeed.py` builds and sends the contents and handles `shade_action`.

**Tech Stack:** Rust (duo-wc), Python 3.13 (Folio).

**Spec:** `docs/superpowers/specs/2026-11-21-folio-shade-rust-design.md`

## Global Constraints

- Nothing on the pull's path in Python: the contents are in duo-wc before the pull.
- `set_shade` is a trusted request; `shade_action` events go to trusted subscribers only (`ipc::broadcast_trusted`): notification text is not for apps.
- The shade only when Folio is the shell (`folio_shell()`); never while locked (the lock screen shows no shell surface).
- Glass: Slab over the blur behind (crate::blur, its own instance).
- `cargo fmt`, `clippy -D warnings`, ruff, English, `check-personal-data`, the commit trailer.

## Review Focus

1. A notification arriving while the shade is open: the list changes without a jump of the finger's place or a stale hit area (Task 1/4: contents replaced as a whole, views rebuilt each frame).
2. Many notifications: the list scrolls and clamps; the media card stays reachable (Task 2: `notes_scroll_clamps`).
3. The shade pulled while the dock or the keyboard is up: the shade is in front; the dock goes away (Task 4).
4. Folio restarting while the shade is open: duo-wc closes it (no contents: nothing drawn) (Task 4: `no_contents_draws_nothing`).
5. A pull with the phone turned during it: closes cleanly (layout key, as the dock).

---

### Task 1: The contents (`shademodel.rs`)

**Files:** Create `compositor/duo-wc/src/shademodel.rs`.

**Produces (contents built in Rust from `shadeinfo::Readings` and the notification list):** `pub struct Tile { key, icon, label, on, available, accent }`, `pub struct Setting { key, title, subtitle, on, available, accent }`, `pub struct Note { id: u32, app, summary, body, time, icon: Option<String>, actions: Vec<(String, String)> }`, `pub struct Player { title, playing, progress: f64 }`, `pub struct Contents { time, date, quick: Vec<Tile>, settings: Vec<Setting>, notes: Vec<Note>, player: Option<Player>, brightness: Option<u32>, auto: Option<bool> }`; `pub fn parse(v: &serde_json::Value) -> Option<Contents>` (field by field, caps: 50 notes, 3 actions, strings cut to 200 chars); `pub enum Face { Notes, Settings }`; `pub fn face(panel: &str, panels: &[String], stacked: bool) -> Face` (shademodel.py's shade_face); `pub fn columns(w: f64, h: f64) -> u32` (4 if w > h else 2); `pub fn staged(raw: f64, index: usize, of: usize) -> f64` (the chain's stretch, as drawer.rs).

- [ ] Tests: `parses_and_caps`, `faces_as_folio_had_them` (side by side notes/settings, stacked settings upper, one panel notes), `columns_by_shape`, `the_chain_fills_the_upper_then_the_lower`.
- [ ] RED, implement, GREEN, commit `duo-wc: the shade's contents`.

### Task 2: What the shade draws (`shadeview.rs`)

**Files:** Create `src/shadeview.rs`.

**Produces:** `pub enum Hit { Tile(String), Setting(String), Note(u32), Dismiss(u32), Action(u32, String), Clear, Gear, Brightness, Auto, PlayPause, Below, Body }`; `pub fn view(c: &Contents, face: Face, size: (f64, f64), single: bool, scroll: f64, icon_key: &dyn Fn(&str) -> String) -> View { items: Vec<Item>, list: Vec<Item>, list_clip: Rect, hits: Vec<(Rect, Hit)>, list_height: f64 }` (output-local, the whole panel; list = the notes and the media card, scrolled); `pub fn slider_value(rect: Rect, x: f64) -> u32` (1..100).

- [ ] Tests: `notes_face_has_icons_cards_and_clear`, `settings_face_has_brightness_and_tiles` (4 across wide), `notes_scroll_clamps` (list_height vs clip), `empty_says_no_notifications`, `hits_reach_dismiss_and_actions`, `slider_maps_x_to_percent`.
- [ ] RED, implement, GREEN, commit `duo-wc: what the shade draws`.

### Task 3: Symbolic icons tinted (`appicons.rs`)

- [ ] `IconKey` gains `tint: Option<[u8; 3]>`; `pub fn tint(pixels: &mut [u8], rgb: [u8; 3])` (premultiplied BGRA: colour from alpha). Test `tint_keeps_alpha_and_colours_it`. The dock passes `tint: None`. Commit with Task 4.

### Task 4: The live shade (`shadestate.rs`, ipc, input, render)

**Files:** Create `src/shadestate.rs`; modify `src/state.rs` (field `shade`), `src/lib.rs` (loop: `shade_update`), `src/ipc.rs` (`SetShade { contents: Value }` trusted), `src/input.rs` (top-edge swipe in Folio → `shade_pull`/`shade_release`; touches while open → `shade_touch_*`; back closes), `src/drawer.rs` (`for_edge(Top)` → None), `src/backend.rs` + `state.rs` scene (shade elements first in the osk list; its glass), `src/dockstate.rs` (shade open puts the dock away), `src/handle.rs` (no handle while open).

**Produces (on DuoWc):** `set_shade_contents(Value)`, `shade_pull(output, travel, panel_h)`, `shade_release(output, panel_h)`, `shade_again(output)`, `shade_close(why)`, `shade_open() -> bool`, `shade_takes(output, at)`, `shade_touch_down/motion/up/cancel`, `shade_update()`, `Shade::elements(renderer, output)`, `Shade::blur_area(output)`; events `{"event":"shade_action","action": "tile"|"setting"|"open"|"dismiss"|"action"|"clear"|"settings"|"brightness"|"auto"|"player", ...}` and `{"event":"shade","state":"opening"|"open"|"closed"}` (trusted).

- [ ] Tests (pure helpers): `no_contents_draws_nothing`, `a_tap_below_closes`.
- [ ] check + test; phone: pull stacked and side by side, tap a tile, dismiss a test notification, slider, second pull on one panel, back.
- [ ] Commit `duo-wc: the shade drawn and driven by duo-wc`.

### Task 4b: The readings in Rust (`shadeinfo.rs`)

Pure parsers (tests): `wpa_status_ssid`, `mmcli_data` (state, tech, data on), `busctl_player` (title, playing, progress), `conf_flag` (`auto = on`, `auto_rotate = on`); a worker thread polling every 3 s while lit (and at once after a switch) sending `Readings` through a calloop channel; `switch(key)` spawning the helper / writing the LED / gsettings / busctl.

### Task 5: The notification service feeds it; Folio's GTK shade goes (no Python shade code)

**Files:** duo-shell `notifications.py` (send the list on change: `notifystore.shade_list(notes) -> list[dict]`, pure, tested), `main.py` (handle `shade_action` open / dismiss / action / clear); Folio `app.py` (the pen event; remove ShadeView, the shade layer, its drawer events), `drawerviews.py`, `tests/gtk_drawers.py`.

### Task 6: Docs, install, try, commit

- [ ] READMEs (duo-wc, duo-folio), CHANGELOG; install duo-wc, duo-folio (+enable); phone checks of Task 4; `check-personal-data`; commit.
