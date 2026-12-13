# Folio dock and app drawer (design)

Agreed with the owner on 2026-11-21, piece by piece in conversation; this document writes it
down for the builder. Project 3 of the agreed order (keyboard, handle and zones, **dock and
drawer**, home screens).

## Why

The owner wants Folio to replace the stock UI of their Surface Duo 2 with something that feels
like the Pickle Fold and the Duo's Android: a short swipe brings a dock with the apps they use,
and a compact app drawer opens from it as a window, never a full-screen sheet. Speed matters to
them above all ("efficiency and performance are key"); they chose that everything Folio draws
and the user touches lives in duo-wc, in Rust (architecture A), and for this project that the
app list, the icons and the launching are Rust too (approach 1 below).

## What the owner decided

- **The swipe from the handle edge** (the device's hardware bottom, `handle::home_edge`):
  - over an app, a **short swipe shows the dock**; keep going and it is today's carry or go
    home (`windrag`), a pause is multitasking (the overview), as today;
  - on the home screen, a short swipe shows the dock and a long swipe opens the drawer
    straight away (as the app menu opens today).
- **The dock's place**: stacked (panels turned 270, the owner's "portrait, two screens") it
  runs **down the right edge of both screens**, along the handle; side by side (rotation 0)
  along the bottom. (The owner picked this over a bottom bar on the lower screen.)
- **The dock's contents**: the pinned apps, a divider, then the **open apps** with a dot; the
  drawer button is always there, last.
- **The drawer**: a window with Folio's rounded corners and a margin all round, **never the
  whole display**; smaller icons than today's menu; the grid's columns and rows can be changed.
  **Stacked it spans both screens and is laid out as if screen continued across the hinge
  gap**, so the proportions are right and no icon is cut in two by the hinge. **Side by side
  it opens on one screen**, the one swiped on (the owner chose this over one window across
  the hinge).
- **What can be customised in the drawer**: icon size and labels (on/off), icon shape (as each
  app draws it, or fitted into one shape), hiding apps. **The grid's columns and rows are kept
  separately for stacked and for side by side** (the owner, after the builder check), as the
  keyboard keeps its size per posture; stacked rows count across both screens. **Not**: an own order or folders (the
  owner left that out: A to Z).

## Settled after the builder check

A reviewer read this document as its builder would and asked four questions: the grid per
posture (the owner chose separate grids, above); the carry over an app, the drawer following
the finger, and the icon shapes on a plate (my calls, marked where they are written below).

## Proposals the owner accepted ("looks right")

- The dock hides when the user taps elsewhere or opens an app; no timer.
- The dock does not stay on the home screen permanently for now (it would cover the Journal's
  edge); project 4 (home screens) may revisit it.
- The drawer has a search box at the top, typed with Folio's keyboard (duo-wc's own); apps are
  A to Z. The drawer closes on a tap outside it, a back swipe, or opening an app.
- Press and hold an icon in the drawer or the dock: a small menu with **Pin to dock / Unpin**
  and **Hide** (the hide entry in the drawer only). Pinned apps are reordered by dragging them
  in the dock.
- A Settings page (Duo Settings) holds the grid's columns and rows, icon size, labels, icon
  shape (as drawn / rounded square / circle) and the list of hidden apps. Hidden apps stay
  findable by search.

## Goals

- Swipe to dock on screen in the same frame the finger crosses the threshold; the dock follows
  the finger in, as the drawers do today (`drawer.rs`), at the panel's rate (90 Hz).
- Drawer open, scroll and search at the panel's rate with no dropped frames once the icons are
  cached.
- Tap to app start without Python anywhere on the path.
- Everything above in both postures (stacked, side by side) and with one panel in use.

## Non-goals

- Home screen pages, wallpapers, a permanent dock on the home screen, long-press edit mode
  (project 4).
- Own order, folders, icon packs, notification badges on icons, recent apps in the drawer,
  widgets.
- The classic shell: its dock and app grid stay as they are (all of this exists only when
  Folio is the shell, as `handle_plan` checks today).

## Anti-goals (it fails even if it works)

- Python on the swipe-to-dock, drawer-drawing or tap-to-launch path.
- A drawer that covers the whole display, or rows cut by the hinge when it is at rest.
- The compositor stalling while icons load (a dropped frame while the dock follows the finger).
- The short swipe breaking today's carry, go-home or multitasking.

## Constraints

- duo-wc is Smithay on one calloop thread; Rust 1.100 in the `duo-wc-cross:trixie` image;
  `cargo fmt`, `clippy -D warnings`, `--locked` (AGENTS.md). New crates go through the same
  build (`build-aarch64.sh`); prefer small pure-Rust ones.
