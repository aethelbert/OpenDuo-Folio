# Changelog

All notable changes to OpenDuo are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/) (0.x until 1.0). The version lives in
the `VERSION` file at the repository root; a build is identified by its UTC date
and git short hash, for example `20261116.71fc19a`.

## [Unreleased]

Development state: `0.1.0-dev`. The first public release will be 0.1.0.

### Security
- An audit before the source was published (2026-12-14; docs/hardware/security.md).
  On one Surface Duo 2 since 2026-12-14: an app gets no calendar without the
  shell's grant and a grant works once, the log has no positions, the keyboard
  and Folio run as before. Not tried there: a restart with a PIN, the picture
  of a huge size, the move of an old PIN.
  - With a PIN the phone comes up locked after every restart. Without home
    encryption, restarting a locked phone opened it.
  - duo-wc no longer logs where the panels are touched.
  - `duoctl` and the stock on-screen keyboard load no code from the user's
    directories.
  - A notification's picture can no longer end duo-wc by claiming a huge size.
  - `duo-lock-helper` moves an old PIN out of the user's `lock.conf` without
    following the path a second time.
  - `duo2-android-task events` reads Android's calendar only for the shell.
  Install duo-wc, duo-shell, duo-folio and android together: an older `duoctl`
  knows no `redeem`, and Today then shows no calendar events.

### Folio
- The dock is a thin line beside an app (20 px instead of 64), and wherever it is
  pushed towards the edge, with a window open too; a short swipe in or a tap on
  its grip brings it back. Settings > Dock and app drawer turns the line off.
- The lock screen is drawn by duo-wc in the theme of the rest and moves: it
  arrives piece by piece, its line fills with the minute, it follows the finger.
  Both tried on a phone stacked, without a PIN, with synthetic touches; side by
  side and the PIN's keys in the simulator only.
- The back swipe shows a small tab in the theme that slides out of the edge with
  the finger, turns the accent's colour (with a tick one feels) once letting go
  goes back, and slips away again. Tried on a phone stacked with synthetic
  touches; side by side and the other themes in the simulator.

### Sound
- The phone's own speakers are much louder and fuller. The amplifiers' gains go up
  16 dB, to the kernel's cap; their compander, which made loud sound 12 dB quieter
  than soft sound, is off; and a sound profile made for these speakers (`audio/`:
  bass by its overtones, an even tone, compression, a limiter) stands before them.
  Measured on one phone; not tried: hours of loud playing, a call after it.
- The speakers' volume goes down more gently: 50 % is 6 dB under full, not 18
  (the volume keys and Settings). The same setting is much louder than before, for
  notifications and ringing too.
- Bluetooth and other outputs keep their sound and their volume curve as they are.

