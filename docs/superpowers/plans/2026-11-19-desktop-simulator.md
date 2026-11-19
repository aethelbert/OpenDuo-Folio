# Desktop Simulator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Run today's duo-wc and duo-shell in one window on a Linux desktop: both panels side by side with the hinge gap, the mouse as a finger, a control panel for postures, rotation, the power key and the hinge gap.

**Architecture:** A cargo feature `windowed` (off by default) adds a module `src/sim/` to duo-wc: a winit window, two virtual outputs named `DSI-1` / `DSI-2`, each rendered with the existing `render::elements()` into its own offscreen texture and drawn into the window; mouse events go into the existing `input::touch_down/motion/up` as one touch device per panel. The DRM path is untouched in the default build; the windowed path hooks in only through `#[cfg(feature = "windowed")]` branches. A Python/GTK control panel and a launcher script live in `scripts/sim/`.

**Tech Stack:** Rust (duo-wc, Smithay at its pinned revision, its `backend_winit` feature), Python 3 + GTK 4 (control panel, as duo-shell), POSIX sh / bash (launcher).

**Spec:** `docs/superpowers/specs/2026-11-19-desktop-simulator-design.md`

## Global Constraints

- Default build unchanged: no refactor or moved code in the DRM path (`backend.rs` `Tty`, render/page-flip/power/wake; `lib.rs::run`'s libseat, udev, libinput start); only `#[cfg(feature = "windowed")]` additions where the windowed path hooks in.
- Every task passes, from `compositor/duo-wc`: `cargo test`, `cargo test --features windowed`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features windowed -- -D warnings`, `cargo fmt --check`.
- Output names `DSI-1` (left) and `DSI-2` (right); mode 1344x1892 each; the output scale is duo-wc's configured scale (default 2.5), as on the phone.
- Hinge gap in the window = `crate::layout::HINGE_GAP_PX` × the window scale.
- Window scale default 0.5, set with `--sim-scale N` (0.25–1).
- New Rust code is MIT (duo-wc's license); Python follows `shell/duo-shell/ruff.toml` (ruff 0.17.5 format + check); shell scripts pass shellcheck (`scripts/lint-services`).
- English only; no Microsoft names, logos, icons or fonts; no personal data (`scripts/check-personal-data` before every commit).
- Commit subjects `component: what changed`, body says why and what was tested, trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Docs claim only what was tested; nothing here is tested on a phone, and the docs say so.
- Never run adb, fastboot, or anything against a connected phone.

## Review Focus

1. **Host window resized or on a scaled KDE display** → the panels stay fitted and the cursor still hits the right point; pinned by `layout::tests::hit_follows_window_size` (Task 1).
2. **Mouse leaves the window or the button is released outside it mid-drag** → the finger is lifted (`touch_up`), no stuck touch; pinned by `touchmap::tests::leave_lifts_finger` (Task 4).
3. **Drag across the hinge gap** → up on the first panel when the cursor leaves it, down on the second when it enters, nothing while over the gap; pinned by `touchmap::tests::drag_across_hinge` (Task 4).
4. **A system service the shell expects is missing on the PC (ModemManager, sensors)** → the shell keeps running; pinned by the launcher's smoke check (Task 7, Step 5).
5. **A second launch, or a stale socket from a crashed run** → each run gets a fresh private runtime directory and a second launch says one is running; pinned by Task 7, Step 6.

---

### Task 1: Window geometry (pure)

**Files:**
- Create: `compositor/duo-wc/src/sim/mod.rs`, `compositor/duo-wc/src/sim/layout.rs`
- Modify: `compositor/duo-wc/Cargo.toml` (feature `windowed = ["smithay/backend_winit"]`, plus any Smithay renderer feature winit needs), `compositor/duo-wc/src/lib.rs` (`#[cfg(feature = "windowed")] pub mod sim;`)

**Interfaces:**
- Produces: `sim::layout::WindowLayout::new(panel: (i32, i32), gap: i32, scale: f64) -> WindowLayout`; `WindowLayout::fit(window: (i32, i32), panel, gap) -> WindowLayout` (largest scale that fits, bezel included); `.window_size() -> (i32, i32)`; `.panel_rect(index: usize) -> (f64, f64, f64, f64)` (x, y, w, h in window pixels, index 0 = DSI-1); `.hit(pos: (f64, f64)) -> Option<Hit>`; `pub struct Hit { pub panel: usize, pub fx: f64, pub fy: f64 }` (fx, fy in 0..=1 within the panel, the form `input::touch_down` takes); `pub const PANEL: (i32, i32) = (1344, 1892)`; `pub const BEZEL: i32 = 24` (window px at any scale).

- [ ] **Step 1: Write failing tests in `sim/layout.rs`**
  - `panels_side_by_side`: `WindowLayout::new(PANEL, 40, 0.5)`; panel 0 at x = BEZEL, panel 1 at x = BEZEL + 672 + 20; both 672×946; `window_size() == (2*BEZEL + 672 + 20 + 672, 2*BEZEL + 946)`.
  - `hit_maps_to_fractions`: the centre of panel 1 → `Some(Hit { panel: 1, fx: 0.5, fy: 0.5 })`; a point in the gap → `None`; a point on the bezel → `None`.
  - `hit_follows_window_size`: `WindowLayout::fit((1000, 700), PANEL, 40)` gives `window_size()` within (1000, 700) and `hit` at each panel's centre gives fx = fy = 0.5.
- [ ] **Step 2:** `cargo test --features windowed sim::layout` → fails (not defined).
- [ ] **Step 3:** Implement `WindowLayout` (panels centred vertically, gap scaled, bezel fixed).
- [ ] **Step 4:** The Global Constraints check list passes.
- [ ] **Step 5:** Commit `duo-wc: window geometry for a desktop simulator (feature windowed)`.

### Task 2: Start without hardware, open the window, create the outputs

**Files:**
- Create: `compositor/duo-wc/src/sim/window.rs`
- Modify: `compositor/duo-wc/src/cli.rs` (gated `--windowed`, `--sim-scale`), `compositor/duo-wc/src/backend.rs` (gated: `Tty` constructible without a libseat session, `is_active()` true in that case), `compositor/duo-wc/src/lib.rs` (`run`: gated branch that skips libseat, `Tty::open_device`, udev and libinput, and calls `sim::window::init`)

**Interfaces:**
- Consumes: `sim::layout` (Task 1).
- Produces: `cli::Options { windowed: bool, sim_scale: Option<f64> }` (fields exist only with the feature); `sim::window::init(state: &mut DuoWc, loop_handle: &LoopHandle<DuoWc>, scale: Option<f64>) -> anyhow::Result<Vec<Output>>` returning the two outputs `DSI-1`, `DSI-2` (1344×1892, the configured scale, transform normal), already given to the same code path `lib.rs` uses for `tty.init_outputs` (mapped into the space, `state.outputs`); `pub struct Sim` (window, renderer, layout, per-panel `lit: bool`), stored in a gated `DuoWc.sim: Option<sim::Sim>` field.

- [ ] **Step 1: Failing tests in `cli.rs`** (gated): `parse_args(&["--windowed", "--sim-scale", "0.4"])` gives `windowed == true`, `sim_scale == Some(0.4)`; `--sim-scale 3` is an error; without the feature `--windowed` stays an unknown option (existing behavior).
- [ ] **Step 2:** Run → fail.
- [ ] **Step 3:** Implement the CLI fields; the gated `Tty` and `run` branch; `sim::window::init` (winit window titled `duo-wc simulator`, size from `WindowLayout`, the winit event source in the loop; window close ends the loop as SIGTERM does).
- [ ] **Step 4:** Global checks pass. Manual: `cargo run --features windowed -- --windowed` opens a dark window; in another terminal `WAYLAND_DISPLAY=<duo-wc's socket> wayland-info | grep -A3 wl_output` lists `DSI-1` and `DSI-2` at 1344×1892. Both outputs also appear in `duoctl get_outputs` with `DUO_WC_SOCKET` set.
- [ ] **Step 5:** Every remaining use of `tty.surfaces()` / `tty.device` listed in Task 3's audit is checked to be harmless with no device (returns early, logs), or gets a gated branch in Task 3.
- [ ] **Step 6:** Commit `duo-wc: windowed start with two virtual panels (feature windowed)`.

### Task 3: Draw both panels

**Files:**
- Create: `compositor/duo-wc/src/sim/draw.rs`
- Modify (gated branches only): `compositor/duo-wc/src/state.rs` (`queue_redraw`, `is_lit`/`shows_picture` checks near lines 806, 907–1002, 2890–2925), `compositor/duo-wc/src/input.rs:429`, `compositor/duo-wc/src/pointer.rs:771` — each asks `state.sim` for the panel's state when it is `Some`.

**Interfaces:**
- Consumes: `Sim`, `WindowLayout` (Tasks 1–2); `render::elements(...)`, `render::send_frames(state, output)`, `render::take_feedback(...)` (existing).
- Produces: `sim::draw::frame(state: &mut DuoWc)` (renders both outputs and presents the window; called on the winit redraw event and from the gated `queue_redraw`); `Sim::set_lit(name: &str, on: bool)`, `Sim::is_lit(name: &str) -> bool` used by the gated power branch (`set_power` on a simulated panel = drawn black, input ignored, as a dark panel on the phone).

- [ ] **Step 1: Failing test** in `sim/mod.rs`: `Sim` panel state — a new `Sim` reports both lit; `set_lit("DSI-2", false)` makes `is_lit("DSI-2")` false and leaves DSI-1 lit; an unknown name is a no-op.
- [ ] **Step 2:** Run → fail.
- [ ] **Step 3:** Implement `frame`: gather each output's inputs as `backend::render` does (overview plan, split plan, lock, ambient, carry, x11 popups) by calling the same `state` methods; `render::elements` into one `OutputDamageTracker` + offscreen `GlesTexture` per output, rendered with the output's transform so each texture is the panel's physical portrait picture, as the DRM path scans it out (the window always shows two upright portrait panels side by side; duo-wc's logical arrangement, stacked when both are turned, changes only what is drawn inside them); draw the window (bezel colour `backend::BACKGROUND`, each texture into `panel_rect`, a dark panel black); then `send_frames` and presentation feedback for each output. Keep animations ticking (redraw requested while `overview_animating()` / `carry_animating()`).
- [ ] **Step 4:** Global checks pass. Manual: a client (`foot` or `gnome-text-editor`, `WAYLAND_DISPLAY` set) shows on a panel; `duoctl place_window span` spans it across both with the gap; `duoctl set_power DSI-2 off` blacks out the right panel.
- [ ] **Step 5:** Commit `duo-wc: draw both simulated panels in the window`.

