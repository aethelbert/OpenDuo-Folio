# duo-folio

Folio: a dual-screen shell for OpenDuo with an ink-first home: a Journal you
write on (left panel), a Today panel (right panel), and one status bar over
both panels. Designed in
`docs/superpowers/specs/2026-11-19-folio-slice1-home-design.md` (slice 1 of
five). GTK 4 and gtk4-layer-shell, in Python, like duo-shell.

**Status:** the only shell in OpenDuo-Folio's image (package `openduo-duo-folio`); no release
yet. Runs on one Surface Duo 2. Tried on
one phone, 19 November 2026: Folio starts as the shell on both panels, and writing and erasing
with the Surface Pen on the Journal work (the owner's report). Not tried on the phone yet: the
Folio lock screen, a call, the SIM PIN dialog, landscape (Today's lower tiles are cut off).

Swipes: down from the top edge pulls the notification shade; swipe up and hold is the task
overview. The shade and the app drawer are duo-wc's own (Rust; see
compositor/duo-wc/README.md, "Folio's notification shade"): Folio sends it the notifications
(`shadefeed.py`, the trusted `set_notifications` request, on every change) and acts on what is
tapped there (`shade_action`: open a notification, its buttons, dismiss, clear all, the pen
setting, the SIM PIN). The shade follows mockup board 9: the notes on one panel,
every setting on the other (stacked: the settings above, one sheet over both panels); on one panel
the notes come first and a second pull turns it to settings. Tried on the phone stacked with
synthetic touches (2026-11-21); not side by side.

On its side (the panels one above the other) the whole bar goes to the upper panel and Today
lays its tiles in one row; not yet tried on the phone.

Gestures (tried on the phone with synthetic touches; the owner finds they need tuning):
- **Swipe up over an app** picks it up (it shrinks under the finger, duo-wc's carry): let go over
  the other screen to move it, in the central band at the hinge to span it, higher up on its own
  screen to send it home, short to put it back (and the app drawer comes up); a quick flick towards the
  other screen moves it. The swipe starts at the absolute bottom: the phone's hardware bottom,
  which stacked or one screen sideways is a side (stacked as the owner holds it, the right). Over
  the home screen it pulls the app drawer in; held stacked or one screen sideways it always brings
  the drawer, over an app too.
- **The app drawer** (2026-11-21) is duo-wc's own, drawn and driven in Rust
  (`compositor/duo-wc/src/dockstate.rs`, compositor/duo-wc/README.md "Folio's app drawer and
  the taskbar"): a swipe from the absolute bottom opens it (held stacked or one screen sideways,
  over an app too; upright, over an app the swipe carries the app and a short one opens the
  drawer), a sheet coming in from that edge, never the whole screen; a swipe back towards it puts
  it away. The favourites come first with a line under them (hold an icon: Add to favourites,
  Remove from favourites, Hide); search with Folio's keyboard. The dock it once had is gone: its
  pinned apps are the favourites. Settings > App drawer sets the grids, the icon size, names and
  shape, and the hidden apps. Tried on the phone stacked with synthetic touches; not side by
  side or one screen sideways.
- **The taskbar** (2026-12-12, design E "Fluent and modern paper"; duo-wc's `taskbar.rs`, in
  place of the thin handle) runs along the absolute bottom: the launcher, multitasking and the
  favourite and running apps where it starts, the clock, battery, network and a notification
  dot (they open the shade) at its far end; beside an app it takes the app's colour. Folio's top
  status bar is gone from the phone's panels (`barmodel.Roles.taskbar`): Today and the Journal
  start at the top, and keep clear of the taskbar (`barmodel.home_margins`, from duo-wc's
  state's `taskbar`). Tried on the phone stacked (taps on the launcher and the clock); side by
  side not tried.
- **Swipe up and pause (450 ms)**: multitasking, felt (a haptic tick), one scrolling column of cards per screen (along
  the hinge; stacked one column over both); a card swiped left or right closes, felt too (the
  owner, 2026-11-21: stacked and side by side, either way). The haptics are duo-wc's `haptic`
  events, played by Folio through feedbackd (`haptics.py`: button-pressed, window-close). Held still, a card is picked up: dropped on
  a screen it opens there and multitasking closes, dropped in the central band it spans, as a
  window carried by its handle. Tried on the phone stacked (a card held and dropped on the upper
  screen, a card swiped away); side by side not tried.
- The tuning numbers: `compositor/duo-wc/src/drawer.rs` (OPEN_SHARE, FLING),
  `windrag.rs` (SWIPE_HOME_SHARE, FLICK_SPEED), `overview.rs` (COLUMN_SHARE, CLOSE_DISTANCE, LIFT_MS),
  `gesture.rs` (HOLD_MS, OVERVIEW_HOLD_MS), and Folio's span band in install.sh.

The Folio look for every app: `duo-folio-theme apply|remove` (GTK 4 / libadwaita, GTK 3, Qt
colours; square windows, 8 px corners on cards and buttons, no title-bar buttons); install.sh
enable applies it, disable removes it.

Colours: the interface's are the owner's (Settings > Appearance > Interface colours writes
`~/.config/duo-folio/colours.json`). `tokens.apply_colours` puts them in Folio's tokens at the
start and whenever the file changes (a file monitor): Folio's stylesheet is made again and the
apps' look is written again (apps take it when they start again). duo-wc reads the same file
(compositor/duo-wc/README.md, "Folio's look"). The Journal's paper and the pens keep their own
colours. Every rounded corner in Folio's stylesheet is 8 px (tests/test_tokens.py checks it).

The aim: Folio replaces the stock (classic) UI entirely, as an image or package the user switches
to. Still classic underneath: notification banners, the volume display, the SIM PIN dialog, the
overview's labels, the lock's call card.

Install on a phone: `shell/duo-shell/install.sh`, `compositor/duo-wc/install.sh` (the pen
change), `shell/duo-folio/install.sh`, then `shell/duo-folio/install.sh enable`. Back to the
classic shell: `shell/duo-folio/install.sh disable` (or delete `/etc/duo2/folio`); three failed
starts in three minutes fall back to the classic shell by themselves until reboot.

## Run

```sh
scripts/sim/duo-sim --shell folio     # the desktop simulator with this shell
scripts/sim/duo-sim --shell classic   # the default: duo-shell
```

Only the pen writes in the Journal by default; "Finger writes" (in the bar's menu) lets a
finger write too. In the simulator the mouse is a finger and there is no pen, so turn it on there.

## What slice 1 has

- **Status bar** over both panels: the clock, Wi-Fi and battery on the left
  panel only; on the right panel a pill with the name of the front window
  (its popover lists the window's actions) and a glyph per waiting
  notification (messages in amber).
- **Journal** (left): dotted pages of ink with a pen in three colours, an
  eraser, a lasso, undo and redo, previous and next page. A page saves itself
  (atomically; a damaged page file is kept aside as `.bad`). Lasso ink to make
  a task (it appears under "Next" on Today) or pin it (the "Pinned note").
  **Clear page** asks first (a bar under the header: Keep or Clear) and
  keeps the page's ink in `page-NNNN.cleared.json` until that page is
  cleared again; while some of it is missing from the page, a "Bring back"
  button puts it back as one step (undo takes it off again), after a restart
  too (2026-11-21: one stray tap had lost a page for good). Tested with the
  GTK test in a container (`tests/gtk_journal.py`); not tried on the phone.
- **Today** (right): the weekday and date, weather when one is configured,
  the next calendar event (Android's calendar, which Outlook syncs to:
  [docs/hardware/android.md](../../docs/hardware/android.md) "Outlook"; only
  unit and GTK tests, no real event tried yet), the next two tasks (ticking one strikes it through, then it leaves the
  list), a Messages slab, Now playing (any MPRIS player), Battery, Pinned
  note.
- **Notifications** reuse duo-shell's daemon and banners.
- The app drawer (duo-wc's own since 2026-11-21, above).

Known limit: only the phone's two panels (DSI-1, DSI-2) are laid out; with an external display
connected the bar and Today are not placed correctly (not handled in slice 1).

Not in slice 1 (the spec's non-goals): the phone itself (no lock screen,
calls, SIM PIN), the real app menu, open-apps view, shade, window handle,
spanning by drag, keyboard, single-screen layouts, postures, laptop mode,
handwriting recognition, calendar data, export or sync of the Journal.

## Kept through the night updates

Until Folio ships in OpenDuo's packages, the phone's automatic night update installs the
official duo-wc, duo-shell and duo-settings over this branch's (2026-11-21: the classic shell
came back). `./install.sh keep` installs `folio-keep` (/usr/local/sbin) and a drop-in for
`duo2-updates-auto.service` (`folio-keep.conf`, ExecStopPost): it snapshots what is installed
(with the package versions it replaced) and, after an update that changed one of those
packages, puts the snapshot back and restarts the session (duo-wc keeps a lock across its
restart). The development installers of duo-wc, duo-shell and duo-settings refresh the
snapshot. Updates started by hand (Settings > Updates) are not covered. Tested with
`tests/test_folio_keep.py` (a temporary root); on the phone: installed, not yet seen after a
real night update.

## Where data lives

- `$XDG_DATA_HOME/duo-folio/journal/page-NNNN.json` (and
  `page-NNNN.cleared.json`, the page's last clear), `tasks.json`, `pins.json`
- `$XDG_CONFIG_HOME/duo-folio/settings.json`

The simulator keeps these in its own profile (`~/.local/share/duo-sim/profile-TAG`)
unless `--fresh`; the desktop's folders are never used.

## What it reuses from duo-shell

`duo-folio` puts `shell/duo-shell` on the import path and imports from
`duoshell`: `wc` (the compositor link), `status` (battery, Wi-Fi), `timefmt`,
`weather`, `notifications` (with `notifystore`) and `trust`. Nothing in
duo-shell depends on Folio.

## Layout

| Path | What |
|---|---|
| `duo-folio` | the entry script (trust, layer-shell preload) |
| `duofolio/` | the package: models (`strokes`, `history`, `selection`, `clips`, `barmodel`, `todaymodel`, `mpris`, ...), stores, GTK views (`canvas`, `journalview`, `todayview`, `barview`), `app.py` |
| `tests/` | unit tests, GTK picture tests (`run-gtk.sh`), `seed_journal.py` |

## Checks

From this directory:

```sh
python3 -m unittest discover -s tests
ruff format --check . && ruff check .          # ruff 0.17.5
tests/run-gtk.sh tests/gtk_journal.py          # also gtk_today.py, gtk_bar.py (a container)
tests/mpris_integration.sh                     # a fake media player on a private bus
python3 tests/seed_journal.py DATA_DIR         # a page, two tasks and a pin for a proof run
```