### Installing Folio
- One script from Android to Folio, for people who are not technical:
  `scripts/install-folio.sh`. It installs the tools, fetches and checks the download,
  checks the phone (model, Android's version, battery, OEM unlocking), offers to copy
  the owner's files and counts them against the phone, unlocks after a typed `ERASE`,
  and runs OpenDuo's installer. `--check` only looks. Tried with a pretend phone
  (`scripts/tests/test_install_folio.py`); not on a real one.
- A plain guide for it: [docs/EASY-INSTALL.md](docs/EASY-INSTALL.md), with the
  requirements and the steps at the top of the README too, and one download
  (`Folio-for-Surface-Duo-2.zip`, made by `scripts/build-release.sh`). Its image
  starts in a virtual machine up to the parts that need the phone. The steps on
  the phone are OpenDuo's, tried there once with OpenDuo's own image; with Folio's
  image nobody has followed them yet.
- An image built from this repository keeps getting Debian's updates. It named a
  package repository that does not exist, and every update check would have failed;
  that source is switched off until there is one.

### Development
- A desktop simulator (`scripts/sim/duo-sim`): duo-wc and duo-shell in a window
  on a Linux desktop, both panels and the hinge, the mouse as a finger, a
  control panel for postures, rotation, the power key and the hinge gap.
  duo-wc's `windowed` cargo feature, off by default. Tried on CachyOS with KDE
  Plasma (Wayland): the shell on both panels, taps, spanning, panel power, the
  power key, the tent posture; edge swipes, hinge drags and rotation not yet
  (scripts/sim/README.md). Not tested on a phone.
- Folio (`shell/duo-folio`), an ink-first dual-screen shell, slice 1: a Journal
  of ink pages on the left panel (pen, eraser, lasso, undo, tasks and pins
  cut from ink), a Today panel on the right (date, Next tasks, Messages,
  Now playing, Battery, Pinned note) and one status bar over both panels.
  `duo-sim --shell folio|classic` picks the shell; the simulator's lock, run
  directories and profile are now per checkout. Tried only in the desktop
  simulator on CachyOS with KDE Plasma (both panels, a seeded Journal,
  a notification, a terminal named in the bar, a clean stop). On the phone it
  runs on top of duo-shell's services (lock screen, calls,
  SIM PIN, notifications), with a Folio look for duo-lock and the pen routed
  to the Journal by duo-wc. Tried on one Surface Duo 2: Folio starts on both
  panels; writing and erasing with the Surface Pen work. Not tried there yet:
  calls and the SIM PIN dialog. It started as an opt-in shell and is the
  only one now (below; shell/duo-folio/README.md). Folio's lock screen is one display over both
  panels: the clock and the date once (the upper panel stacked, the left
  one side by side), the way to unlock once on the other panel, and the
  notifications (the app and the summary, never the body; with a PIN the
  app alone) with it on a swipe lock or under the date on a PIN lock
  (tried on the phone with a swipe lock, stacked and side by side; a PIN
  lock only drawn offline). Folio's own app menu and
  shade are drawers that duo-wc moves with the finger (`drawer.rs`: drawn
  where the finger pulls them every frame, settled on a spring); tried on the
  phone with synthetic swipes and in the simulator; the owner reports they
  feel fluid. With Folio, a swipe up over an app carries it (another screen,
  span in the central band, home, a flick across) and swipe-up-and-pause
  opens multitasking as a scrolling column of cards per screen (swipe away
  closes, flick towards the hinge moves); tried on the phone with synthetic
  touches, tuning still to do. `duo-folio-theme` gives every GTK and Qt app
  Folio's look. Folio's own on-screen keyboard (`keysmodel`, `keysplace`,
  `keysview`): Full, Split (the Samesung Universe Fold's split layout, one keyboard
  joined through the middle on a wide screen, a half per screen side by
  side) and Float, a number row (on by default, in the menu), word
  suggestions, haptics, a Resize frame for every edge and a Move mode (a
  floating keyboard also moves by its grab bar or toolbar), kept per
  posture; docked at the bottom it keeps the handle in view under its keys.
  The keyboard is now duo-wc's own (Rust: `fkmodel`, `fkplace`, `fkview`,
  `fkstate`, `glyphs` with the fontdue crate): duo-wc draws it with its
  box shader and cached glyphs, takes its touches before any app and types
  its keys into the seat in the same turn of its event loop; Folio keeps
  the claim, the haptic and the word suggestions (`keyglue`). Its layout is
  the Fold's as measured from the owner's photo, with each letter's second
  sign in its corner (held, it types that). Docked, its background now
  always reaches the screen's bottom and sides (the lift and the side
  indents move the keys inside it); a Linux row under the space bar (Esc,
  Ctrl, Super, Alt, Fn: modifiers for one key, locked, or held; Fn turns
  the number row into F1-F12); themes (Night, Paper, Glass; key and accent
  colours, key opacity) and an optional blur of what is behind it (an
  offscreen two-pass blur, made again only when what is behind changed, at
  most ~15 times a second); Settings > Keyboard has them all. Tried on the
  phone, panels stacked: the background under a lifted keyboard, Ctrl+A,
  Fn, Paper, Glass with the blur, the put-away button in the handle's
  strip. Not tried: Super and Alt shortcuts, held chords, the blur's cost
  on the battery.
  The handle (the swipe-up cue) is duo-wc's own now and sits at the
  device's hardware bottom, its bottom held side by side, whichever way the
  phone is held (stacked as the owner holds it: down the right edge), one
  pill split across the hinge when an app covers both panels; the home
  swipe, the carry and the overview start from that edge, back from the
  other side, nothing from a stacked panel's own bottom. Folio's drop zones
  look as Doors 11's snap zones (a frosted panel, a hairline, 8 px
  corners, the accent and a glow when targeted, a shadow under the landing
  preview). Tried on the phone stacked: the handle on the right edge, the
  swipe left from it going home, back from the left edge, the zones while
  carrying; not tried side by side.
  With the panels stacked the handle is only at the bottom of the device.
  Folio's dock and app drawer are duo-wc's own (Rust; design in
  docs/superpowers/specs/2026-11-21-folio-dock-drawer-design.md): the dock along
  the handle edge (stacked down the right edge of both screens, split at the
  hinge) with the pinned apps, the open ones and the drawer button; a short
  swipe over an app brings it, the swipe on the home screen pulls it and then
  the drawer, a window never the whole display (stacked over both screens with
  the hinge between two rows, side by side on one screen), with search on
  Folio's keyboard, a hold menu (pin, unpin, hide) and dragging to reorder.
  duo-wc reads the apps and the icon theme itself (resvg for SVG icons, on a
  thread of its own) and starts apps with gio launch. Settings > Dock & apps
  sets the grids per posture, the icon size, names and shape, and the hidden
  apps. Folio's Python app menu is gone. Tried on the phone stacked with
  synthetic touches; not tried side by side, the menu, reordering, scrolling.
  The power key pressed twice (within 400 ms) switches the flashlight on a
  closed phone and opens the camera app on an open one (the first press
  still acts at once; no camera app is installed, so it says so in a
  notification). A closed phone's spine glance shows notification icons
  and lights by itself for a new notification and when the charger goes in
  (kernel uevents, no polling). The Journal's Clear page asks first, and a
  cleared page's ink can be brought back, also after a restart. Tried on
  the phone by the owner: the double press on a closed phone (flashlight
  on and off), the glance on a press, the peek, the lock on folding and the
  charger being seen. Not tried there yet: the camera on an open phone, a
  closed phone's glance lighting by itself; the Journal's clear only in the
  GTK test.
  Folio's notification shade is duo-wc's own now (Rust; design in
  docs/superpowers/specs/2026-11-21-folio-shade-rust-design.md): stacked it
  comes down as one sheet over both screens (the upper first, then the
  lower; a finger carried over the hinge goes on pulling), side by side on
  both at once, with the settings on one screen and the notifications on the
  other, on the same glass as the keyboard and the dock. duo-wc reads the
  Wi-Fi, Bluetooth, brightness, battery, torch, rotation, mobile data and the
  player itself and switches them through the shell's helper; Folio only
  sends the notifications and acts on what is tapped. The GTK shade and its
  layer are gone, and so is the lag when pulling it stacked: nothing in
  Python runs while it moves. Tried on the phone stacked with synthetic
  touches (the pull across the hinge, a tile, the brightness, notifications
  with their buttons, dismiss, back, push up); not tried side by side, on
  one screen, or with many notifications.
  Folio is the only shell now. OpenDuo's classic status bars, home screen,
  app grid, quick menu, phone dock and its home wallpaper are removed from
  duo-shell, which keeps the services Folio runs on (notifications, the lock
  screen, calls, the SIM PIN, the volume keys, the peek and glance strips, a
  desk's taskbar); Duo Settings' Home & apps page (the app grid's grid or
  list) goes with them. The session's duo-shell becomes Folio whenever it is
  installed (no flag file); if Folio fails three times in three minutes the
  services run alone for ten minutes (then an hour, then until the next boot),
  stepping aside for Folio only with the screen off and no call. Folio is an
  image component and a package (`openduo-duo-folio`, in the whole-system
  package) and applies its look for the apps at its first start. The pen's
  button and the administrator's remote bring duo-wc's shade instead of the
  quick menu (a desk's tray asks for it too, but the shade covers only the
  phone's panels and not in laptop mode: not on a desk yet). `duo-sim` runs Folio by default. Tried on the
  phone: Folio started on the trimmed duo-shell, notifications and the shade.
  The image build and the packages were not built.
  Android apps open like the phone's own: every Android app is its own
  window again (`duo2-waydroid-props` sets Waydroid's multi-window property
  before every container start, in `waydroid.cfg` and in the base properties
  each start is made from; a phone was found showing Waydroid's whole
  Android screen after an `init -f`), a new Android app fills its panel with
  Android's caption bar out of sight (the full screen duo-wc already had, now
  the default; an app the user brings back to a window is remembered), the
  dock's app list leaves out Waydroid's own launcher entry, and Android's
  "Configure physical keyboard" notice is left out. Tried on the phone
  stacked: Calculator opened in its own window filling the lower panel.
  Not tried: two Android apps at once, an app taken out of full screen and
  opened again.
  Tried on the phone with the panels stacked (synthetic touches: typing
  from both halves, Move, Done; the handle); side by side and one wide
  screen not tried on the phone yet. The Journal's ink keeps every pen
  sample (the stylus backlog), is drawn as curves, and no longer redraws
  and uploads the whole page at every pen move (measured on the phone with
  a finger stroke: GTK's paint 15-28 ms per frame before, a median of
  7.8 ms after; with the real pen not measured).
  Folio's look, after the owner's review: every rounded corner is 8 px
  (duo-wc's `look::CORNER`, Folio's stylesheet and the apps' look; windows
  and multitasking cards stay square). duo-wc's rounded-box shader had drawn
  every radius, border and shadow 2.5 times too large on the phone (it took
  smithay's logical size for physical px); fixed. The shade's round quick
  icons are gone (each was also a tile). A swipe down on the app drawer, or
  back towards the edge it came in from, carries it away with the finger,
  then the dock: the opening backwards. The interface's colours are the
  owner's: Settings > Appearance > Interface colours (six presets or each
  colour by hand) writes `~/.config/duo-folio/colours.json`, which duo-wc,
  Folio and the apps' look follow; the Journal's paper and the pens keep
  theirs. Tried on the phone stacked: the shade and the drawer at 8 px, the
  drawer swiped down, Plum applied and back to Night. Not tried: side by
  side, the Paper preset on the phone, a colour picked by hand on the phone.
  The dock is gone (the owner): its pinned apps are the app drawer's
  favourites, first in the grid with a line under them (hold an icon: Add
  to favourites, Remove from favourites, Hide). The swipe from the absolute
  bottom (the phone's hardware bottom: stacked, the right edge) opens the
  drawer, which comes in from that edge and goes back towards it; held
  stacked or one screen sideways it always does, over an app too, never
  back (swipe and hold still opens the overview; upright, over an app the
  swipe still carries it). Settings > Dock & apps is Settings > App drawer.
  The handle is thinner (4 px) in a 14 px strip along the absolute bottom
  that the windows keep clear of (like KDE's panel), filled with the colour
  of the app beside it as the status bar is (see-through without one, no
  glass); under a docked keyboard the strip is see-through (the blurred
  band there was slow) and the keyboard's put-away button moved to its
  toolbar. A sliver of the drawer's blur that stayed after it closed is
  gone. Multitasking: a card swiped left or right closes, stacked and side
  by side (no more flick across the hinge); a card held still and dropped
  on a screen opens there, in the central band it spans. Tried on the
  phone stacked (synthetic touches); not side by side or one screen
  sideways.
  The drawer and the shade always play to the end once let go, even with
  the finger held still or gone early (a frame that moved nothing visible
  had ended an animation half-way; a cancelled touch left a pull where it
  was). Multitasking opens after a 450 ms hold (was 600), a drawer being
  pulled vanishes at once under it, and opening it and closing an app
  there are felt (feedbackd's button-pressed and window-close, played by
  Folio for duo-wc's `haptic` events). Tried on the phone stacked; the
  vibration itself not felt remotely (feedbackd was seen called).
  The app drawer is narrower and taller: held stacked it runs down the
  right of both panels as one sheet at most half a panel wide, the hinge
  always between two rows of icons at rest; on one screen it is at most
  half the width from a side, or 90 % of the width from the bottom. Unit
  tests only: not yet tried on the phone.
  Folio's new design, "Affluent and modern paper" (the owner's choice,
  2026-12-12): the default interface colours are Micah (a warm grey
  ground, paper cards with a hairline, ink text, a vermilion accent) in
  duo-wc, Folio and Settings, where Night stays a preset. A taskbar along
  the absolute bottom replaces the handle (`taskbar.rs`, `lineicons.rs`):
  the launcher, multitasking and the favourite and running apps where it
  starts (stacked the lower panel, side by side the left one), and the
  clock, battery, network and a notification dot at its far end, which
  open the shade; beside an app it takes the app's colour. Folio's top
  status bar is gone from the phone's panels (the window actions are in
  multitasking, finger writing in the shade). App icons sit on rounded
  plates in the interface's card colour with a hairline (the drawer's
  default shape now), drawn again when the colours change. The type is
  Inter, with EB Garamond for Today's date and its cards' titles
  (fonts-inter, fonts-ebgaramond). Choosing interface colours in
  Settings brings the apps' light or dark style along, and the style is
  light by default, so GTK, Qt and Android apps such as Outlook match
  the interface. Mail links in Linux apps open a new message in
  Android's mail app (`duo2-android-mailto`), and Outlook is the first
  default favourite when Android has it. duo-wc's state names the
  taskbar's room per panel (`taskbar`), and Folio's Journal and Today
  keep clear of it. Tried on the phone stacked: the taskbar with the
  clock, battery and Wi-Fi on the upper panel and the launcher,
  multitasking and four favourites on themed plates on the lower one,
  a tap on the launcher opening and closing the drawer, a tap on the
  clock opening the shade (in Micah), Today and the Journal clear of
  the bar, GTK apps light in Inter. Not tried: side by side, an app
  open beside the bar, the mail handler (Outlook is not installed in
  Android there yet), Android's light mode (Android was stopped).
- Folio's Today shows the next calendar event under the date (a
  vermilion dot, "Design review at 14:00", "... until 15:00" while it is
  on): `duo2-android-task events FROM TO` reads Android's calendar,
  which Outlook syncs to ("Sync calendars" on), and Folio asks every 5
  minutes. Tried on the phone: the helper through sudo (exit 3 with
  Android stopped; the query runs with Android started, and found no
  events, since no calendar account is set up there). Not tried: real
  events, Folio showing one on the phone.
  Fixed the same day: Folio kept the events under a name duo-shell's
  shell already uses for duo-wc's event stream, and failed to start at
  the next start of the session (black panels, duo-shell's services
  alone). Tried on the phone: Folio starts again.
