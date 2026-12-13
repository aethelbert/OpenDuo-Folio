# OpenDuo-Folio

**A pen-first, dual-screen look for the Microsoft Surface Duo 2, built as a
visual fork of [OpenDuo](https://github.com/Andy1210/OpenDuo).**

Folio keeps everything OpenDuo does underneath (the mainline kernel, Debian,
the drivers, calls, sensors, updates) and replaces what you see and touch: the
home screen, the shade, the dock and app drawer, multitasking, the keyboard
and the gestures. It is inspired by the dual-screen concepts of Microsoft's
cancelled Andromeda and Courier projects: open the phone like a book and a
page is already waiting for the pen.

<p align="center">
  <img src="docs/images/folio/mockups/01-home.png" alt="Folio's home in book posture: the Journal, an ink page, on the left panel and Today on the right" width="860">
</p>

> **Credit where it is due.** OpenDuo is the work of
> [Andy1210](https://github.com/Andy1210) and its contributors: the kernel
> series, the Smithay compositor (duo-wc), the shell, Settings and every
> hardware service in this repository come from
> [Andy1210/OpenDuo](https://github.com/Andy1210/OpenDuo). OpenDuo-Folio is its
> own repository, a fork that keeps OpenDuo's history and adds a different
> interface on top. OpenDuo is its `upstream` remote, and upstream's `main` is
> merged in from time to time (last at upstream `28bf4b6`, 2026-11-19). For the
> system itself, installing,
> restoring Android and the hardware table, read
> [OpenDuo's README](docs/OPENDUO.md) and upstream's repository. Please report
> hardware and system bugs to OpenDuo, and Folio bugs here.

> **Status: an experiment, on one phone.** Folio is the only shell in this
> fork's image (its package is `openduo-duo-folio`); OpenDuo's own image does
> not have it, and there is no release yet. Everything marked
> "tested" below was tried on one Surface Duo 2. The mockups show where Folio
> is going, not what all of it does today.

OpenDuo-Folio is not affiliated with, endorsed by or sponsored by Microsoft.
"Surface" and "Surface Duo" are trademarks of the Microsoft group of
companies; they are used here only to say which device this runs on.

## On the phone

Folio running on a Surface Duo 2, held with the panels one above the other:
Today on the upper panel under the status bar, the Journal on the lower one.

<p align="center">
  <img src="docs/images/folio/phone-home-stacked.png" alt="A screenshot from the phone: Today on the upper panel, an empty Journal page on the lower panel" width="460">
</p>

For comparison, OpenDuo's own interface, which Folio replaces (OpenDuo's
screenshots):

| OpenDuo: home on both panels | OpenDuo: quick menu |
|---|---|
| ![OpenDuo's home screen on both panels](docs/images/01-home-both-panels.png) | ![OpenDuo's quick menu](docs/images/02-quick-menu.png) |

## What is different from OpenDuo

| | OpenDuo | OpenDuo-Folio |
|---|---|---|
| **Home** | a home screen with apps on each panel | an ink **Journal** (an always-open dotted page for the pen) on one panel and **Today** (the day, next tasks, messages, now playing, battery, a pinned note) on the other; lasso ink to turn it into a task or pin it |
| **Status bar** | one bar per panel | one bar over both panels: the clock once, the name of the app in front, notification glyphs; it takes the colour of the app under it |
| **App launching** | duo-shell's dock and an app grid that covers its panel (GTK) | a **dock** along the handle edge (pinned apps, open apps, the drawer button) and an **app drawer window** that never covers the whole device; search, pin, hide and reorder. Drawn by the compositor in Rust |
| **Shade** | the quick menu, opened from a panel's status bar | a sheet that floats out of the taskbar's clock, or comes with a swipe down from the top: notifications, brightness and the switches, with your page beside it in view and the other panel still usable |
| **Gestures** | duo-wc's edge swipes: a short swipe up for the dock, a long one for the app grid, swipe and hold for the task overview | swipe up over an app to **carry** it: drop it on the other screen, on the hinge to span, up to send it home, or flick it across; swipe up and pause for **multitasking**, one column of cards per screen (swipe away to close, flick to the hinge to move) |
| **Keyboard** | phosh-osk-stub (Squeekboard as a fallback) | Folio's own keyboard, drawn by the compositor: full, split and floating per posture, resizable, a number row, a Linux row (Esc, Ctrl, Super, Alt, Fn), word suggestions, haptics, Night, Paper and Glass themes |
| **Windows** | each toolkit's own look | square windows, no title-bar buttons, the Folio look applied to GTK 3, GTK 4/libadwaita and Qt apps |
| **Lock and glance** | OpenDuo's lock | a lock on one display; the closed phone's spine glance lights for notifications and the charger; power key twice for the torch (closed) or the camera (open) |
| **Postures** | book, tent, laptop | the same, with layouts for the stacked (portrait, two screens) posture: the app drawer floats across both panels, the shade beside the clock on the upper one |
| **A desktop simulator** | none | `scripts/sim/duo-sim --shell folio` runs the compositor and Folio in a window on a PC |

Everything Folio draws is moving into the compositor (Rust, on the GPU):
the dock, the drawer, the shade and the keyboard already live in
[duo-wc](compositor/duo-wc/README.md); Python remains for the inherited OpenDuo
services and for Settings. The details, and what has and has not been tested
on the phone, are in [shell/duo-folio/README.md](shell/duo-folio/README.md).

## The design

Folio was designed as twelve boards before it was built. They are the target:
some are built and on the phone, some are partly built, and some are still
ahead (handwriting recognition, ink replies, the tent and laptop layouts).

| | |
|---|---|
| ![Home, book posture](docs/images/folio/mockups/01-home.png) | ![Swipe up: the app menu](docs/images/folio/mockups/02-app-menu.png) |
| **1. Home, book posture.** Ink on the left, today on the right | **2. Swipe up from the bottom.** The app menu, on the panel you swiped |
| ![Swipe up and hold: open apps](docs/images/folio/mockups/03-tasks.png) | ![Apps without close buttons](docs/images/folio/mockups/04-windows.png) |
| **3. Swipe up and hold.** Open apps, tiled | **4. Apps.** No close buttons, the split handle |
| ![Postures: tent, peek, laptop](docs/images/folio/mockups/05-postures.png) | ![The system: type, colour, handle, status bar](docs/images/folio/mockups/06-system.png) |
| **5. Postures.** Tent, peek, laptop | **6. The system.** Type, colour, handle, status bar |
| ![Keyboard on one or both panels](docs/images/folio/mockups/07-keyboard.png) | ![Drop on the hinge to span](docs/images/folio/mockups/08-span.png) |
| **7. Keyboard.** One panel, both panels, landscape | **8. Drop on the hinge to span.** Nothing draws in the gap |
| ![Swipe down: the shade](docs/images/folio/mockups/09-shade.png) | ![Landscape split keyboard](docs/images/folio/mockups/10-keyboard-split.png) |
| **9. Swipe down from the top.** Notifications, then quick settings | **10. Keyboard, split.** Thumbs in landscape, as an option |
| ![One screen, portrait](docs/images/folio/mockups/11-single-portrait.png) | ![One screen, landscape](docs/images/folio/mockups/12-single-landscape.png) |
| **11. One screen, portrait** | **12. One screen, landscape** |

The written designs and build plans are in
[docs/superpowers/specs](docs/superpowers/specs) and
[docs/superpowers/plans](docs/superpowers/plans).

## Trying it

Folio needs a Surface Duo 2 running OpenDuo first: follow
[OpenDuo's install guide](docs/INSTALL.md) (it wipes the phone; Android can be
put back with [docs/RESTORE.md](docs/RESTORE.md)). Then, from a Linux computer
with this repository and a `local.env` pointing at the phone
(`local.env.example`):

```sh
compositor/duo-wc/install.sh
shell/duo-shell/install.sh
shell/duo-settings/install.sh
shell/duo-folio/install.sh
shell/duo-folio/install.sh enable     # the Folio look for the apps now, the shell restarted
```

Folio is the only shell: OpenDuo's classic status bars, home screen, app grid,
quick menu and dock are gone from this fork, and the image and packages carry
Folio (`openduo-duo-folio`). If Folio fails to start three times in three
minutes, the shell's services (notifications, the lock screen, calls) run
alone for ten minutes and Folio is tried again. `shell/duo-folio/install.sh
keep` stops OpenDuo's automatic night update (packages from upstream, without
Folio) from putting the stock interface back.

Without a phone, the desktop simulator:

```sh
scripts/sim/duo-sim --shell folio
```

## Repository

The layout is OpenDuo's ([AGENTS.md](AGENTS.md) has the full table). Folio's
own parts:

| Path | What |
|---|---|
| `shell/duo-folio/` | the Folio shell: Journal, Today, the bar, the theme, the keyboard glue, `folio-keep` (Python, GTK 4) |
| `compositor/duo-wc/src/` | Folio's compositor work: `dock*.rs`, `drawer*.rs`, `fk*.rs` (the keyboard), `handle.rs`, `tint.rs`, `blur.rs`, `glyphs.rs`, `paint.rs`, and changes to the gestures, overview and window carry (Rust) |
| `compositor/duo-wc/src/sim/`, `scripts/sim/` | the desktop simulator |
| `docs/images/folio/` | the screenshots and the mockup boards above |
| `docs/superpowers/` | Folio's designs and plans |

## Contributing

The rules are OpenDuo's: read [CONTRIBUTING.md](CONTRIBUTING.md), and
[AGENTS.md](AGENTS.md) if you are an AI coding agent. The device-safety rules
there matter: this code runs on a phone someone may use for calls.

## Licenses

As in OpenDuo: GPL-3.0-or-later for the project's own code
([LICENSE](LICENSE)), MIT for [compositor/duo-wc](compositor/duo-wc/LICENSE)
and [apps/nibfair](apps/nibfair/LICENSE), Apache-2.0 for [touch/](touch/LICENSE),
GPL-2.0 for [kernel/](kernel/LICENSE); a file with its own
`SPDX-License-Identifier` is under that license. No firmware, vendor library
or other Microsoft or Qualcomm file is in this repository. The full list is in
[OpenDuo's README](docs/OPENDUO.md#licenses).

## Thanks

[Andy1210](https://github.com/Andy1210) and OpenDuo's contributors, for the
system all of this stands on; and, through OpenDuo, the
[WOA Project](https://github.com/WOA-Project),
[luma-duo2](https://github.com/none24smu/luma-duo2), the
[sm8350-mainline](https://gitlab.com/sm8350-mainline/linux) and postmarketOS
people, and Microsoft for publishing the Surface Duo 2 kernel sources.
