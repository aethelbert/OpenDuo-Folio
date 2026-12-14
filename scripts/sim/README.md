# The desktop simulator

OpenDuo's interface, duo-wc and duo-shell, running in a window on a Linux
desktop: both panels side by side with the hinge gap between them, the
mouse as a finger, a small control panel for what the phone's sensors and
keys would do. For working on the interface without the phone.

**Not the phone.** The simulator build of duo-wc (`--features windowed`)
has not been tested on a Surface Duo 2, and nothing here says how the phone
behaves. It runs the same compositor and shell code, so the layouts,
gestures, postures and the shell look as they do there; the hardware is
simulated or missing (below).

## Install (once)

Tried on CachyOS (Arch) with KDE Plasma on Wayland. You need Rust (cargo)
and these packages:

```sh
sudo pacman -S --needed gtk4-layer-shell python-pywayland python-gobject libadwaita
sudo pacman -S --needed squeekboard foot     # optional: on-screen keyboard, a terminal
```

`duo-sim` checks for them and names what is missing.

The lock screen's client (the PIN's keys, the emergency button) needs the protocols' files too,
`wayland-protocols`; without them `duo-sim` says so, and a locked simulator has nothing to get in
by: lock it only with them.

## Run

```sh
scripts/sim/duo-sim                 # builds duo-wc with the simulator, then runs it
scripts/sim/duo-sim --no-build      # without the cargo build
scripts/sim/duo-sim --sim-scale 0.4 # a smaller window (0.25..1; default 0.5)
scripts/sim/duo-sim --shell services # duo-shell's services alone, without Folio (the default)
scripts/sim/duo-sim --fresh         # start from an empty profile
```

Two windows open: **duo-wc simulator** (the two panels) and **Duo
simulator controls**. Closing the simulator window, Ctrl+C in the terminal,
or Ctrl+Alt+Backspace in the simulator ends it all.

- **Mouse:** the left button is a finger: tap, drag, swipe from the edges
  (up from the bottom, in from the sides, down from the top). A drag that
  crosses the hinge lifts on one panel and touches down on the other, as on
  the phone, for duo-wc to stitch into one drag. Only the left button: the
  right and middle buttons and the wheel do nothing, and there is no mode
  yet in which the mouse is a pointer instead of a finger.
- **Keyboard:** types into the focused window, as a plugged keyboard does.
  **F12** is the phone's power key (held for a second: a long press). Keys
  held when the window loses focus are released.
- **Controls:** the posture (book, flat, tent, folded back, peek, closed,
  sent the way duo-posed sends them, with the pose its posture table
  gives), each panel's rotation, the power key (press, hold) and the hinge
  gap.

### Apps

The app grid starts the desktop's own apps inside the simulator. From a
terminal:

```sh
. /run/user/$(id -u)/duo-sim-*/session.env   # (one run dir per checkout: pick yours)
foot &                     # or gnome-text-editor, kate, ...
python3 compositor/duo-wc/dist/duoctl get_state
```

## What has been tried

On CachyOS with KDE Plasma (Wayland), November 2026: both panels with the
shell (status bars, home screen, dock, app grid opened by tapping its
button), an app placed on a panel and spanned across the hinge, a panel
switched off, the power key from the control panel (short: screen off and
on; long: ignored, as on the phone), the tent posture (one panel lit), a
second launch refused, a launch after a killed one. With `--shell folio`: both
panels (Journal and bar, Today and bar), a seeded page, tasks and pin, a
notification from `notify-send`, a terminal started from the control socket
(the bar's pill names it), a clean stop that keeps the ink, and a second
checkout's simulator running at the same time. **Not tried yet:** the edge
swipes, a drag across the hinge, releasing the button outside the window,
rotation, F12, and drawing, erasing and lassoing by hand in Folio. None of it
has been tried on a phone.

## What is simulated, what is not

| | In the simulator |
|---|---|
| Panels, hinge gap, poses, spanning | duo-wc's own (two outputs DSI-1 / DSI-2, 1344x1892, scale 2.5) |
| Touch | the mouse, one finger; no multi-touch |
| Postures, rotation | the control panel, through duo-wc's control socket |
| Power key | the control panel, F12, or `duoctl sim_power_key short\|long\|double\|shot` (shot: with volume down; down and up for a hold) |
| Panel power | a dark panel is drawn black |
| Pen | none |
| Sensors, automatic brightness, proximity | none |
| Calls, SMS, mobile data, eSIM, GPS | none (the shell shows them as absent) |
| WiFi, Bluetooth, battery | the host computer's, as the shell reads them |
| Android apps (Waydroid) | none |
| Rotation animation, laptop mode's keyboard panel, screenshots and screen capture | none |
| The themes' type | what duo-wc draws looks for the fonts where Debian has them; without them one face stands in for all. `DUO_SIM_FONTS=DIR` puts DIR in front of those paths (the `fonts-*` packages of `rootfs/Dockerfile`, unpacked there) |
| GPU buffers (linux-dmabuf) | none: clients draw in shared memory; GTK uses its software renderer (`GSK_RENDERER=cairo`) |

## Where things go

- **Profile:** `~/.local/share/duo-sim/profile-TAG` (or `$DUO_SIM_PROFILE`), TAG made from the
  checkout's path so each checkout has its own:
  the simulator's own home and XDG folders, so the shell's settings and the
  apps it starts never touch the desktop's. `--fresh` empties it.
- **Runtime:** a private directory `/run/user/UID/duo-sim-TAG.XXXXXX` (the
  Wayland and control sockets, `session.env`), removed at the end.
- **D-Bus:** a private session bus (`dbus-run-session`): the shell's
  notification daemon and keyboard never take the desktop's names.
- One simulator at a time per checkout, whatever the profile
  (`/run/user/UID/duo-sim-TAG.lock`); two checkouts (worktrees) run side by side. A run left over
  from a killed launcher is cleared by the next launch of the same checkout.

## Files

| File | What |
|---|---|
| `duo-sim` | the launcher |
| `sim-session` | the session duo-wc starts: the shell, the keyboard, the control panel |
| `duo-sim-panel` | the control panel (GTK 4) |
| `simpanel.py` | the panel's requests, tested in `tests/` |
| `compositor/duo-wc/src/sim/` | the windowed backend in duo-wc (feature `windowed`) |

Tests: `cd scripts/sim && python3 -m unittest discover -s tests`;
`cd compositor/duo-wc && cargo test --features windowed`.