- The taskbar is 64 px deep and drawn after Doors 10X's (the launcher
  as four dots, bigger icons, a lit plate under the launcher or the
  status while the drawer or the shade is open), and its apps move as
  the Surface Duo's dock did: a window opening under them sends them to
  the free panel, and a slide along the strip sends them to the other
  panel; the swipe in from the absolute bottom still opens the drawer.
  A panel left without apps or status shows bare glass with a grip.
  Folio's keyboard now sits above the taskbar instead of hiding it,
  held either way. Tried on the phone stacked, with synthetic touches:
  the apps leaving for the upper panel when Foot moved under them, a
  slide bringing them back, the keyboard beside the strip with all its
  keys. Not tried: side by side, a real finger.
- Folio's home is the journal home with a hinge (the canvas's board
  "1 + 2"). Today: a big serif clock, the day and the next event, then
  tabs: Days (the Journal's pages by date, newest first, with their ink;
  a tap opens one), Agenda (all of today's events in order, then the
  open tasks, each with a clip into the hinge) and Clippings (the pinned
  ink as cards). The Journal: the page's heading in the serif, Next and
  To do cards, the page, then the pens and the earlier and later pages.
  The hinge, on the Journal's edge that faces Today, keeps what was
  clipped across restarts (`hinge.json`) and places it on the page: ink
  as new strokes, an agenda item as a small card (an optional `cards`
  list in the page file; pages written before load as they were). Today's
  Messages, Now playing, Battery and Pinned note tiles are gone: duo-wc's
  shade, its media card, the taskbar and Clippings show them. Tested
  with host tests and GTK pictures in a container, then tried on the
  phone stacked (synthetic taps): Folio starts with the live clock, the
  Days tab and the Journal's heading, Next and To do cards and pens;
  the Agenda tab and the hinge's tray (empty) open. Not tried on the
  phone: clipping and placing, real calendar events, side by side, the
  pen on the hinge.