- The phone: 48 desktop files, icons nearly all SVG (Adwaita, hicolor; breeze present; the
  session's theme is `Adwaita`, `org.gnome.desktop.interface icon-theme`). Panels 538 x 757
  logical each upright (757 x 538 turned), scale ~2.x; the hinge gap is
  `layout::HINGE_GAP_PX` (66 physical px).
- duo-wc runs as the session user (`duo`): `$XDG_CONFIG_HOME` and `$XDG_CACHE_HOME` are the
  owner's.
- Device safety rules in AGENTS.md apply to testing on the phone (timed autosleep holds,
  leave it as found, check `locked` before restarting the session).
- English only in code, comments, docs.

## Approaches (the owner picked 1)

1. **Everything in duo-wc, Rust** (picked). duo-wc reads the desktop files and the icon theme
   itself, rasterises SVG icons (`resvg`; PNG with the `png` crate it already has), caches
   them, keeps the settings in a JSON file Settings writes, and starts apps through
   `gio launch <path to .desktop>` (a short-lived helper process: GLib keeps the Exec field
   codes, `DBusActivatable` apps and the rest right). For: nothing but Rust between the finger
   and the pixels or the launch; architecture A. Against: the most new Rust (app list, icon
   lookup, layout, scrolling, search); the first rasterisation takes a moment before the
   cache exists.
2. duo-wc draws and takes touches; Folio's Python lists apps, renders icons to files with GTK
   and launches with Gio on a tap. Less new Rust and reuses working code; Python stays on the
   refresh and launch paths and two processes must agree on the list.
3. Restyle today's GTK app menu as a window and add a GTK dock. Quickest; against the speed
   goal and architecture A. Dropped.

## The design

### Pieces (suggested modules; the builder may split differently)

Pure modules first, each unit-tested without Smithay, the way `fkmodel` / `fkplace` /
`fkview` / `fkstate` split the keyboard:

- **`apps.rs`** (pure): parse desktop entries from the XDG data dirs
  (`$XDG_DATA_HOME/applications`, then `$XDG_DATA_DIRS`/applications; the first file with an
  ID wins); keep `Name` (localised for the session's language with the plain key as the
  fallback), `Icon`, `Keywords`, `StartupWMClass`, `Exec` basename; drop `NoDisplay=true`,
  `Hidden=true`, `Type` other than `Application`, and entries whose `OnlyShowIn` /
  `NotShowIn` rule them out (treat the desktop as `GNOME`, as duo-shell does). Sorted A to Z
  by name, case-insensitive. Rescan when the drawer opens if any applications directory's
  mtime changed (cheap: ~50 files).
- **`appmatch`** (pure, may live in `apps.rs`): an open window's `app_id` to a desktop ID:
  `app_id + ".desktop"`, then `StartupWMClass`, then case-insensitive ID / Exec basename.
  Unmatched windows still get a dock slot with a generic icon and the `app_id` as the name.
- **`appicons.rs`** (`icons.rs` is taken: the compositor's own small pictures): theme lookup (pure part: the search order for a name and a size through
  `index.theme` directories and `Inherits`, then hicolor, then `/usr/share/pixmaps`; an
  absolute `Icon=` path used as is); rasterising (`resvg` for SVG, `png`) to premultiplied
  BGRA at the size asked in physical px; the shape mask (as drawn / rounded square / circle:
  "as drawn" leaves it alone; for the shapes the icon is **not cut**: it is scaled to about
  70 % onto a plate of that shape in Folio's Paper colour, as Android puts icons not made for
  masking on a white plate; my call after the builder check, as desktop icons have their own
  outlines that a cut would clip). A disk cache
  under `$XDG_CACHE_HOME/duo-wc/icons/`, keyed by the file's path and mtime, size and shape.
  **Rasterising never runs on the compositor thread**: a worker thread fills a queue, the
  loop takes finished icons through a calloop channel; until an icon is ready its slot shows
  a quiet placeholder (a rounded square in Folio's raised colour).
- **`dockmodel.rs`** (pure): the dock's items (pinned in their order, the divider, the open
  apps most recently used first, without those already pinned; the drawer button last) and
  their places along the device's hardware-bottom edge: stacked, one strip down the right
  edge of both panels, **centred on the hinge and skipping the gap** (no icon under it);
  side by side, one strip along the bottom of both panels, likewise centred on the hinge; one
  panel in use, that panel's edge. When the items do not all fit, the oldest open apps go
  first (they are in multitasking); pinned apps and the drawer button always show. A running
  dot under (beside, stacked) open apps.
- **`drawermodel.rs`** (pure): the drawer window's rectangle and the grid inside it.
  - Size: from the posture's columns and rows (`grid.stacked` or `grid.side`) and the icon
    size, capped so a margin stays all round (the window never reaches the panel's edges; suggested at most ~90 % of each
    dimension); more rows than fit scroll inside the window.
  - **Stacked**: one window over both panels in one continuous coordinate space that
    includes the hinge gap (as a spanned window is laid out), so spacing and proportions run
    on across the hinge. **At rest no row sits under the hinge**: the layout and the scroll's
    resting positions keep the gap between two rows; while scrolling, rows pass under it as a
    spanned app's content does.
  - **Side by side**: on the panel the swipe or the dock tap came from, centred on it.
  - Search: the visible apps are those whose name or keywords contain every typed word
    (case- and accent-insensitive), hidden apps included while a search is typed.
- **`dockprefs.rs`** (pure): the settings in `$XDG_CONFIG_HOME/duo-folio/dock.json`:
  `{"v": 1, "pinned": [desktop IDs], "grid": {"stacked": {"columns": n, "rows": n},
  "side": {"columns": n, "rows": n}}, "icon_size": "small" | "medium" | "large", "labels":
  bool, "shape": "app" | "squircle" | "circle", "hidden": [desktop IDs]}` ("side" also serves
  one panel in use); defaults when the file is missing or a field is bad; re-read when its mtime
  changes (as `fkplace::Settings` does for keyboard.json); written atomically (temporary file
  and rename) when the dock changes it (pin, unpin, reorder, hide). The first time there is no
  file, `pinned` is seeded from the classic shell's pinned list
  (`$XDG_CONFIG_HOME/duo-shell/dock.json`, `{"pinned": [...]}`, apps no longer installed
  dropped, as `duoshell/dockmodel.py` reads it), else the first four installed of
  `dockmodel.DEFAULT_PINNED`.
- **`dockview.rs`** (pure): items to draw (boxes, icons, text) and hit areas for the dock, the
  drawer window, its search field, the long-press menu, like `fkview::view`.
- **`dockstate.rs`** (`impl DuoWc`): showing and hiding the dock and the drawer, their
  touches, scrolling with momentum (a spring, as the drawers settle today), the long-press
  menu, drag-to-reorder in the dock, launching, and drawing through the existing renderer
  pieces (`fx::Gfx` rounded boxes, `glyphs` for text, textures for icons; the drawer may use
  `blur.rs` behind it if the builder finds it cheap enough; not required).

### Gestures (in `input.rs`'s edge swipe from the home role)

- **Over an app the carry is exactly today's** (my call, after the builder check: the owner
  tuned it, and the anti-goals forbid breaking it): the window is picked up at `SWIPE_MIN` and
  shrinks under the finger as now; the dock is not drawn while the window is carried. When the
  finger lifts **before `windrag::SWIPE_HOME_SHARE` with no other target** (the window goes
  back to its place, which today is all a short swipe does), the dock comes in on a spring
  and stays (until a tap elsewhere or a launch). Lifted over another target (the other
  screen, a half, the span pad) or past the threshold, the window goes there or home as
  today and no dock shows. A pause (`gesture::HOLD_MS`) is the overview, as today.