### Task 4: Mouse as a finger, keyboard

**Files:**
- Create: `compositor/duo-wc/src/sim/touchmap.rs`
- Modify: `compositor/duo-wc/src/sim/window.rs` (feed winit events through `touchmap` and the keyboard)

**Interfaces:**
- Consumes: `WindowLayout::hit` (Task 1); `input::touch_down(state, Some(name), slot, time, fx, fy)`, `touch_motion`, `touch_up`, `touch_frame`, `input::key_input(state, keycode, key_state, time)` (existing, `pub(crate)`).
- Produces: `sim::touchmap::TouchMap::default()`; `TouchMap::press(&mut self, hit: Option<Hit>) -> Vec<TouchOp>`, `.motion(hit: Option<Hit>) -> Vec<TouchOp>`, `.release() -> Vec<TouchOp>`, `.leave() -> Vec<TouchOp>`; `pub enum TouchOp { Down { panel: usize, slot: u32, fx: f64, fy: f64 }, Motion { slot: u32, fx: f64, fy: f64 }, Up { slot: u32 } }` (the window module turns each into the `input::` call, then `touch_frame`).

- [ ] **Step 1: Failing tests in `sim/touchmap.rs`:**
  - `tap`: press on panel 0 at (0.2, 0.3) → `[Down{panel:0, ..}]`; release → `[Up{..}]` with the same slot.
  - `drag_across_hinge`: press on panel 0; motion to panel 0 → `[Motion]`; motion to `None` (gap) → `[Up]`; motion to panel 1 → `[Down{panel:1, ..}]` with a new slot; release → `[Up]`.
  - `leave_lifts_finger`: press, then `leave()` → `[Up]`; a later `release()` → `[]`.
  - `motion_without_press_is_nothing`: motion → `[]`.
