# duo-folio

Folio: a dual-screen shell for OpenDuo with an ink-first home: a Journal you
write on (left panel), a Today panel (right panel), and duo-wc's taskbar along
the bottom of both. First designed in
`docs/superpowers/specs/2026-11-19-folio-slice1-home-design.md` (slice 1 of
five). GTK 4 and gtk4-layer-shell, in Python, like duo-shell.

**Status:** the only shell in OpenDuo-Folio's image (package `openduo-duo-folio`); no release
yet. Runs on one Surface Duo 2. Tried on
one phone, 19 November 2026: Folio starts as the shell on both panels, and writing and erasing
with the Surface Pen on the Journal work (the owner's report). Not tried with Folio yet: a
real call, the SIM PIN dialog, a ringing alarm.

Swipes: down from the top edge (or a tap on the taskbar's clock) brings the notification shade;
swipe up and hold is the task overview. The shade and the app drawer are duo-wc's own (Rust; see
compositor/duo-wc/README.md, "Folio's notification shade"): Folio sends it the notifications
(`shadefeed.py`, the trusted `set_notifications` request, on every change) and acts on what is
tapped there (`shade_action`: open a notification, dismiss, clear all, the pen setting, the SIM
PIN). The shade is a sheet beside the taskbar's clock with the notifications, brightness and the
switches (2026-12-13; before, mockup board 9 over both panels). Tried on the phone stacked and side
by side with synthetic touches.

On its side (the panels one above the other) the whole bar goes to the upper panel and Today
puts its clock in a column beside its tabs; not yet tried on the phone.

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
  pinned apps are the favourites. Settings > Dock and app drawer sets the grids, the icon size, names and
  shape, and the hidden apps. Tried on the phone stacked with synthetic touches; not side by
  side or one screen sideways.
- **The taskbar** (2026-12-12, design E "Affluent and modern paper"; duo-wc's `taskbar.rs`, in
  place of the thin handle) runs along the absolute bottom: the launcher, multitasking and the
  favourite and running apps where it starts, the clock, battery, network and the icons of the
  apps with notifications waiting (they open the shade) at its far end; beside an app it takes the app's colour. Folio's top
  status bar is gone from the phone's panels (`barmodel.Roles.taskbar`): Today and the Journal
  start at the top, and keep clear of the taskbar (`barmodel.home_margins`, from duo-wc's
  state's `taskbar`). Tried on the phone stacked (taps on the launcher and the clock); side by
  side not tried. Beside an app it is a thin line (2026-12-14, `thinbar.rs`), and pushed towards
  the edge also on the home screen; a short swipe in from the line, or a tap on its grip, brings
  the whole of it back.
- **The lock screen** (2026-12-14, duo-wc's `lockscene.rs`) is in the theme too, and moves: it
  arrives piece by piece when the screens light, its line fills with the minute, and it follows the
  finger that unlocks it (compositor/duo-wc/README.md "Folio's lock screen").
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

The Folio look for every app: `duo-folio-theme apply|refresh|remove` (GTK 4 / libadwaita, GTK 3,
KDE apps' colours and font; square windows, no title-bar buttons, the theme's corners, type and
buttons). Folio applies it at its first start in a home and writes it again when the theme changes
(`refresh`); it also runs `duo-appearance`, so every app is as dark or light as Settings says.
GTK 4 apps turn dark and light while they run: the stylesheet's colours are worked out from
whichever libadwaita is in (`theme.live`). Another theme they take when they start again, but for
Settings, which watches the file.

The themes: Settings > Appearance > Theme writes `~/.config/duo-folio/colours.json` (the table and
what each is made of: compositor/duo-wc/README.md, "Folio's look: the themes"). Affluent is the
default. `tokens.apply_colours` reads it at the start and whenever it changes (a file monitor):
colours, type and corners go into Folio's tokens, `material.py` says what a button, a card or a
well is made of, and Folio's stylesheet is made again (`style.css()`). Text on the accent's fills
(`ON_TIDE`, the apps' `accent-fg-color`) is white or black, whichever reads better.

Dark: the Journal's paper goes dark too. The pens keep their own colours in the page's file; on a
dark page navy ink is shown light, amber and teal lighter (`tokens.ink_shown`), and back.

Folio is the only interface: the classic one (its bars, home, app grid, quick menu and dock) is gone
from this fork. duo-shell's services still run underneath: notification banners, the volume display,
the SIM PIN dialog, the lock's call card.

Install on a phone: `compositor/duo-wc/install.sh`, `shell/duo-shell/install.sh`,
`shell/duo-settings/install.sh`, `shell/duo-folio/install.sh`, then `shell/duo-folio/install.sh
enable`. If Folio fails to start three times in three minutes, the services run alone for ten
minutes and it is tried again.

## Run

```sh
scripts/sim/duo-sim --shell folio     # the desktop simulator with this shell
```

Only the pen writes in the Journal by default; "Finger writes" (in the bar's menu) lets a
finger write too. In the simulator the mouse is a finger and there is no pen, so turn it on there.

## What slice 1 had

The first version (November 2026), kept for the record: the status bar has since given way to
duo-wc's taskbar, and the app drawer, the shade, multitasking, the window handle, the keyboard and
calendar events are built (above, and in the changelog).

- **Status bar** over both panels: the clock, Wi-Fi and battery on the left
  panel only; on the right panel a pill with the name of the front window
  (its popover lists the window's actions) and a glyph per waiting
  notification (messages in amber).
- **Journal** (left): dotted pages of ink (the pens, eraser and lasso are in the
  pen's menu since 2026-12-13, below), undo and redo, earlier and later page. A page saves itself
  (atomically; a damaged page file is kept aside as `.bad`). Lasso ink to make
  a task (it appears in Today's Agenda) or pin it (Today's Clippings).
  **Clear page** asks first (a bar under the header: Keep or Clear) and
  keeps the page's ink in `page-NNNN.cleared.json` until that page is
  cleared again; while some of it is missing from the page, a "Bring back"
  button puts it back as one step (undo takes it off again), after a restart
  too (2026-11-21: one stray tap had lost a page for good). Tested with the
  GTK test in a container (`tests/gtk_journal.py`); not tried on the phone.
- **Today** (right): the weekday and date, weather when one is configured,
  the next calendar event (Android's calendar, which Outlook syncs to:
  [docs/hardware/android.md](../../docs/hardware/android.md) "Outlook"; only
  unit and GTK tests, no real event tried yet). Since the journal home (below)
  a big clock over them, and three tabs instead of the old tiles.

### The journal home, with a hinge (the canvas's board "1 + 2")

The two panels as one journal (the owner chose the board on 2026-12-12). Host tests and GTK
pictures in a container (`tests/gtk_today.py`, `tests/gtk_journal.py`); tried on the phone
stacked (2026-12-12, synthetic taps): Folio starts with the live clock, the Days tab, the
Journal's heading, Next and To do cards and pens, and the Agenda tab and the hinge's (empty)
tray open. Not tried on the phone: clipping and placing, real calendar events, side by side,
the pen on the hinge and the tray.

- **Today** (Today's panel: the second, the upper one stacked): a big clock, the day, the next
  alarm (GNOME Clocks', "Work tomorrow at 07:00 · 2 more"; a tap on it or on the clock opens them
  all, and the line is away while none is set) and the next event, then three tabs. The clock is on
  24 hours or with AM and PM: Settings > Date & time > Clock, or hold the clock. It is GNOME's own
  setting, so the taskbar, the shade, the lock screen and GNOME's apps follow:
  - **Days**: the Journal's pages as days, newest first ("Today", "Yesterday", then "Page N",
    pages having no titles of their own), each with its day of the week and month and a
    picture of its ink; a tap opens the page on the Journal, and the page shown is the one
    marked.
  - **Agenda**: all of today's calendar events in order (all-day ones first; ended ones
    faded; the calendar is read from today's midnight now, so the morning's are there too),
    then the open tasks with their ticks. Each has a clip that puts it in the hinge (a second
    tap takes it out).
  - **Clippings**: the ink pinned from the Journal, as cards, each with "Clip to the hinge".

  The old tiles went where their content already is: messages to duo-wc's notification
  shade, what plays to the shade's media card, the battery to duo-wc's taskbar, the pinned
  note to Clippings. Folio no longer watches MPRIS players itself (`mpris.py` stays, unused).
  On its side (stacked) the clock takes a column on the left and the tabs the rest.
- **Journal** (the Journal's panel: the first, the lower one stacked): the page's heading in
  the theme's large type ("Today", "Yesterday" or the weekday) with its date and number; **Next** (the next
  event, else the newest task's ink) and **To do** (the task after it), a tap on a task's
  card opens its page; then the page, to the panel's end. Stacked, Next and To do sit beside the
  heading so the page keeps the short panel's height.
- **Always today** (the owner, 2026-12-13; it used to open on its last page): the Journal opens
  on a page of today, a new one on a new day (an empty last page becomes today's instead of
  leaving a blank one behind). Past midnight it turns once nothing was written for a minute. An
  older page opened from Days or with the arrows stays for ten minutes without writing, or
  until its quiet **Today** button; then today's is back.
- **No pens on the page** (the owner, 2026-12-13): kind, ink, width, eraser, lasso and undo are in
  the menu of the pen's side button ([duo-wc](../../compositor/duo-wc/README.md), "The pen's
  menu"); `pentool.py` follows its pen. "⋯" in the heading brings a row with that menu (for a pen
  without a button), undo, redo, Clear, Bring back, the notebook, and the earlier and later
  pages; it goes as soon as one writes.
- **The hinge**: a tab on the Journal's edge that faces Today (side by side its right edge;
  stacked its top edge; `hinge.facing_edge`), there only while something is clipped, with a
  paperclip and a dot per thing. A tap opens its tray ("Clipped on Today"): each thing with **Place** (and a cross to take it out unplaced). Placing ink pastes it
  as new strokes at the left margin under what the page holds (at the top when there is no
  room in view); placing an agenda item lays a small paper card on the page, a little askew.
  Placing is one step undo takes back; the eraser rubs a card out. A thing leaves the hinge
  once the page is saved with it.
- Kept: the hinge in `~/.local/share/duo-folio/hinge.json` (`{"v": 1, "items": [...]}`,
  written atomically like the pages; a damaged file is set aside as `.bad`), so what was
  clipped survives a restart. A page's cards are a new optional list in its file,
  `"cards": [{"id", "label", "text", "x", "y"}]` (x and y in page units, as the strokes),
  written only when the page has one: pages written before load as they were, and a page with
  no card is written exactly as before (`v` stays 1). A bad card is left out, never the page.
  A page holding only a card counts as written on (it is not pruned, and has a next page).
  A pencil's or a marker's stroke has an optional `"kind"`; a pen's is written as before.
- **Notifications** reuse duo-shell's daemon and banners.
- The app drawer (duo-wc's own since 2026-11-21, above).

Known limit: only the phone's two panels (DSI-1, DSI-2) are laid out; with an external display
connected the bar and Today are not placed correctly (not handled in slice 1).

Not in slice 1 (the spec's non-goals then): the phone itself (no lock screen,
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
