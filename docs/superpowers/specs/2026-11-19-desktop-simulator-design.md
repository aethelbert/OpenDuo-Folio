# Desktop simulator for the Surface Duo 2 interface: design

Date: 2026-11-19. Status: draft, for approval.

## Intent

The owner wants to explore a new, Andromeda-inspired interface for OpenDuo
(phase 2, below) without flashing or even holding the phone during
development. Phase 1, this design: a simulator that runs **today's** OpenDuo
interface (the `duo-wc` compositor and the `duo-shell` clients, unmodified in
behavior) in a window on a Linux desktop, so that both panels, the hinge and
the gestures can be seen and used with a mouse and keyboard. Seeing the
current interface working there is the proof that the setup is right; the
same setup is then the development loop for phase 2.

The development machine: CachyOS (Arch-based), x86_64, KDE Plasma on Wayland,
one 2560x1600 laptop panel. Rust (cargo), Docker and GTK 4.24 are installed;
`gtk4-layer-shell` is in the distribution's repositories, not yet installed.

## Approaches considered

1. **A windowed backend for duo-wc (chosen).** A second display backend in
   the compositor draws both panels side by side, with the hinge gap, in one
   window on the host desktop; a small control panel drives the posture,
   rotation and power key over the compositor's existing control socket. Runs
   the real compositor and shell code natively on the PC; a code change is
   seen after a rebuild and restart, in seconds. Costs: a real change inside
   duo-wc (its DRM code is tied in at about 22 places by `crtc::Handle`), and
   the hardware it cannot have (sensors, pen, modem) is simulated or absent.
2. **A virtual machine.** OpenDuo built for x86_64 in QEMU with a two-head
   virtual GPU. Closer to the whole system, fewer compositor changes, but a
   slow loop (image rebuild and boot per change), two separate QEMU windows
   instead of one device with a hinge, and the compositor still needs changes
   for the virtual connectors' names.
3. **A mock-up app.** Rejected: it would not run the current interface, so it
   could not prove anything, and phase 2 would have to be written twice.

The owner picked 1.

## Goals

- One command on the PC opens a window that shows both 1344x1892 panels side
  by side in book posture, with the hinge gap between them, running the
  current duo-wc and duo-shell: both status bars, the home screen, the dock,
  the app grid, the quick menu, notifications.
- The mouse acts as a finger on the panel under it: taps, drags, the edge
  swipes (bottom, sides, top) and a drag across the hinge as the phone's
  stitched touch does. The keyboard types into the focused window.
- Ordinary Wayland apps from the host (for example `gnome-text-editor`,
  `foot`) can be started into the simulator and placed on a panel, on half a
  panel, or spanned, as on the phone.
- A control panel (a second small window) sets: the posture (book, tent,
  folded back, closed), each panel's rotation (0, 90, 180, 270), the power
  key (press, long press), the hinge gap (on, off). It sends the same
  control-socket requests `duo-posed` and the power-key handling send on the
  phone (`set_posture`, `set_rotation`, ...).
- The window fits the host screen: the panels are drawn scaled to fit (by
  default about half size), and the scale can be changed.
- The phone build is unchanged: the windowed backend is behind a cargo
  feature that is off by default, and the aarch64 build, its tests and the
  phone's behavior stay as they are. `cargo test` and clippy pass with and
  without the feature.

## Non-goals (phase 1)

- Telephony, the modem, SMS, mobile data, eSIM, GNSS, cameras, audio routing,
  Waydroid/Android apps, the real sensors, sleep and battery behavior.
- A pen with pressure and tilt (left for phase 2, where the pen-first home
  needs it; see "Later").
- Multi-touch gestures that need two fingers.
- Accurate performance or power figures.
- Building or booting a phone image.

## Anti-goals

- Changing what the phone does, or making the phone build depend on desktop
  libraries.
- Needing root, a VT switch, or logging out of the host desktop to run it.
- Touching the host's own session: the simulator's shell must not take over
  the host's notification daemon, screen saver or other D-Bus names (it runs
  on its own private session bus).
- A fork so far from upstream that its fixes can no longer be offered back:
  the windowed backend should be a self-contained addition that upstream
  could accept.

## Constraints and facts the builder needs

- duo-wc: Rust, Smithay pinned to one git revision, built today with
  `backend_drm`, `backend_egl`, `backend_gbm`, `backend_libinput`,
  `backend_session_libseat`, `backend_udev`. Smithay has a `backend_winit`
  feature (a nested window) at that revision.
- `src/backend.rs` (the `Tty` type: one DRM device, one `Surface` per
  connector, render and page-flip per CRTC, panel power and wake) and
  `src/lib.rs` (`run`: libseat session, `Tty::open_device`, udev hotplug,
  libinput) are where the hardware is opened; output state elsewhere is keyed
  by `crtc::Handle` (about 22 references across the source).
- Output names are part of the behavior: `DSI-1` (left) and `DSI-2` (right)
  appear in the configuration, laptop mode, glance panels and tests. The
  simulated outputs must use these names.
- Touch on the phone comes from libinput touch devices tagged with the output
  they belong to; the compositor already has a pointer path
  (`src/pointer.rs`, mouse or touchpad, click to focus). In the simulator the
  mouse must reach the **touch** path (the gestures are touch gestures), not
  only the pointer path.
- The control socket is `$XDG_RUNTIME_DIR/duo-wc.sock`; `dist/duoctl` (Python)
  is a client for it and documents the requests.
- The session script (`dist/session`) starts the shell and the on-screen
  keyboard through `duoctl exec-trusted` with a trust descriptor from duo-wc
  (fd 3), and assumes phone paths (`/run/duo-wc`, `/run/user/UID`,
  `/etc/environment.d/*duo2*.conf`). The simulator needs its own launcher
  that sets a private `XDG_RUNTIME_DIR` and a private D-Bus session and keeps
  the trust mechanism working.
