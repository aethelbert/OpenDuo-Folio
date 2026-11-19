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

## Run

```sh
scripts/sim/duo-sim                 # builds duo-wc with the simulator, then runs it
scripts/sim/duo-sim --no-build      # without the cargo build
scripts/sim/duo-sim --sim-scale 0.4 # a smaller window (0.25..1; default 0.5)
scripts/sim/duo-sim --fresh         # start from an empty profile
```

Two windows open: **duo-wc simulator** (the two panels) and **Duo
simulator controls**. Closing the simulator window, Ctrl+C in the terminal,
or Ctrl+Alt+Backspace in the simulator ends it all.

- **Mouse:** the left button is a finger. Tap, drag, swipe from the edges
  (up from the bottom, in from the sides, down from the top). A drag that
  crosses the hinge lifts on one panel and touches down on the other, as on
  the phone; duo-wc stitches the two into one drag.
- **Keyboard:** types into the focused window, as a plugged keyboard does.
- **Controls:** the posture (book, flat, tent, folded back, peek, closed,
  sent the way duo-posed sends them, with the pose its posture table
  gives), each panel's rotation, the power key (press, hold) and the hinge
  gap.

### Apps

The app grid starts the desktop's own apps inside the simulator. From a
terminal:

```sh
. /run/user/$(id -u)/duo-sim.*/session.env
foot &                     # or gnome-text-editor, kate, ...
python3 compositor/duo-wc/dist/duoctl get_state
```

## What is simulated, what is not

| | In the simulator |
|---|---|
| Panels, hinge gap, poses, spanning | duo-wc's own (two outputs DSI-1 / DSI-2, 1344x1892, scale 2.5) |
| Touch | the mouse, one finger; no multi-touch |
| Postures, rotation | the control panel, through duo-wc's control socket |
| Power key | the control panel (`duoctl sim_power_key short\|long`) |
| Panel power | a dark panel is drawn black |
| Pen | none |
| Sensors, automatic brightness, proximity | none |
| Calls, SMS, mobile data, eSIM, GPS | none (the shell shows them as absent) |
| WiFi, Bluetooth, battery | the host computer's, as the shell reads them |
| Android apps (Waydroid) | none |
| GPU buffers (linux-dmabuf) | none: clients draw in shared memory; GTK uses its software renderer (`GSK_RENDERER=cairo`) |

## Where things go

- **Profile:** `~/.local/share/duo-sim/profile` (or `$DUO_SIM_PROFILE`):
  the simulator's own home and XDG folders, so the shell's settings and the
  apps it starts never touch the desktop's. `--fresh` empties it.
- **Runtime:** a private directory `/run/user/UID/duo-sim.XXXXXX` (the
  Wayland and control sockets, `session.env`), removed at the end.
- **D-Bus:** a private session bus (`dbus-run-session`): the shell's
  notification daemon and keyboard never take the desktop's names.
- One simulator at a time (`~/.local/share/duo-sim/duo-sim.lock`); a run
  left over from a killed launcher is cleared by the next one.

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
