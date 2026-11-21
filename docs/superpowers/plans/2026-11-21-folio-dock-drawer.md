# Folio dock and app drawer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** duo-wc draws and drives Folio's dock (pinned + open apps along the handle edge) and its compact app drawer window, reads the apps and icons itself and starts apps with `gio launch`; Settings edits the dock's settings; Folio's Python app menu goes.

**Architecture:** Pure Rust modules (settings, app list, icon lookup, dock and drawer geometry, views) under `compositor/duo-wc/src/`, unit-tested without Smithay; one stateful module `dockstate.rs` (`impl DuoWc`) for showing, touches, drawing and launching; the edge-swipe code in `input.rs` calls it. A shared painter (`paint.rs`) draws boxes, text and images for the keyboard and the dock alike.

**Tech Stack:** Rust 1.100 (duo-wc-cross:trixie), Smithay (pinned rev), fontdue, png, **resvg** (new), Python 3.13 + GTK 4 / libadwaita for Duo Settings.

**Spec:** `docs/superpowers/specs/2026-11-21-folio-dock-drawer-design.md`

## Global Constraints

- Everything Folio draws and the user touches is duo-wc's (Rust); no Python on the swipe-to-dock, drawer-drawing or tap-to-launch path.
- Rasterising icons never runs on the compositor thread (worker thread + calloop channel); a placeholder (rounded square, Folio Raised `#263152`) until ready.
- The drawer never fills the display: a margin all round (at most ~90 % of each dimension).
- Stacked: one drawer window over both panels in a device space that includes the hinge (`layout::HINGE_GAP_PX` physical, `/ scale` logical, whatever the layout's own gap setting); **at rest no row sits under the hinge**. Side by side: the drawer on the panel swiped on.
- Dock: stacked down the right edge of both panels, side by side along the bottom, centred on the hinge and skipping it; pinned, a divider, open apps (most recent first, not already pinned) with a dot, the drawer button last; oldest open apps dropped first when full.
- Over an app the carry is exactly today's; the dock shows only when the finger lifts before `windrag::SWIPE_HOME_SHARE` with no other target. On the home screen the dock and then the drawer follow the finger and settle with `drawer::settles_open` (`OPEN_SHARE` 0.35, `FLING` 1.2).
- Settings: `$XDG_CONFIG_HOME/duo-folio/dock.json`, `{"v":1,"pinned":[...],"grid":{"stacked":{"columns","rows"},"side":{"columns","rows"}},"icon_size":"small"|"medium"|"large","labels":bool,"shape":"app"|"squircle"|"circle","hidden":[...]}`; re-read on mtime change; written atomically.
- Icon shapes: "app" untouched; "squircle"/"circle": icon scaled to ~70 % onto a plate of that shape in Folio Paper (`#F7F4EC`), never cut.
- Icon sizes (logical px): dock 40; drawer small 40 / medium 48 / large 56; labels 12 px, one line, ellipsis.
- Launch through `gio launch <path>` with the session's app environment (session.env + `/etc/environment.d/*duo2*.conf`), an XDG activation token and duo-wc's launch hint for the panel.
- Only when Folio is the shell (a `duo-folio-` layer exists); the classic shell is untouched.
- `cargo fmt --check`, `clippy --all-targets -D warnings`, `--locked`; ruff for Python; English only; no `Signed-off-by`; `scripts/check-personal-data` before each commit; commit trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. An app installed or removed while the drawer is closed: the next open shows the new list (Task 2: `rescans_when_a_directory_changes`).
2. A pinned app that was uninstalled: no empty slot, no crash; dropped from the dock (Task 4: `an_uninstalled_pinned_app_has_no_slot`).
3. A desktop file whose icon is missing or unreadable (bad SVG): a generic icon, never a panic (Task 3: `a_missing_or_broken_icon_falls_back`).
4. The phone turned or folded while the dock or drawer is up: it closes cleanly, no stale touch areas (Task 8: `layout_change_hides`).
5. Many apps and long names: names cut with an ellipsis, scrolling clamps at both ends (Task 5: `scroll_clamps`, Task 7: `long_names_are_cut`).

---

### Task 1: Dock settings (`dockprefs.rs`)

**Files:** Create `compositor/duo-wc/src/dockprefs.rs`; modify `src/lib.rs` (module list).

**Interfaces — Produces:**
- `pub enum IconSize { Small, Medium, Large }` with `fn px(self) -> f64` (40 / 48 / 56); `pub enum Shape { App, Squircle, Circle }`.
- `pub struct Grid { pub columns: u32, pub rows: u32 }`; `pub struct Prefs { pub pinned: Vec<String>, pub stacked: Grid, pub side: Grid, pub icon_size: IconSize, pub labels: bool, pub shape: Shape, pub hidden: Vec<String> }` (`Default`: stacked 5 x 8, side 4 x 6, Medium, labels true, App, nothing hidden, nothing pinned).
- `pub fn parse(text: &str) -> Prefs`, `pub fn to_json(p: &Prefs) -> String`, `pub fn path() -> PathBuf`, `pub fn mtime() -> Option<SystemTime>`, `pub fn load(installed: &dyn Fn(&str) -> bool) -> Prefs` (missing file: pinned seeded from `$XDG_CONFIG_HOME/duo-shell/dock.json` `pinned`, else the first four installed of `foot.desktop, org.gnome.Console.desktop, org.gnome.TextEditor.desktop, org.gnome.Nautilus.desktop, firefox-esr.desktop, firefox.desktop, org.gnome.Epiphany.desktop`), `pub fn save(p: &Prefs) -> std::io::Result<()>` (temp file + rename, keeps unknown keys of the file).

- [ ] **Step 1: Tests** in the module: `defaults_when_missing_or_bad` (`parse("")`, `parse("{\"grid\":7}")` give `Prefs::default()` values), `grids_per_posture_round_trip` (stacked 6x9, side 3x5 survive `to_json` → `parse`), `bad_fields_fall_back_one_by_one` (`"icon_size":"huge"` → Medium, `"columns":0` → that grid's default, columns clamped to 3..=8, rows to 3..=12), `seeds_pinned_from_the_classic_dock` (a temp XDG_CONFIG_HOME with `duo-shell/dock.json` `{"pinned":["a.desktop","gone.desktop"]}` and `installed` = only `a.desktop` → `["a.desktop"]`), `save_keeps_unknown_keys`.
- [ ] **Step 2:** `compositor/duo-wc/build-aarch64.sh test` — the new tests fail (module missing).
- [ ] **Step 3:** Implement with serde_json `Value` (field by field, so one bad field does not drop the rest).
- [ ] **Step 4:** `build-aarch64.sh test` passes.
- [ ] **Step 5:** Commit `duo-wc: the dock's settings (dock.json)`.

### Task 2: The app list (`apps.rs`)

**Files:** Create `src/apps.rs`.

**Interfaces — Produces:**
- `pub struct App { pub id: String, pub path: PathBuf, pub name: String, pub icon: Option<String>, pub keywords: Vec<String>, pub wm_class: Option<String>, pub exec: Option<String> }`.
- `pub fn data_dirs() -> Vec<PathBuf>` (`$XDG_DATA_HOME` or `~/.local/share`, then `$XDG_DATA_DIRS` or `/usr/local/share:/usr/share`).
- `pub fn parse_entry(id: &str, path: &Path, text: &str, lang: &str) -> Option<App>` (None for NoDisplay/Hidden/non-Application/`OnlyShowIn` without GNOME/`NotShowIn` with GNOME; `Name[ll_CC]`, then `Name[ll]`, then `Name`).
- `pub struct Apps { pub list: Vec<App> /* A to Z, case-insensitive */, stamps: Vec<(PathBuf, Option<SystemTime>)> }` with `pub fn scan(dirs: &[PathBuf], lang: &str) -> Apps` (desktop ID = path under `applications/` with `/` → `-`; first ID wins), `pub fn stale(&self) -> bool`, `pub fn get(&self, id: &str) -> Option<&App>`.
- `pub fn match_window(apps: &[App], app_id: &str) -> Option<String>` (`app_id + ".desktop"`, then `wm_class`, then case-insensitive id stem / exec basename).

- [ ] **Step 1: Tests**: `hidden_and_other_desktops_are_left_out`, `localised_name_falls_back`, `first_id_wins_across_dirs`, `a_to_z_ignoring_case`, `rescans_when_a_directory_changes` (temp dirs; add a file, touch mtime → `stale()` true, rescan lists it), `window_app_ids_match` (`org.gnome.Console` → `org.gnome.Console.desktop`; `firefox-esr` with `StartupWMClass=firefox-esr`; unknown → None).
- [ ] **Step 2:** fails; **Step 3:** implement (own small key=value parser of the `[Desktop Entry]` group; no crate); **Step 4:** passes; **Step 5:** commit `duo-wc: read the installed apps`.

### Task 3: App icons (`appicons.rs`, resvg)

**Files:** Create `src/appicons.rs`; modify `Cargo.toml` (`resvg = "0.45"`), `Cargo.lock`.

**Interfaces — Produces:**
- `pub fn candidates(name: &str, size_px: u32, themes: &[Theme], pixmaps: &Path) -> Vec<PathBuf>` (pure order: an absolute path as is; else each theme in `Inherits` order then hicolor, directories whose size range fits first (exact, then scalable, then nearest larger, then nearest smaller), `.svg` before `.png`; then `pixmaps/name.{svg,png}`).
- `pub struct Theme { pub root: PathBuf, pub dirs: Vec<ThemeDir>, pub inherits: Vec<String> }`, `pub fn load_theme(name: &str, data_dirs: &[PathBuf]) -> Option<Theme>` (parses `index.theme`).
- `pub fn rasterise(path: &Path, size_px: u32, shape: dockprefs::Shape) -> Option<Vec<u8>>` (premultiplied BGRA, `size_px` square; shapes per Global Constraints).
- `pub fn generic(size_px: u32, shape: Shape) -> Vec<u8>` (the fallback: `application-x-executable` from the theme if found, else a drawn rounded square).
- `pub struct IconWorker` with `pub fn new(handle: &LoopHandle<'static, DuoWc>) -> Self`, `pub fn request(&self, key: IconKey)`, and finished icons delivered to `DuoWc::dock_icon_ready(key, pixels)` via a calloop channel; disk cache in `$XDG_CACHE_HOME/duo-wc/icons/` named from a hash of (path, mtime, size, shape).
- `pub struct IconKey { pub app: String, pub size_px: u32, pub shape: Shape }`.

- [ ] **Step 1: Tests**: `exact_size_then_scalable_then_hicolor` (temp theme tree), `absolute_path_is_used_as_is`, `svg_is_rasterised_to_the_size` (a 16x16 SVG string written to a temp file → `rasterise(.., 48, App)` length `48*48*4`, centre pixel opaque), `circle_plate_leaves_corners_clear` (corner alpha 0, centre opaque, icon not cut: a red square SVG's corner colour appears inside the plate), `a_missing_or_broken_icon_falls_back` (missing path and `"<svg"` garbage → `rasterise` None, `generic` gives `size*size*4` bytes).
- [ ] **Step 2:** fails; **Step 3:** implement (resvg/usvg/tiny-skia; png crate for PNG; scale PNGs with tiny-skia); **Step 4:** passes; **Step 5:** commit `duo-wc: app icons from the theme (resvg)`.

### Task 4: The dock's model (`dockmodel.rs`)

**Files:** Create `src/dockmodel.rs`.

**Interfaces — Consumes:** `handle::Panel`, `handle::home_edge` semantics (edge per panel). **Produces:**
- `pub enum Slot { App { id: String, open: bool, pinned: bool }, Divider, Drawer }`.
- `pub const THICK: f64 = 60.0` (strip depth), `pub const FROM_EDGE: f64 = 22.0` (clear of the handle), `pub const PITCH: f64 = 52.0`.
- `pub fn items(pinned: &[String], open: &[String], installed: &dyn Fn(&str) -> bool, room: usize) -> Vec<Slot>` (open = most recent first, deduplicated; an open entry is a desktop ID from `apps::match_window`, or the window's raw app_id when nothing matched, drawn with the generic icon and named by it; pinned not installed skipped; when over `room`, open apps dropped from the oldest; the divider only when there are open apps).
- `pub fn room(panels: &[handle::Panel], gap: f64) -> usize`.
- `pub fn place(panels: &[handle::Panel], gap: f64, slots: &[Slot]) -> Vec<(usize, String, Rect)>` (slot index, output, output-local rect; one strip centred on the hinge in a device line of `len1 + gap + len2`, a slot never overlapping the gap: one that would is pushed past it; one panel: centred on its edge) and `pub fn strip(panels, gap, count) -> Vec<(String, Rect)>` (the strip's background pieces per output).

- [ ] **Step 1: Tests**: `pinned_divider_open_then_drawer`, `open_already_pinned_is_not_twice` (pinned `a`, open `a` → one `App{open:true,pinned:true}`), `full_dock_drops_the_oldest_open`, `an_uninstalled_pinned_app_has_no_slot`, `stacked_strip_runs_down_the_right_edge_and_skips_the_hinge` (upper 0,0 757x538 Right; lower 0,538 757x538 Right; gap 26: every slot's local rect has `x == 757 - FROM_EDGE - THICK` region and none spans the hinge; the middle slots sit one each side), `side_by_side_along_the_bottom`, `one_panel_centred`.
- [ ] **Step 2–5:** fail, implement, pass, commit `duo-wc: the dock's items and places`.

### Task 5: The drawer's model (`drawermodel.rs`)

**Files:** Create `src/drawermodel.rs`.

**Interfaces — Produces:**
- `pub struct Space { pub panels: Vec<(String, Rect /* device */, Rect /* global */)>, pub gap: f64, pub stacked: bool }`; `pub fn space(panels: &[(String, Rect)], gap: f64) -> Space` (order by y when stacked, else by x; device space puts the second panel after the first plus `gap`).
- `pub fn to_local(space: &Space, r: Rect) -> Vec<(String, Rect, Rect)>` (output, local rect, local clip) and `pub fn to_device(space: &Space, output: &str, x: f64, y: f64) -> Option<(f64, f64)>`.
- `pub struct Layout { pub window: Rect, pub search: Rect, pub content: Rect, pub columns: u32, pub cell: (f64, f64), pub pitch: f64 }` (device px) and `pub fn layout(space: &Space, on: &str, grid: dockprefs::Grid, icon: f64, labels: bool) -> Layout` (margin 16 px; corner radius from Folio, 24; search 44 high; stacked: row spacing at least `gap + 8`, the window placed so that at scroll 0 the hinge falls between two rows; side by side: centred on panel `on`).
- `pub fn cells(l: &Layout, count: usize, scroll: f64) -> Vec<(usize, Rect)>` (visible cells, device px), `pub fn max_scroll(l: &Layout, count: usize) -> f64`, `pub fn rest(l: &Layout, count: usize, scroll: f64) -> f64` (nearest whole-row offset, clamped).
- `pub fn search(apps: &[apps::App], hidden: &[String], query: &str) -> Vec<usize>` (empty query: all but hidden; else every word in name or keywords, case- and accent-insensitive, hidden included).
- `pub enum Edit { None, Changed, Enter }` and `pub fn apply_keys(query: &mut String, events: &[(u32, bool)], label: &dyn Fn(u32, bool) -> Option<String>) -> Edit` (Shift tracked within `events`; Backspace pops a char; Enter → `Edit::Enter`).

- [ ] **Step 1: Tests**: `stacked_rows_never_rest_under_the_hinge` (for scroll in `0..=max_scroll` step 1 px, `rest()` results: no cell intersects the hinge band), `side_by_side_window_on_the_swiped_panel_with_margin`, `window_never_fills_the_display` (12x12 large grid clamps to ≤ 90 %), `scroll_clamps` (`rest(-50)` = 0, `rest(1e6)` = `max_scroll`), `search_matches_words_and_keywords` (`"text ed"` finds Text Editor; `"é"` matches `e`; hidden app found only with a query), `keys_edit_the_query` (`a`, Shift+`b`, Backspace, Enter → `"a"`, then `Edit::Enter`), `to_local_splits_across_the_hinge`.
- [ ] **Step 2–5:** fail, implement, pass, commit `duo-wc: the drawer's window, grid and search`.

### Task 6: A shared painter (`paint.rs`)

**Files:** Create `src/paint.rs`; modify `src/fkview.rs` (`pub use crate::paint::Item`), `src/fkstate.rs` (`Osk::elements` uses the painter).

**Interfaces — Produces:**
- `pub enum Item { Box { rect, radius, fill: Rgb, alpha: f32, edge: Option<(f64, Rgb)> }, Text { rect, text, size, colour, clip: Option<Rect> }, Image { rect: Rect, key: String, clip: Option<Rect> } }` (keyboard code constructs `Text` with `clip: None`).
- `pub struct Painter` (`gfx`, fonts, text cache, image cache) with `pub fn set_image(&mut self, key: &str, pixels: &[u8], size: (i32, i32))`, `pub fn has_image(&self, key: &str) -> bool`, `pub fn elements(&mut self, renderer: &mut GlesRenderer, prefix: &str, items: &[Item], scale: f64) -> Vec<Element>` (front first; clipping via the buffer's source rectangle).

- [ ] **Step 1:** The keyboard's existing tests are the guard: `build-aarch64.sh test` and `check` pass before the change.
- [ ] **Step 2:** Move the drawing loop from `Osk::elements` into `Painter::elements`; add `Image` and clipping.
- [ ] **Step 3:** `build-aarch64.sh check` and `test` pass; install on the phone and look at the keyboard once (no visible change).
- [ ] **Step 4:** Commit `duo-wc: one painter for the keyboard and the dock`.

### Task 7: The views (`dockview.rs`)

**Files:** Create `src/dockview.rs`.

**Interfaces — Consumes:** Tasks 1, 4, 5, 6. **Produces:**
- `pub enum Hit { App(String), Drawer, Search, Outside, MenuPin(String), MenuUnpin(String), MenuHide(String) }`.
- `pub fn dock(slots: &[(usize, String, Rect)], items: &[dockmodel::Slot], strip: &[(String, Rect)], output: &str, icon_key: &dyn Fn(&str) -> String) -> (Vec<paint::Item>, Vec<(Rect, Hit)>)`.
- `pub fn drawer(space: &drawermodel::Space, l: &drawermodel::Layout, apps: &[&apps::App], scroll: f64, query: &str, prefs: &dockprefs::Prefs, output: &str, icon_key: &dyn Fn(&str) -> String) -> (Vec<paint::Item>, Vec<(Rect, Hit)>)` (output-local; window Slab `#1B2440` radius 24 with a soft shadow, search field Raised with the query or "Search apps" in Mist `#A3ADC2`, labels 12 px when on).
- `pub fn menu(at: Rect, app: &str, pinned: bool, in_drawer: bool) -> (Vec<paint::Item>, Vec<(Rect, Hit)>)`.
- `pub fn hit(hits: &[(Rect, Hit)], x: f64, y: f64) -> Hit` (`Outside` when none).

- [ ] **Step 1: Tests**: `long_names_are_cut` (a 60-character name gives a `Text` whose text ends with `…` and fits the cell), `labels_off_draws_no_text`, `menu_offers_unpin_for_pinned`, `hits_are_where_the_icons_are`, `open_apps_get_a_dot`.
- [ ] **Step 2–5:** fail, implement, pass, commit `duo-wc: what the dock and the drawer draw`.

### Task 8: The dock in duo-wc (`dockstate.rs`, render, launching)

**Files:** Create `src/dockstate.rs`, `dist/duo-wc-launch`; modify `src/state.rs` (field `pub dock: crate::dockstate::Dock`), `src/backend.rs` and `state.rs` `scene_elements` (dock elements after the keyboard's in the `osk` list, so the keyboard stays in front), `src/handle.rs` (`pub fn folio_shell(&self) -> bool`, used by `handle_plan`), `install.sh` (install `duo-wc-launch` to `/usr/local/lib/duo-wc/`).

**Interfaces — Produces (on `DuoWc` unless noted):**
- `pub struct Dock` (prefs, prefs mtime, `apps::Apps`, `IconWorker`, `Painter`, the shown state per output, the drawer's `Spring` and scroll, the query, the menu, touches, the layout key).
- `pub fn dock_show(&mut self, output: &str)` (springs in), `pub fn dock_pull(&mut self, output: &str, travel: f64, panel_h: f64)` (dock, then the drawer past the dock's depth, following the finger), `pub fn dock_release(&mut self, output: &str, velocity: f64)` (`drawer::settles_open`), `pub fn dock_hide(&mut self, why: &str)`, `pub fn drawer_open(&mut self, output: &str)`, `pub fn drawer_close(&mut self, why: &str)`, `pub fn dock_up(&self) -> bool`.
- `pub fn dock_takes(&self, output: &str, at: Point<f64, Logical>) -> bool`, `pub fn dock_touch_down/motion/up/cancel` (same shapes as the keyboard's `osk_touch_*`): tap launches or brings forward; hold (`gesture::HOLD_MS`) opens the menu; drag along the dock reorders pinned apps (saved); vertical drag in the drawer scrolls with momentum and rests with `drawermodel::rest`; a touch outside closes and is swallowed.
- `pub fn dock_elements(&mut self, renderer: &mut GlesRenderer, output: &Output) -> Vec<Element>`.
- `pub fn dock_icon_ready(&mut self, key: IconKey, pixels: Vec<u8>)`.
- `pub fn dock_launch(&mut self, app: &str, output: &str)`: spawn `/usr/local/lib/duo-wc/duo-wc-launch <path>` with `XDG_ACTIVATION_TOKEN` from `activation_state.create_external_token`, set `launch_hint` for `output` (as `expect_window`), reap the child; close the drawer and the dock. An open app: `activate` its most recent window (restoring a set-aside one).
- `pub fn dock_typing(&self) -> bool` and `pub fn dock_keys(&mut self, events: &[(u32, bool)])` (Task 9 routes the keyboard here).
- `dist/duo-wc-launch` (POSIX sh, `set -eu`): `. /run/duo-wc/session.env`; `set -a`; source each readable `/etc/environment.d/*duo2*.conf`; `exec gio launch "$1"`.
- Hides on: a layout key change (outputs, rotation, lit panels), lock, ambient, overview opening.

- [ ] **Step 1: Tests** (pure helpers in the module): `layout_change_hides` (a `layout_key` of panels differing by rotation → the dock's `stale_for(key)` true), `velocity_from_samples`.
- [ ] **Step 2:** fails; **Step 3:** implement; wire rendering; `shellcheck dist/duo-wc-launch`.
- [ ] **Step 4:** `build-aarch64.sh check` + `test` pass; `duoctl` gains `dock show|hide|drawer` (admin) for testing.
- [ ] **Step 5:** Commit `duo-wc: the dock and the drawer, drawn and touched`.

### Task 9: Gestures and the keyboard (`input.rs`, `fkstate.rs`, `windrag.rs`, `drawer.rs`)

**Files:** modify `src/input.rs`, `src/windrag.rs`, `src/fkstate.rs`, `src/drawer.rs`.

**Interfaces — Consumes:** Task 8. **Produces:**
- `windrag::swipe_carry_shows_dock(target: Option<&Target>, own: &str, travel: f64, panel_h: f64, flicked: bool) -> bool` (over own panel, short of `SWIPE_HOME_SHARE`, not flicked).
- In the carry branch of `touch_up`: after `drag_up`, `if swipe_carry_shows_dock(..) { state.dock_show(&touch.output) }`.
- Bottom (home role) swipe with no carry window and `state.folio_shell()`: `SwipeTouch.dock = true`; motion → `dock_pull`; lift → `dock_release`; the `drawer::APPS` path goes (`drawer::for_edge(Bottom)` → None; `APPS` removed from `NAMESPACES`).
- `touch_down`: when `state.dock_up()`, `dock_takes` first (after the keyboard's button, before edge swipes); a back swipe closes the drawer, then the dock.
- `fkstate`: `osk_wanted` also when `self.dock_typing()` (on the drawer's panel; stacked the lower); `osk_type` routes to `dock_keys` while typing; no word tracking then.

- [ ] **Step 1: Tests**: `a_short_carry_over_its_own_panel_shows_the_dock` (`swipe_carry_shows_dock(None, own, 100.0, 800.0, false)` true; travel 200 false; other panel false; flicked false), existing windrag/gesture tests still pass.
- [ ] **Step 2–3:** fail, implement.
- [ ] **Step 4:** `build-aarch64.sh check` + `test`; on the phone (stacked and side by side, synthetic touches): short swipe over an app → dock; long → home; pause → overview; home screen swipe → dock then drawer; search typed with the keyboard; launch from both; record frame times while the dock follows the finger (with the icons cached and after `rm -r ~/.cache/duo-wc/icons`).
- [ ] **Step 5:** Commit `duo-wc: the swipe brings the dock, the drawer follows the finger`.

### Task 10: Settings page (Duo Settings)

**Files:** Create `shell/duo-settings/duosettings/dockprefs.py`, `shell/duo-settings/duosettings/dockpage.py`, `shell/duo-settings/tests/test_dockprefs.py`, `shell/duo-settings/tests/gtk_dock_page.py`; modify `duosettings/pages.py` (register `DockPage`).

**Interfaces — Produces:** `dockprefs.load(path=PATH) -> dict` (defaults as Task 1), `dockprefs.update(path=PATH, **changes) -> None` (only its keys, rest kept, temp + rename), `dockprefs.SIZES`, `dockprefs.SHAPES`. Page "Dock & apps": columns and rows for Stacked and for Side by side (spin rows 3–8 / 3–12), icon size, labels switch, icon shape, hidden apps (each installed app with a switch, from `Gio.AppInfo.get_all()` filtered by `should_show`).

- [ ] **Step 1: Tests**: `test_defaults_match_duo_wc`, `test_update_keeps_other_keys`, `test_bad_file_gives_defaults`.
- [ ] **Step 2–3:** fail, implement; GTK test renders the page (`tests/run-gtk.sh tests/gtk_dock_page.py`) and toggles one switch.
- [ ] **Step 4:** unittest + ruff pass.
- [ ] **Step 5:** Commit `duo-settings: Dock & apps page`.

### Task 11: Folio's Python app menu goes; docs; install and try

**Files:** modify `shell/duo-folio/duofolio/app.py`, `drawerviews.py` (remove `AppMenuView`, `_fill_apps`, the `duo-folio-apps` layer), `appmenu.py` (remove if unused), their tests; `compositor/duo-wc/README.md`, `shell/duo-folio/README.md`, `CHANGELOG.md`.

- [ ] **Step 1:** Remove the Python app menu and its tests; `python3 -m unittest discover -s tests` and ruff pass in duo-folio.
- [ ] **Step 2:** Docs: what the dock and drawer do, the settings file, what was tried on the phone and what was not.
- [ ] **Step 3:** Install duo-wc (guarded), duo-shell, duo-folio (+ enable), duo-settings on the phone; run the on-phone checks of Task 9 again end to end; screenshots stacked and side by side.
- [ ] **Step 4:** `scripts/check-personal-data`; commit `folio: the dock and the drawer replace the Python app menu`.
