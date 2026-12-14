# OpenDuo-Folio

**A pen-first, dual-screen look for the Microsoft Surface Duo 2, built as a
visual fork of [OpenDuo](https://github.com/Andy1210/OpenDuo).**

Folio keeps everything OpenDuo does underneath (the mainline kernel, Debian,
the drivers, calls, sensors, updates) and replaces what you see and touch: the
home screen, the taskbar, the notifications, the app drawer, multitasking, the
keyboard, the themes and the gestures. It is what might have come of two
dual-screen dreams that were cancelled before anyone could buy them, which
we'll call **Andromedon't** and the **Currier**: open the phone like a book and
a page is already waiting for the pen.

<p align="center">
  <img src="docs/images/folio/home.png" alt="Folio's home with the panels side by side: an ink page of the Journal on the left, the clock and the days on the right, the taskbar along the bottom of both" width="860">
</p>

## Install it

One script does nearly everything, and says when you have to do something on the
phone. No experience needed.

> **It erases everything on the phone. Do not do this to your only phone:** calls
> work only where the network still has 2G, emergency calls included. Nobody has
> installed Folio on a freshly erased phone yet.

**What you need**

| | |
|---|---|
| Phone | Surface Duo 2 (not the first Duo), on its last Android update (2023.501.541), battery above 60 % |
| Computer | an ordinary PC with Linux, such as Ubuntu 24.04, with 15 GB free; not Windows or Mac |
| Cable | USB-C, one that carries data |

**What you do.** Open a terminal on the computer. Get the script:

```sh
wget -O install-folio.sh https://raw.githubusercontent.com/aethelbert/OpenDuo-Folio/main/scripts/install-folio.sh
```

See if everything is ready. This changes nothing:

```sh
bash install-folio.sh --check
```

Install:

```sh
bash install-folio.sh
```

It gets the tools and Folio itself, offers to copy your photos and files, unlocks
the phone, saves what exists nowhere else, and installs. Before it erases anything
you have to type `ERASE`.

**[The guide with every step](docs/EASY-INSTALL.md)** has what to press on the phone,
what you will see, and what to do when something goes wrong.

## About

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
> not have it. Nobody has installed Folio on a freshly erased phone yet. "On the
> phone" below means one Surface Duo 2, mostly with synthetic touches; what has
> and has not been tried is written down part by part in the
> [changelog](CHANGELOG.md) and the components' READMEs. **Do not rely on it as your only phone:** a real call,
> the SIM PIN dialog and a ringing alarm have not been tried with Folio.

OpenDuo-Folio is not affiliated with, endorsed by or sponsored by Microsoft,
Google, Samsung, Apple or the OpenDuo project. "Surface" and "Surface Duo" are
trademarks of the Microsoft group of companies; they are used here only to say
which device this runs on.

## A word on the names

Folio borrows ideas, never names, logos, icons or fonts. Where something here
is after something you may have used, it goes by a name of our own that you
will recognise anyway:

| Here | After |
|---|---|
| **Affluent** | a design system that flows |
| **Micah** | the window material your wallpaper shows through |
| **Doors 95**, Doors 10X and Doors 11 | a desktop you look out of |
| **Metronome** | the phones with the live tiles |
| **Currier** | a two-page booklet that never shipped |
| **Andromedon't** | the pocket one that never shipped either |
| **Samesung Universe Fold**, **Pickle Fold** | phones that fold the other way |
| **SwiftQuay**, **Gee-board** | keyboards that finish your sentences |

What Folio really runs on or works with (Debian, Android, Firefox, Chromium,
the Surface Duo itself) keeps its own name: there it is a fact, not a costume.

## What it looks like

These are from the desktop simulator, which runs the same compositor and the
same shell as the phone.

| | |
|---|---|
| ![The ring of tools round the pen, over the Journal](docs/images/folio/pen-menu.png) | ![A letter's screenshot with a circle, an arrow and a marker on it](docs/images/folio/annotate.png) |
| **The pen's side button** opens its tools round the pen, over any app; the page itself shows none | **Screenshot** is one of them: the picture is ready to draw on at once, then kept and copied |
| ![Notifications as a sheet above the clock](docs/images/folio/notifications.png) | ![Multitasking: cards on one panel, the letter still open on the other](docs/images/folio/multitasking.png) |
| **Notifications** float up out of the taskbar's clock, with brightness, dark and the switches. The other panel stays usable | **Multitasking** on one panel, your work still open on the other. Open apps have a dot in the taskbar |
| ![The keyboard split over both panels](docs/images/folio/keyboard.png) | ![Settings, the themes](docs/images/folio/themes.png) |
| **The keyboard**, split for two thumbs, a number row and a Linux row with it | **Seven themes**, each light and dark |
| ![The same home, dark](docs/images/folio/home-dark.png) | <img src="docs/images/folio/keyboard-stacked.png" alt="One panel above the other: the letter above, the keyboard below" width="300"> |
| **Dark**, for everything: the interface, the Journal's paper, the apps | **One panel above the other**: you read above and type below; the taskbar stays along the hardware's bottom edge |

For comparison, OpenDuo's own interface, which Folio replaces (OpenDuo's
screenshots):

| OpenDuo: home on both panels | OpenDuo: quick menu |
|---|---|
| ![OpenDuo's home screen on both panels](docs/images/01-home-both-panels.png) | ![OpenDuo's quick menu](docs/images/02-quick-menu.png) |

## What is different from OpenDuo

| | OpenDuo | OpenDuo-Folio |
|---|---|---|
| **Home** | a home screen with apps on each panel | an ink **Journal** for the pen on one panel, always on today's page and with nothing but the page, and **Today** on the other: the clock (24 hours, or AM and PM), your next alarm, your days, the agenda, clippings. The hinge keeps what you clip until you place it; lasso ink to make a task of it |
| **Bars** | a status bar per panel, and a dock | one **taskbar** along the bottom: the launcher, multitasking, your favourites and the open apps (a dot under each), then the clock, the battery and an icon per app with news. Half the apps on each panel; slide them across the hinge to either one, or let them make way by themselves when an app opens. Beside an app it is a **thin line**; a short swipe in brings the whole of it |
| **Lock screen** | a clock, a date and a hint | one display over both panels in your theme: it arrives piece by piece, a line fills with the minute, and it follows the finger that unlocks it |
| **App launching** | duo-shell's app grid, which covers its panel | an **app drawer** that never covers the whole device: favourites first, search, hide, your own grid and icon size. One panel above the other, it floats in the middle |
| **Notifications** | the quick menu, opened from a panel's status bar | a sheet out of the taskbar's clock, or with a swipe down from the top: notifications, brightness, a button for dark, the switches |
| **Gestures** | a short swipe up for the dock, a long one for the app grid, swipe and hold for the task overview | swipe up from the taskbar to **grab** the window: drop it on the other screen, on the hinge to span, higher up to send it home, or flick it across. Swipe up and pause for multitasking. Back is a swipe from the outer edges only, never from the join |
| **Multitasking** | the task overview | a column of cards per screen on springs: throw one to close it, carry one to the other screen or the hinge, tap anywhere else to leave |
| **Keyboard** | phosh-osk-stub (Squeekboard as a fallback) | Folio's own, drawn by the compositor: full, split or floating, remembered for each way of holding the phone, resizable, a number row, a Linux row (Esc, Ctrl, Super, Alt, Fn), word suggestions, haptics. Android apps type on it too |
| **The pen** | a right click, where there is a pointer | its side button opens a **ring of tools** round the pen over any app: pen type, colour, width, eraser, lasso, undo, and a screenshot that is ready to draw on ([how](compositor/duo-wc/README.md#the-pens-menu-and-a-screenshot-drawn-on-2026-12-13)) |
| **Looks** | each toolkit's own | seven **themes** (Affluent, Skeuomorphic, Neumorphic, Currier, Doors 95, Metronome, Ink), light, dark or by the clock, with colours of your own on top; GTK and Qt apps follow. Square windows, no title-bar buttons |
| **Browsers** | the desktop's pages everywhere | Firefox and Chromium load a site's **phone page on one screen and its desktop page across both**, zoomed to fit, however the phone is held; a button switches one site for good ([how](shell/duo-apps/README.md#phone-pages-on-one-screen-desktop-pages-across-both)) |
| **Lock and glance** | OpenDuo's lock | a lock on one display; the closed phone's spine glance lights for notifications and the charger |
| **Buttons** | the power key twice: the torch or the camera | power with volume down takes a **screenshot** of both screens, ready to write on; power held brings a menu; power twice does what you choose, one thing while the phone is open and another while it is shut ([how](compositor/duo-wc/README.md#the-power-keys-presses-2026-12-13)) |
| **A desktop simulator** | none | `scripts/sim/duo-sim --shell folio` runs the compositor and Folio in a window on a PC |

The compositor, [duo-wc](compositor/duo-wc/README.md), draws the taskbar, the
drawer, the notifications, multitasking and the keyboard (Rust, on the GPU);
Python remains for the Journal, Today, Settings and the OpenDuo services
underneath. The details are in [shell/duo-folio/README.md](shell/duo-folio/README.md).

## The first design

Folio was drawn as twelve boards before it was built. They are where it
started, kept for the record: the taskbar has since replaced the status bar
and the thin handle, the notifications became a sheet, and the colours and
type went their own way. Handwriting recognition, ink replies and the tent
layout on them are not built.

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

**On a phone with Android**: [Install it](#install-it), above. The download the script
fetches is made by `scripts/build-release.sh` and goes up under
[Releases](https://github.com/aethelbert/OpenDuo-Folio/releases).

**For developers**, onto a Surface Duo 2 that runs OpenDuo already
([OpenDuo's install guide](docs/INSTALL.md) wipes the phone; Android can be put
back with [docs/RESTORE.md](docs/RESTORE.md)): from a Linux computer with Docker,
this repository and a `local.env` pointing at the phone (`local.env.example`):

```sh
compositor/duo-wc/build-aarch64.sh    # the compositor, built in a container
compositor/duo-wc/install.sh          # restarts the session: save your work first
shell/duo-shell/install.sh
shell/duo-settings/install.sh
shell/duo-folio/install.sh
shell/duo-folio/install.sh enable     # the Folio look for the apps now, the shell restarted
shell/duo-folio/install.sh keep       # OpenDuo's night update leaves Folio in place
shell/duo-apps/install.sh             # the browsers' phone and desktop pages
android/install.sh                    # Folio's keyboard, mail links and the calendar for Android apps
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
| `shell/duo-folio/` | the Folio shell: Journal, Today, the themes for apps, the keyboard glue, `folio-keep` (Python, GTK 4) |
| `compositor/duo-wc/src/` | Folio's compositor work: `taskbar.rs`, `drawer*.rs`, `shade*.rs` (the notifications), `taskview.rs` (multitasking), `fk*.rs` (the keyboard), `look.rs` and `material.rs` (the themes), `webhost.rs` (what the browsers are told), and changes to the gestures and window carry (Rust) |
| `compositor/duo-wc/src/sim/`, `scripts/sim/` | the desktop simulator |
| `shell/duo-apps/browsers/` | phone pages on one screen, desktop pages across both: the extension for Firefox and Chromium (JavaScript) |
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