- duo-shell: Python 3 with GTK 4, gtk4-layer-shell and libadwaita, written
  for Debian 13's Python 3.13. It talks to system services (NetworkManager,
  UPower, ModemManager, location, proximity); on the PC some exist, some do
  not. Missing services must leave the shell running (a status icon missing
  or empty is fine), never crash it.
- The repository's own rules (AGENTS.md, CONTRIBUTING.md): code standards per
  language (rustfmt, clippy `-D warnings`, ruff with the component's
  `ruff.toml`, shellcheck), English only, no personal data in commits
  (`scripts/check-personal-data`), docs say only what was tested.
- License: duo-wc is MIT, the shell GPL-3.0-or-later; new code follows the
  directory it lives in.

## Decisions

- **Where the work lives:** a fork of `Andy1210/OpenDuo`. Locally now, on a
  branch of the existing clone (`~/Build/SurfaceDuo2`); the GitHub fork is
  made by the owner when they want to publish. Upstream's `main` is merged in
  from time to time.
- **The window:** one host window holding both panels and the hinge gap,
  scaled to fit, drawn like the device (a dark bezel around the two panels is
  enough; no artwork of the real product). Each panel is a duo-wc output
  named `DSI-1` / `DSI-2` with the phone's mode (1344x1892) and the phone's
  scale setting, so layouts match the phone.
- **Input mapping:** left button = one finger on the panel under the cursor,
  across the hinge as one stitched drag; keyboard = the seat keyboard; a
  modifier (builder's choice) switches the mouse to the compositor's pointer
  path when a pointer is wanted.
- **The control panel:** a separate small window (Python + GTK 4, like the
  shell) talking to the control socket, so it needs no compositor code of its
  own and can grow in phase 2 (pen, notifications to inject, a fake battery).
- **One launcher:** a script (for example `scripts/sim/duo-sim`) builds if
  needed, starts duo-wc with the windowed backend, a private D-Bus session,
  the shell, the on-screen keyboard and the control panel, and stops them all
  together. Host packages it needs are listed and checked at the start.
- **Rotation and postures in the window** (builder-check answer, my call):
  the drawing stays upright, two portrait panels side by side, and a rotated
  panel shows its content turned inside its portrait frame, so the mouse
  maps to the phone's own touch coordinates. When duo-wc stacks the panels
  logically (both turned sideways, `layout::arrange`), the window still
  shows the two physical panels side by side; only what is drawn inside
  them changes, as on the real device. In tent, folded back and
  closed, a panel that duo-wc turns off is drawn black, as on the phone; the
  control panel shows which posture is set.
- **The power key** (builder-check answer, my call): a simulator-only
  control-socket request (for example `sim_power_key press|long`) that feeds
  the same path as the PMIC key in `input.rs` (`power::PowerKey`), compiled
  only with the windowed feature, so the protocol the phone ships is
  unchanged. A key in the simulator window (builder's choice) does the same.
  A long press does what it does on the phone today: nothing.
- **Its own home and settings** (builder-check answer, my call, from the
  "do not touch the host's session" anti-goal): the launcher gives the
  simulator its own profile directory (`HOME`, `XDG_CONFIG_HOME`,
  `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` under one folder, by
  default `~/.local/share/duo-sim/profile`, kept between runs, with an option
  to start fresh), so the shell's settings, dconf writes and the apps started
  in it never change the host desktop's. Apps in the simulator therefore do
  not see the host user's own settings and files.
- **Testing:** the windowed backend's own logic (layout of the two panels in
  the window, cursor-to-panel mapping across the hinge, scale) gets unit
  tests; the end-to-end proof is a run on the PC with screenshots of book
  posture, the app grid, a spanned app and tent posture.

- **No phone testing** (the owner's answer): nobody will try the changed
  compositor on a phone, so the windowed backend is **additive and
  cfg-gated**. The DRM path (`Tty`, the render, page-flip, power and wake
  code in `backend.rs`, the libseat/udev/libinput start in `lib.rs::run`)
  stays as it is in the default build: no refactor of it, no moved code,
  only `#[cfg(feature = "windowed")]` branches added where the windowed
  backend has to hook in. The test for "the phone build is unchanged" is
  that the default build's tests, clippy and the aarch64 container build
  pass, and that the diff to non-gated code is limited to what the hooks
  need. This makes the change harder for upstream to take as it is; that is
  accepted.

## Left to the builder

- How the windowed backend hooks in under the feature gate (for example
  synthetic `crtc::Handle` values for the two simulated outputs, or a
  gated enum around `Tty`), as long as the default build's code path is
  unchanged.
- How the two outputs are drawn into the one window (one renderer, each
  output rendered to an offscreen texture and placed, or another way).
- What panel power, wake and blackout do in the window (for example a panel
  turned off is drawn black).
- Which host packages to install and how the launcher finds them.
- The control panel's layout.

## Later: phase 2 (recorded, not designed here)

The owner's direction for the new interface, to be designed in its own
document once the simulator works:

- **Pen-first home screen**, after Andromeda's ink-first journal.
- **Gesture-led**, with no close buttons on windows: a drag handle at the
  bottom of each window (as on iOS and Android), split down the middle so
  each half can be grabbed on its own.
- **Swipe up from the bottom** always opens the app menu; **swipe up and
  hold** shows the open apps, tiled.
- **Status bar:** the clock and status icons on the top left, notification
  icons on the top right.
- **A Metro/Fluent visual style** like Andromeda's, with original artwork:
  no Microsoft names, logos, icons or fonts in the fork.
- Whether phase 2 keeps duo-wc and replaces duo-shell, or replaces duo-wc as
  well, is open.