- A dark theme, and blue by default (the owner, 2026-12-12). Micah's
  accent is the Affluent board's blue, #005FB8, in duo-wc, Folio and
  Settings; a colours file Settings wrote with the first, vermilion
  accent reads as the blue, while colours changed by hand stay. Micah
  dark is a new preset (Doors 11's dark Micah: #202020 ground,
  #2B2B2B surfaces, #323232 cards, white text, Affluent's #60CDFF
  accent). Settings > Appearance's Dark and Light now bring the
  interface along: Dark makes Micah Micah dark, Light makes it Micah again;
  Automatic does the same at the time it switches (`duo-appearance`,
  from its timer and the session only when dark or light changed);
  colours of one's own and presets without a pair are never switched.
  The colours group says plainly that each colour can be changed. Text
  on the accent's fills is white or black, whichever reads better (the
  shade's tiles that are on and its "auto", the keyboard's pressed keys
  and buttons, Folio's accent buttons, the apps' `accent-fg-color`),
  and the Journal's paper takes the accent darker where it would not
  read. Tested with host tests (Settings, Folio, duo-wc), clippy and
  the Appearance page rendered under GTK in a container (Micah, then
  Dark giving Micah dark, Light Micah again, custom colours kept through
  both). On the phone (Light style, no colours file): Folio and the shade
  in Micah with the blue accent, white text on the shade's tiles that are
  on. Not tried on the phone: Micah dark, Dark and Light switching it,
  Automatic's timer, an old red colours file.
- The shade and the app drawer open all the way (the owner, 2026-12-12:
  they sometimes stopped short, most often after a tap on the clock).
  Their springs run over a share of the way but rested by pixel
  thresholds, so they counted as at rest 4 % short, the frames stopped,
  and the picture stayed short until something else drew. They now rest
  only within a thousandth of where they go.
- Held stacked, the app drawer floats: one window in the middle of both
  panels and the hinge, most of the screen (86 % of the width, up to
  84 % of the height), growing from 90 % as it fades in, the hinge
  between two rows at every resting scroll. On one panel it still comes
  in from the absolute bottom.
- The drawer's glass keeps the drawer's rounded corners while it moves:
  the blurred picture under it was a plain rectangle whose square
  corners showed during the animation.
- Back comes only from the device's own edges, never from an edge facing
  the hinge (`back_swipe = both` now means the same as `outer`).
- Stacked, a swipe in from the taskbar's strip (anywhere but the
  launcher) grabs the window there; the launcher's swipe still brings
  the drawer.
  Tested with host tests (duo-wc 613), rustfmt and clippy for the phone
  and the simulator. Tried on the phone stacked (synthetic touches): the
  clock's tap bringing the shade over both panels; the launcher's tap
  opening the floating drawer, the hinge between two rows and its
  glass's corners rounded at rest; Files started from the drawer's upper
  half; a swipe in from the bare strip picking Files up (flung upwards,
  it went home); a swipe from the edge facing the hinge starting
  nothing, from the outer side edge going back. Not seen: the drawer
  mid-float (a screenshot comes too late for its 0.2 s) and the
  intermittent short stop with a real finger (a screenshot draws the
  present, never a stopped frame); side by side not tried.