- [ ] **Step 2:** Run → fail.
- [ ] **Step 3:** Implement `TouchMap`; wire it in `window.rs` (left button only; cursor-left and window-unfocused events call `leave`); keyboard events from winit go to `input::key_input` with their evdev keycodes, so Ctrl+Alt+Backspace (duo-wc's `is_quit`) and typing work. A dark panel ignores touches as on the phone (the existing `input::` code decides).
- [ ] **Step 4:** Global checks pass. Manual: tapping and dragging in a client work; the bottom-edge swipe and the back swipe do what they do on the phone; a window dragged by its top across the hinge lands on the other panel.
- [ ] **Step 5:** Commit `duo-wc: the mouse as a finger in the simulator`.

### Task 5: Simulator power key

**Files:**
- Modify (gated): `compositor/duo-wc/src/ipc.rs` (a `Request::SimPowerKey { press: String }` variant, `"request":"sim_power_key"`, `press` = `short` | `long`, class privileged; dispatch calls `input::key_input` with `KEY_POWER + XKB_OFFSET` pressed then released — `long` releases after the hold time `power::PowerKey` counts as long), `compositor/duo-wc/dist/duoctl` (`duoctl sim_power_key short|long` in the usage text, marked "simulator builds only")

**Interfaces:**
- Produces: control request `{"request":"sim_power_key","press":"short"|"long"}` → `{"ok":{}}`; unknown `press` → an error reply.

- [ ] **Step 1: Failing tests in `ipc.rs`** (gated): the JSON above parses to `SimPowerKey`; `"press":"twice"` is rejected; the request's class is privileged; in the default build `sim_power_key` is an unknown request (existing behavior for unknown names).
- [ ] **Step 2:** Run → fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Global checks pass. Manual: `duoctl sim_power_key short` turns both panels dark and again lights them, as the power key does on the phone; `long` logs "long presses are not bound".
- [ ] **Step 5:** Commit `duo-wc: sim_power_key control request (feature windowed)`.

### Task 6: Control panel

**Files:**
- Create: `scripts/sim/duo-sim-panel` (Python 3 + GTK 4), `scripts/sim/simpanel.py` (the request building, no GTK), `scripts/sim/tests/test_simpanel.py`, `scripts/sim/ruff.toml` (a copy of `shell/duo-shell/ruff.toml`)

**Interfaces:**
- Consumes: control requests `set_posture` (the names duo-posed sends), `set_rotation`, `set_hinge_gap`, `sim_power_key` (Task 5), `get_state`.
- Produces: `simpanel.posture(name: str) -> dict`, `simpanel.rotation(output: str, degrees: int) -> dict`, `simpanel.hinge_gap(on: bool) -> dict`, `simpanel.power(press: str) -> dict` (each returns the request object; `ValueError` for anything the compositor would refuse), `simpanel.send(sock, request: dict) -> dict` (one JSON line out, one reply line in, the `duoctl` framing).

- [ ] **Step 1: Failing tests:** `posture("tent")` is `{"request": "set_posture", "posture": "tent"}` (and the same for each posture duo-posed sends, read from `sensors/duo-posed`); `rotation("DSI-1", 90)` is the documented request; `rotation("DSI-3", 90)` and `rotation("DSI-1", 45)` raise `ValueError`; `power("long")` is `{"request": "sim_power_key", "press": "long"}`; `send` against a socketpair writes one line and returns the parsed reply.
- [ ] **Step 2:** `cd scripts/sim && python3 -m unittest discover -s tests` → fail.
- [ ] **Step 3:** Implement `simpanel.py` and the window: posture buttons (book, tent, folded back, closed), a rotation selector per panel, power key short / long, hinge gap switch, and a line showing `get_state`'s pose and posture after each request. It connects with the trusted control connection the session gives it (`DUO_WC_TRUST_FD`, as `duoctl` does), falling back to `$DUO_WC_SOCKET`.
- [ ] **Step 4:** Tests and ruff pass. Manual: each button changes the simulator as the matching `duoctl` command does.
- [ ] **Step 5:** Commit `sim: a control panel for the desktop simulator`.

### Task 7: Launcher, session, profile

**Files:**
- Create: `scripts/sim/duo-sim` (launcher), `scripts/sim/sim-session` (modelled on `compositor/duo-wc/dist/session`, without phone paths), `scripts/sim/README.md`

**Interfaces:**
- Consumes: `duo-wc --windowed` (Tasks 2–5), `duo-sim-panel` (Task 6), the repo's `shell/duo-shell/duo-shell` and `compositor/duo-wc/dist/duoctl`.
- Produces: `scripts/sim/duo-sim [--fresh] [--sim-scale N] [--no-build]`.

- [ ] **Step 1:** The launcher checks the host first and names what is missing with the package to install on Arch/CachyOS: `gtk4-layer-shell`, `python-gobject`, `libadwaita`, `dbus` (`dbus-run-session`), `cargo`; optional `foot`, `squeekboard` or `phosh-osk-stub` (no on-screen keyboard without them: a warning, not a stop).
- [ ] **Step 2:** It builds `cargo build --features windowed` (unless `--no-build`), makes a fresh private runtime directory (`mktemp -d` under `$XDG_RUNTIME_DIR`, removed at exit), a profile folder `~/.local/share/duo-sim/profile` (wiped by `--fresh`) with `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` inside it, and runs everything under `dbus-run-session` so no D-Bus name of the host session is taken.
- [ ] **Step 3:** `sim-session` (run by duo-wc as its session command) starts the shell from the repository (`PYTHONPATH` to `shell/duo-shell`) and the control panel through `duoctl exec-trusted`, and the on-screen keyboard if present; keeps the shell running as `dist/session` does; writes `session.env` into the private runtime directory for starting apps from a terminal (`. $RUN/session.env; gnome-text-editor &`).
- [ ] **Step 4:** shellcheck and `scripts/lint-services scripts/sim` pass.
- [ ] **Step 5: Smoke check (Review Focus 4):** `scripts/sim/duo-sim`, then after 15 s the duo-shell process is still running and `duoctl get_state` answers; the host's `busctl --user list | grep -c org.freedesktop.Notifications` is unchanged from before the launch.
- [ ] **Step 6: Second launch (Review Focus 5):** a second `scripts/sim/duo-sim` while one runs prints that one is running (a lock file in the profile) and exits non-zero; after the first one is killed with SIGKILL, a new launch starts cleanly.
- [ ] **Step 7:** Commit `sim: launcher and session for the desktop simulator`.

### Task 8: Proof and documentation

**Files:**
- Modify: `compositor/duo-wc/README.md` (a short "Desktop simulator" section pointing to `scripts/sim/README.md`), `CHANGELOG.md` ("Unreleased": the simulator, not tested on a phone)
- Create: `docs/superpowers/proof/2026-11-19-simulator/*.png`

- [ ] **Step 1:** Run the simulator and save screenshots (the window only): book posture with both status bars and the home screen; the app grid open; an app spanned across the hinge; tent posture; the control panel.
- [ ] **Step 2:** The aarch64 build is unchanged: `compositor/duo-wc/build-aarch64.sh check` passes (the default build, in Docker).
- [ ] **Step 3:** `scripts/sim/README.md` says how to install the host packages, run, start apps into it, what is simulated, what is missing (telephony, Android apps, real sensors, pen), and that the windowed backend is not tested on a phone.
- [ ] **Step 4:** `scripts/check-personal-data`; commit `sim: proof screenshots and docs for the desktop simulator`.