- **On the home screen** (no app on that panel) the dock comes in with the finger from the
  first few px, drawn at the finger's depth each frame (as `drawer.rs` does). Going on, the
  **drawer window follows the finger** in from the handle edge, as today's app menu does
  (my call: the owner confirmed today's drawers feel fluid), and settles open or closed on
  the drawers' spring and rules (`drawer::settles_open`: `OPEN_SHARE`, `FLING`); it can be
  pushed back the same way. Lifted short of the drawer, the dock stays. This replaces
  today's Python app menu drawer.
- A tap on a dock icon: pinned and not open, start it; open, bring its front window forward
  (restoring it if set aside), on the panel it is on. The drawer button opens the drawer.
- While the dock or the drawer is up, a tap outside them closes them and is not passed on.
  A back swipe closes the drawer, then the dock.

### Launching

- `gio launch <absolute path of the .desktop file>` as a child of duo-wc, never waited on
  (reap it), in **the same environment the shell's launches give apps today**: the session's
  (`/run/duo-wc/session.env`) plus the app settings from `/etc/environment.d/*duo2*.conf`
  (Qt's Wayland platform, the phone layout, the dark Breeze settings) and the session
  script's `XDG_DATA_DIRS` with the Flatpak exports (`compositor/duo-wc/dist/session`); the
  builder check found duo-wc's own environment lacks both. The same `XDG_DATA_DIRS` is the
  one `apps.rs` scans. duo-wc sets its own `launch_hint` for the panel the tap came from
  (as `expect_window` does), so the new window opens there, and hands the child an XDG
  activation token (`XDG_ACTIVATION_TOKEN`) it made, so the window may take focus.
- A launch closes the drawer and the dock at once (the app's window comes in its own time).

### Search and the keyboard

- The search field is duo-wc's own: a tap on it shows Folio's keyboard (duo-wc's, `fkstate`)
  and its keys go into the field instead of a client (a compositor text sink next to
  `osk_type`); the keyboard's suggestions are off for it. Backspace, Enter (opens the first
  result), and the keyboard's put-away button work.
- Stacked, the keyboard sits on the lower panel; the drawer's results start at its top, so
  they stay in view above the keyboard.

### Settings (Duo Settings, Python, as the keyboard's page does)

- A new page or group (the builder places it; suggested a "Dock & apps" page) with: columns
  and rows for stacked and for side by side, icon size, labels, icon shape, and hidden apps (each installed app with a switch).
  It edits `dock.json` through a small module like `duosettings/oskprefs.py` (only its keys,
  the rest of the file kept, written whole and renamed). duo-wc picks the change up on the
  next show of the dock or drawer.

### What goes away

- Folio's Python app menu (`drawerviews.AppMenuView`, the `duo-folio-apps` layer and
  `drawer::APPS` in duo-wc, `appmenu.py` where unused) once the new drawer works; the shade
  drawer stays.

### Looks

- Folio's tokens (`shell/duo-folio/duofolio/tokens.py`): the dock a Slab-coloured strip with
  the corners of the drawer; the drawer window Slab with Folio's corner radius, a margin all
  round, a soft shadow; the search field Raised; the running dot and the divider in Mist;
  text Manrope via `glyphs`. Night look by default; the keyboard's Paper / Glass themes are
  not required here.
- Icon sizes (logical px, suggested): dock 40; drawer small 40 / medium 48 / large 56; labels
  12 px, one line, cut with an ellipsis.

## Testing

- Unit tests for every pure module: desktop parsing (NoDisplay, OnlyShowIn, localised names,
  the first ID wins), the icon search order, app_id matching, dock item order and the drop
  order when full, dock places with the hinge (stacked and side by side, one panel), the
  drawer's rectangle and rows avoiding the hinge at rest, search, settings parse and defaults.
- On the phone (synthetic touches with `tools/touch.py`, screenshots with `duoctl
  screenshot`), stacked and side by side: the short swipe over an app shows the dock and a
  long one still goes home; the dock on the home screen and the long swipe opening the
  drawer; a launch from the drawer and from the dock; an open app's dot; pin, unpin, hide;
  search with the keyboard; a settings change picked up. Say what was not tried.
- A frame-time check while the dock follows the finger (duo-wc's frame log), with the icons
  cached and right after a cache wipe.

## Left to the builder

- Module boundaries and names beyond the suggestions above; the exact thresholds for "the
  dock starts showing" and the momentum of scrolling (tune on the phone).
- Which crates (`resvg` is the suggestion for SVG; a desktop-entry or icon-theme crate, or
  small own parsers).
- The long-press menu's exact look and timing (reuse `gesture::HOLD_MS` or the keyboard's
  hint hold).
- The default pinned list when the classic one is missing.

## Revision after the owner's test (2026-11-21, later)

The owner tried the first build and changed the design; this section replaces what it
contradicts above.

- **The dock is on the screen swiped on**, centred on that screen's hardware-bottom edge
  (stacked: its right edge), well away from the hinge; it never spans both screens.
- **An option to always show the dock** (Settings > Dock & apps); always shown, it floats over the
  apps (they keep the whole screen), one on each screen in use (my call: a swipe on either screen
  finds it there).
- **The dock has the keyboard's glass look**: the blur of what is behind it (crate::blur), tinted.
- **The app drawer is on the screen swiped on only, sliding in from the edge the swipe started**
  and over the content (a sheet, not a floating window): side by side from the screen's bottom;
  stacked and on one screen held sideways from the absolute bottom edge (sideways), scrolling
  vertically in both. Its look is the dock's glass. Everything about laying it out across the
  hinge is gone.
- **Swipe and hold is still multitasking**; multitasking gets a see-through glass background so
  moving between the home screen, the drawer and multitasking feels like one surface.
- **The notification shade, stacked, drags as one screen** over both panels (no lag at the
  hinge).