- The taskbar's apps split across both panels as on the canvas's board 3,
  with one launcher (the owner, 2026-12-12): half on each by default,
  or all on one side (6-0, 3-3, 0-6). A finger along the strip scrolls
  them across the hinge with it, Android-style: they settle at the
  nearest of the three, or a fling carries them on to the next. A window
  opening on one panel still sends them all to the free one, and they
  come back to half each when both are free again. The launcher and
  multitasking go with them (the owner, 2026-12-13): all on one side is
  the whole dock there, six apps and both buttons, and a short grip on
  the strip left bare.
  Tested with host tests (duo-wc 618), rustfmt and clippy for the phone
  and the simulator. Tried on the phone, stacked and side by side
  (synthetic touches, four favourites): flicks to either side and back to
  2-2; an app opened on one panel sent the whole dock to the other. Not
  seen: the row crossing the hinge mid-way, six apps, a real finger.
- Android apps type on Folio's keyboard instead of Android's own (the
  owner, 2026-12-13): it comes when a field in an Android app is tapped,
  the app scrolls clear of it, and the put-away button closes it. Stacked,
  the app goes to the upper panel and the keyboard fills the lower one, as
  for any app. Nothing is installed in Android, and another keyboard
  chosen in its settings is still used as it is. No emoji and no
  suggestions there.
  Tested with host tests (duo-wc 624, android 72), rustfmt, clippy, ruff
  and shellcheck. Tried on the phone with Android's Settings, side by side
  and stacked (synthetic touches). Not tried: other apps, another keyboard
  chosen in Android, a layout other than US.
- Phone pages on one screen, desktop pages across both (the owner,
  2026-12-13), in Firefox and Chromium and either way up: an extension of
  our own for both (`shell/duo-apps/browsers`), told by duo-wc which
  windows span (`duo-wc --web-host`; the state's windows have `wide`).
  Stacked, the desktop page is zoomed out to fit. The page in front is
  loaded again when the layout changes, but never with something typed in
  it, playing, or answering a form. A button switches one site for good.
  Tested with host tests (duo-wc 672, the extension's 12 under node) and
  with both of Debian's browsers in a container.
  Tried on the phone in both: one panel, spanned side by side and stacked,
  typing while spanned; the button in Firefox. Not tried: two windows of
  one browser. Firefox is told to look for it at every start, or a
  profile from before would have used it from the second start only.
- The keyboard's keys are whole however the phone is held (the owner,
  2026-12-13: keys cut off in portrait). The Linux row was wider than the
  keyboard, 10.75 keys on 10, and lost both ends; a floating keyboard could
  reach under the taskbar; labels, suggestions and the hints while resizing
  ran out of narrow keys; at its smallest the rows were slivers. A test now
  lays out every page in every layout, way of holding, row option and
  extreme of one's own adjustments, and finds each key on the panel, clear
  of the others and of the taskbar, with its label inside.
  Tried on the phone with the owner's settings: side by side, stacked, one
  panel upright and on its side.
- Started in dark, Folio drew the Journal's eraser and lasso in black on
  the dark page: it built the Journal before it read the theme. Tried on
  the phone.
- Names of our own for what Folio is after (the owner, 2026-12-13: no
  copyrighted ones): the themes are Affluent, Currier, Doors 95 and
  Metronome beside Skeuomorphic, Neumorphic and Ink, in Settings, the files
  and the code; the README has the list. `colours.json` from before with a
  theme by its old name reads as the default.
- The README shows and tells what Folio is today; its pictures are the
  simulator's. CI checks the pictures in subfolders too.
- Themes, and dark for everything (the owner, 2026-12-13): one look
  everywhere, Affluent by default, in place of the mixed type and the
  interface-colour presets. Seven in Settings > Appearance, each a small
  picture of itself: Affluent (Open Sans, as the original's font is not free to ship;
  8 px corners, a little glass), Skeuomorphic, Neumorphic, Currier (the
  warm paper and the serif of before), Doors 95, Metronome and Ink. A theme
  is type, corners, colours and what buttons, wells and sheets are made of
  (duo-wc `material.rs`, Folio `material.py`), each in light and dark;
  duo-wc, Folio and Settings take one at once, other apps when they start
  again. Colours of one's own go on top of a theme. A Dark button beside
  the brightness in the notifications' sheet turns the whole phone dark or
  light: the interface, the Journal's paper (ink written in navy is shown
  light there; the pages keep their colours), GTK and KDE apps, Android's
  when it runs. Folio also applies light or dark at its start: apps had
  stayed dark beside a light interface.
  Fixed on the way: the lines between notifications were missing until the
  sheet was drawn again (springs now rest exactly at their target); a
  notification's banner was as wide as its text, off the panel's edge, and
  kept the height of the one before it, its buttons cut off; the taskbar's
  clock was up to 5 s late at the minute.
  Tested with host tests (duo-wc 664, Folio 188, Settings 220, shell 448),
  rustfmt and clippy for the phone and the simulator, the GTK tests in
  containers. Tried on the phone side by side with synthetic touches:
  Affluent, Skeuomorphic and Neumorphic chosen in Settings, the Dark button
  with Settings open, banners, typing in Neumorphic, multitasking in it
  (none of its frames late). All seven seen in the simulator and, for apps,
  in a GTK container. Not tried on the phone: the other four, a real
  finger, stacked, Android apps and Automatic following, KDE apps.
- Multitasking moves on springs and no longer takes one out of what one
  is doing (the owner, 2026-12-13): a light blur, the taskbar staying,
  every card with its app's icon and title, a flick, a throw or a catch
  going on at the finger's speed. A tap on anything that is not a card
  puts it away, also one that drifts; with nothing open it says so. The
  windows keep their size while it is there (the keyboard's room was
  given back and taken again as it closed, which laid them out twice:
  12 of 35 frames late; none since).
  Open apps have a dot under their icon in the taskbar, the focused one
  a longer one in the accent, as in Doors 10X and 11; all of them are
  there, favourites that are not open making room first.
  Tested with host tests (duo-wc 646), rustfmt and clippy for the phone
  and the simulator. Tried on the phone with synthetic touches, stacked
  and side by side: 48 frames in and out, 11.1 ms apart, none late; the
  ways to close it, a scroll, a card thrown, sprung back, opened and
  carried to the hinge. Not tried: a real finger, the dark theme.
- The notification shade is a sheet that floats out of the taskbar's clock
  (the canvas's B, the owner, 2026-12-13) instead of covering both panels:
  the date, the notifications, brightness and eight switches in one row,
  beside the clock held either way, with the page next to it in view and
  the other panel still its app's to write on. A tap on the clock brings
  it and puts it away, a swipe down from the top brings it with the
  finger; pushing it up or back, a tap beside it or back closes it. The
  sun beside the brightness switches automatic brightness, and holding a
  switch opens Settings (the shade's gear pointed at a file that was not
  there). Gone: the second pull, the tiles with names, and the
  notifications' own buttons. The pen works on it (before, its tip went to
  the app underneath).
- The taskbar shows the icons of up to three apps with notifications
  waiting beside the clock, in place of the dot; its apps make room.
  Tested with host tests (duo-wc 631), rustfmt and clippy for the phone
  and the simulator. Tried on the phone, side by side and stacked
  (synthetic touches, made-up notifications): opening, closing, pulling
  half-way, scrolling, dismissing, brightness, do not disturb, Settings
  from a held switch, the sheet over an app. Not tried: a real finger, the
  pen on it, the player row, one panel alone, the dark theme.
- The pen's side button opens a ring of tools round the pen, over any app
  (the owner, 2026-12-13): pen type, colour, width, eraser, lasso, undo and
  Screenshot, which puts the panel's picture in its place to draw on in one
  go; Done writes it and copies it. Held, the pen goes to an entry and lets
  go there. The Journal and a screenshot follow all of it, other drawing
  apps the eraser and undo. `pen_button = menu` is the default now; Settings
  > Pen has Pen menu, Right click and Nothing.
- The phone's buttons (the owner, 2026-12-13). Power with volume down takes a
  screenshot of both screens: it is kept and copied at once, and a card shows
  it for 6 s with Annotate (the pen's tools on both screens, Done writes the
  same file again) and Delete. Power held brings a new power menu, the
  compositor's own: Lock, Screenshot, Restart, Power off as large buttons in
  the theme (Folio's GTK one is gone). Power pressed twice does what is chosen
  in the new Settings > Buttons, one thing while the phone is open (the camera)
  and another while it is shut (the flashlight); on an open phone the screen
  now waits 0.3 s for a second press before it goes off.
- The clock is on 24 hours or with AM and PM, as Settings > Date & time or the
  held clock on Today says (before, only as the region has it): Today, the
  taskbar, the notifications, the lock screen. Today shows the next alarm of
  GNOME Clocks under the date.
  Tested with host tests (duo-wc 720, Folio 201, shell 445, Settings 232),
  rustfmt and clippy for the phone and the simulator, the GTK tests in
  containers, the simulator in all seven themes and stacked. Tried on the
  phone side by side with a scripted key device: the screenshot, its card, the
  menu, both double presses, the locked phone, the two Settings pages, the
  AM/PM clocks and two made-up alarms, and GNOME Snapshot opened by the double
  press, also from a dark, locked phone. Not tried: the real keys, Restart and
  Power off from the new menu, an alarm ringing.
- The Journal opens on a page of today, always, and shows nothing but the
  page: no pens, eraser or arrows ("⋯" in the heading brings what is not in
  the pen's menu), and the hinge's tab only while something is clipped.
- Copying in one native app and pasting in another works: the compositor
  never told the focused app what is in the clipboard.
  Tested with host tests (duo-wc 702, Folio 198, Settings 220, shell 448),
  rustfmt and clippy for the phone and the simulator, the GTK tests in
  containers; in the simulator the ring in five themes, a screenshot drawn
  on, lassoed, erased, undone, kept and pasted in an app. Tried on the
  phone with a scripted pen (duo2-touchd's own device), side by side and
  stacked: the ring clicked and in one move, an ink, the marker, the eraser
  and undo on the Journal, a screenshot of the Journal and of a terminal
  drawn on, kept and pasted into an app, or discarded. Not tried: a real
  hand and pen, the lasso on the phone, Rnote or Krita with the ring, the
  Journal over a midnight.

### Hardware
- Mainline Linux 7.3 on the Surface Duo 2 (SM8350) with Debian 13 (trixie).
- Both panels at 90 Hz, GPU acceleration (Mesa freedreno/turnip), touch on both
  panels including stitched mode across the hinge.
- WiFi, Bluetooth, modem calls (2G fallback), SMS, mobile data, eSIM, GNSS
  location, speakers, microphones, haptics, cameras, hardware video decoding.
  Wake-on-WLAN is built but off by default and not tested yet.
- Sensors: accelerometers, hinge angle and posture, ambient light with automatic
  brightness, proximity, magnetometers (the screen off at the ear during calls
  is built, not yet tried in a real call).
- Deep sleep with timed autosleep, wake sources, battery health figures and
  temperature handling; Microsoft's "Long Life" charge hold exposed (where it
  stops charging is not measured yet).
- Boot splash on both panels, shown from the initramfs; a rescue boot entry.

### Compositor
- Own dual-screen Wayland compositor (Smithay): windows span or snap across the
  panels, laptop and desktop layouts, rotation, screen casting, idle inhibit,
  XWayland.

### Shell & Settings
- Touch-first home screen, app drawer, on-screen keyboard with word completion
  and Hungarian accents, lock screen with PIN.
- Settings: network, display, appearance (light/dark), battery, sound, mobile
  and eSIM, hotspot, Android apps, pen, security, developer options, and an
  About page with the OpenDuo version, build id and kernel.
- System updates and backups with snapshots; Settings > Updates checks daily,
  shows what's new, installs with a snapshot first (on the charger or at 50 %
  battery), can install at night (off by default), and offers a testing channel
  in developer mode.
- Settings > eSIM reads the operator's activation code from its QR code: with
  the camera (the ultra-wide first, a live view) or from a picture such as a
  screenshot; typing it stays as the third way. Factory test profiles are
  marked as such, a download shows its progress, and a finished download
  offers to switch to the new profile.
- Settings > SIM card chooses the SIM in use: the SIM card in the tray or the
  eSIM. The modem takes calls, messages and data only on its first logical
  slot, so the chosen SIM is moved there (`duo2-sim use`); switching on an
  eSIM profile while the tray's SIM is in use offers the switch.

### Pen
- Surface Slim Pen 2 (the pen tested): pressure, tilt, eraser, the Bluetooth top
  button, scrolling, haptic feedback for apps, pen firmware update.
- Charging the pen in the Surface Duo 2 Pen Cover: kernel patch 0150 gives
  userspace the cover's wireless power transmitter (TLMM GPIO 39), off at boot;
  `power/duo2-pen-charger` switches it by the stock rule while Settings > Pen
  "Charge pen from phone" is on. Tried on the phone (2026-11-20, kernel
  `7.3.4-duo2-ga18b1aa0d`): off at boot, on when switched on; the pen's own
  charge was not measured.
- The pen's writing feel comes from timing rather than a fixed beat: an
  irregular grain that follows speed and pressure, a firmer tick at the touch
  and on sharp turns.

### Apps
- Android apps through Waydroid, with clipboard, notifications and names.
- Video playback in the browser with hardware decoding.
- Pen-aware games and tools, for example Nibfair.

### Install
- A release image (root and ESP, built from OpenDuo's own packages, so updates
  work from the first start) and one script on a Linux computer,
  `scripts/install-openduo.sh`: it backs up every partition of the phone
  (checked), partitions, writes the images and the WOA UEFI (pinned downloads,
  checked), and never touches the modem's partitions or another phone.
- No vendor file in any image: `duo2-stock-import` reads the firmware, the touch
  runtime, the sensor calibration, the camera tables and the power profile from
  the phone's own stock partitions at the first start, then restarts once.
- Tried end to end on a phone put back to stock Android: the installer (about
  4 minutes from a computer), the first start with the firmware import, and
  the way back to Android ([docs/RESTORE.md](docs/RESTORE.md)).
- The installer numbers its steps, says how long each one usually takes and
  took, shows the progress of the big copies (percent, speed, time left), and
  explains "no permissions" from adb or fastboot on Linux; `udev-rules.sh`
  (next to it in the release) sets up the USB access once.
- WiFi works from the first start: the image enables `wpa_supplicant@wlan0`
  with an empty configuration that Settings > WiFi saves networks into.
- The first start's clock begins at the image's build date instead of a date
  months earlier, until the network sets it.

### Security
- Firewall closed by default; SSH only in developer mode, key login only.
- Optional encryption of user data tied to the PIN (fscrypt, direct boot,
  recovery key).
- Bug reports with personal identifiers masked.

### Fixed

- Slow starts: Android stays (frozen, no CPU) for an hour after its last
  window instead of 5 minutes, less when memory is short, so the next app does
  not wait for it; Settings, the Journal and the shell are compiled when they
  are installed, not at every start; duo-wc runs the processor at full speed
  from the start of an app to its first picture (systemd gives it the files,
  no app can reach them) and logs how long each took. Measured on the phone,
  from cold: Files 1.5 s -> 1.0, Calculator 1.0 -> 0.7, Firefox 3.5 -> 2.8
  (docs/hardware/app-starts.md).
- Kernel: the memory's speed follows the CPUs (`0151`, `0152`: the bandwidth
  monitors); copying memory is two to five times faster. The phone's kernel
  since 2026-12-14, `7.3.4-duo2-g8fedc4c09`; the battery's draw was not
  measured.
- Kernel: reading a speaker amplifier's temperature no longer wakes the
  amplifier (`0153`), which could hang the whole phone when a recording started
  at that moment (docs/hardware/audio.md). Tried on one phone.
- Kernel: the phone's two loudspeakers may play 6 dB louder (`0155`), and a gain
  limit is now one amplifier's, no longer every amplifier's (`0154`): the
  earpiece keeps its own. The phone's kernel since 2026-12-14,
  `7.3.4-duo2-g08753cec9`, tried with a minute of loud music; not tried: longer,
  a call. There is no speaker protection.
- The updates purged the package of the kernel that `duo2.conf`, the last way
  back, boots: it would have started without its modules (WiFi, touch).
  `duo2-boot obsolete` spares it now, and `scripts/duo2-promote --packaged`
  gives `duo2.conf` the running packaged kernel. Done on the phone; not
  started from that entry.
- `duo2-try`: the kernel modules it installs are root's on the phone, not the
  session user's, who could have swapped one.
- Settings > Android apps > Google Play: registers this Android with the
  owner's Google account, which ends "This device isn't Play Protect
  certified". Apps that ask for Play Integrity's device proof still refuse
  (docs/hardware/android.md). On the phone the number is found; not tried with
  a Google account.
- Folio: the swipe in from the absolute bottom starts after 20 px instead of
  48 and takes a thumb's arc (up to ~53 degrees off straight in); on the
  taskbar one at an angle did nothing at all. A quick flick always goes home,
  and near a panel's ends it no longer ends in a split. An app can be dragged
  straight to the other display, the finger lifting at the hinge and going on
  beyond it: one leaving fast, or over the "both screens" pad, was dropped
  for good (compositor/duo-wc/README.md).
- Folio's keyboard: against the left edge on the left screen and the right
  edge on the right one; the whole lower display stacked; every type keeps its
  own size, place and rows; Resize also moves it by its middle. This and the
  swipes above: tried in the desktop simulator; on the phone, stacked and with
  made-up touches, the keyboard on the whole lower display, the drags across
  the hinge both ways, the flicks home and the drawer. Side by side and
  Resize: not on the phone yet.
- The camera app stayed black once another program had looked at the cameras
  (Chatty does each time it starts): the sensors share one input, and
  libcamera did not notice that it had been turned to another sensor. Fixed
  in the libcamera packages (0.7.2-1~duo2.4). Tried on the phone: through
  PipeWire all four cameras start after another program listed them, and GNOME
  Snapshot runs live (the pictures themselves were not looked at).
- A screenshot's shutter sound stopped the speaker for every sound after it,
  a ringing call's too: feedbackd's sound library jams PipeWire on a sound
  above 48 kHz, and Debian's two shutter sounds are at 96 kHz. Folio's
  installer puts copies at 48 kHz where sounds are looked for first. Tried on
  the phone, muted: a ringing sound plays on after the shutter; before, it
  did not.
- An app brought forward again covered its own dialog: pressed twice more,
  the camera app hid the portal's question whether it may use the camera, and
  waited for ever. A window now brings its dialogs with it, the portal's too
  (which name no parent), also back from home. The portal is known by its
  program file, not by the name a window gives itself, so another app cannot
  hold a window in front this way. Tried on the phone with GNOME Snapshot's
  question, a portal file dialog and a made-up window with the portal's name.
- The power key's double press found no camera app installed since the app
  drawer was last opened: it looks at the installed apps again now.
- Today said "27 °C unknown" when the weather station reports no sky; it shows
  the temperature alone.
- A time zone set while the phone runs shows at once everywhere: the taskbar,
  the shade and the Journal's page of today kept the zone they had started
  with. Tried on the phone (UTC and back, the taskbar and Today's clock).
- The night's system update counted as failed when a package changed its own
  files beside the phone's firmware (`wireless-regdb`): all 61 packages were
  in, and the phone said they were not. Only a file no package owned counts
  now (`aptplan.protected_changes`). Tried on the phone with that update's
  own snapshot and packages; not with another update yet.
- A phone that froze right after an update could come back with OpenDuo's
  own scripts and services empty (no mobile network, no automatic sleep): the
  packages' installers wrote them without syncing. Every package and the
  updater now sync before the update counts as done. Settings > Updates also
  says plainly that it does not install while a test kernel runs.
- WiFi could stop working (connected, nothing getting through) or crash, and
  once a failed recovery wedged the whole phone: the link to the WiFi chip ran
  at PCIe Gen3, where it reported errors; it is held at Gen2 now, as the stock
  kernel does. A WiFi firmware that stops answering without crashing is now
  restarted by the driver (a few seconds without WiFi instead of hours).
- On a fresh install the sensors only logged what they would do: rotation,
  the poses, the peek screen, the hinge text and blanking a closed phone did
  nothing until Settings > Rotation & poses > "Use the sensors" was switched
  on. They are on from the start now; an update switches them on where the
  configuration was never changed.
- A closed phone goes dark also with "Automatic poses" off (it lights again
  when opened, in the pose it had), and also when it was already closed as
  the sensors started (the hinge angle decides while the posture sensor has
  said nothing yet: one night the panels of a closed phone stayed lit).
- Automatic sleep was held on every fresh install (a bring-up default), so
  the phone never slept, closed or not. It is on from the start; an update
  removes the hold the installer made and keeps one switched off by the user.
- The first start's firmware import refused a phone whose copy of the sensor
  configuration beside its registry was older than the registry itself (the
  sensors step failed, so no touch, WiFi or sensors). It now checks what the
  sensor DSP reads: the registry's version against the vendor configuration's
  (issue #1).
- An eSIM download that failed said only lpac's internal step name (for
  example `es9p_initiate_authentication`); it now says what went wrong (no
  internet, what the operator's server answered, a confirmation code missing)
  with the step under it, logs the steps (`journalctl -t duo2-esim`, no
  identifiers), and a download counts as done only when the chip lists the
  new profile.
- The eSIM page started two lpac processes at once, and one of them could
  crash; lpac now runs one at a time.
- `duo2-sim primary 2` could never make the eSIM the SIM in use: the modem
  opens the primary subscription only on its first logical slot, and the
  request on the second one was refused. It now moves the slot there.
- A network saved in Settings > WiFi no longer leaves wpa_supplicant's
  configuration, with the network's key, readable by every user.
- The image no longer carries the D-Bus machine id made during its build
  (the same on every phone): D-Bus reads the phone's own, made at its first
  start.
- The lock screen's keypad digits sit in the middle of their circles.
- A new kernel's health check read the compositor and touch as failed while
  they ran, so every packaged kernel went back to the previous one.
- An update no longer stops Android apps from starting on a phone whose
  Waydroid was patched by an earlier version of OpenDuo's patch.
- An Android app on one panel is fitted into its window again after the phone
  is turned and after it leaves a span or full screen; it used to come up cut
  off (not tested on the phone yet).
- Starting an Android app while Android is not running shows "Starting
  Android apps..." on that panel, and its window opens there even when it
  takes Android ~20 s to start (not tested on the phone yet).
- USB data to a computer works again (networking, the serial console), also
  after the cable is unplugged and plugged in again: the USB controller follows
  the role the USB-C port reports and starts afresh on every attach. USB
  tethering is not tested yet.
- The video decoder no longer stays stuck until the next restart after its
  firmware crashes: the kernel restarts the firmware. A video the decoder
  cannot play no longer leaves a kernel warning behind.

### Tooling
- Image build from the repository (`scripts/build-images.sh`), kernel and
  initrd try-boot with automatic fallback, install scripts for a running phone.
- Test suites for the shell, settings, maintenance and devmode components.
- One version source (`VERSION`) stamped into `/etc/os-release`, Settings >
  About, bug reports and the packages' versions.
- Over-the-air updates without reflashing: a Debian package for every OpenDuo
  component, built reproducibly in containers; a signed apt repository with
  stable and testing suites, published by a release workflow; packaged kernels
  with their own boot entries, boot counting, health checks (compositor, touch,
  network) and automatic fallback to the previous kernel ([docs/UPDATES.md](docs/UPDATES.md)).
