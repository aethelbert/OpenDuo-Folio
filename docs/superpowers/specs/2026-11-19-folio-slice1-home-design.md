# Folio, slice 1: the status bar, Today and the Journal

Date: 2026-11-19. Status: draft, for approval. Branch `folio/shell`, worktree
`~/Build/SurfaceDuo2-folio`, from `sim/windowed-backend` (the desktop simulator).

## Where this sits

Folio is a new dual-screen interface for the Surface Duo 2, inspired by
Microsoft's cancelled Andromeda OS (ink-first home, posture-driven layouts, a
gesture-led shell). It is designed as 12 mockup boards (see "The visual
spec" below, which copies what a builder needs, because the canvas is
private). It is too big for one build, so it is built in five slices, each
with its own design, plan, build and simulator check:

1. **Look and home** (this document): the status bar, Today, the Journal.
2. Navigation: the app menu (swipe up), open apps (swipe up and hold), the
   shade (swipe down).
3. Windows: the split bottom handle, drop on the hinge to span, flick to
   close, nothing of a native app drawn in the hinge gap (new compositor
   work).
4. Keyboard: three layouts plus a landscape split, multi-touch.
5. Single-screen portrait and landscape layouts, postures (tent, closed
   glance) and laptop mode as an option.

## Intent

The owner wants to see and use Folio running, on their PC, without the phone.
Slice 1 is what you see on opening the phone in book posture: the left panel
is an always-open ink page (the Journal), the right panel is Today (glanceable
slabs), under one shared status bar. It also fixes the visual system (colours,
type, spacing, status bar rules) that slices 2 to 5 reuse.

Success, as the owner would judge it: run one command, see Folio's home on both
panels, write on the Journal with the mouse, close and reopen the simulator and
find the ink there, turn ink into a task and see it on Today.

## Goals

- `scripts/sim/duo-sim --shell folio` shows, on the two simulated panels, the
  Folio status bar, Today on the right and the Journal on the left, matching
  the mockup's layout, colours and type closely.
- **Status bar** (one per panel, top edge):
  - the clock and the status icons (signal, Wi-Fi, battery) appear only on
    the left panel, at its left end; the right end of the left panel carries
    nothing;
  - the right panel's left end is a dropdown button naming what is in front
    (a pill: label and a chevron); its right end shows notifications: one
    glyph per app with something waiting, newest first, in amber, up to 3,
    then "+N";
  - the dropdown lists window actions for the front app (move to the other
    panel, span both panels or fit to one panel, close); on home it lists
    "Settings" and the Journal's "Finger writes" switch.
- **Today** (right panel): the weekday large and light ("Thursday"), under it
  the date, then weather when available ("19 November · 21° clear"); a "Next"
  list (up to 2 entries) from the Journal's tasks; four slabs in a 2x2 grid:
  Messages (newest message notification, count badge), Now playing (title,
  progress, tap toggles play/pause; read from media players over MPRIS), Battery (phone), Pinned note (an ink
  snippet pinned from the Journal). Where data is missing the slab shows a
  tidy empty state, never invented content.
- **Journal** (left panel): a dotted paper page with a header ("Page N",
  previous / next), a bottom tool strip (three pen colours, eraser, lasso), the
  text "page saves itself". Writing with the pen (or the mouse in the
  simulator) draws; strokes smooth and keep pressure when the device gives it.
  Eraser removes whole strokes. Lasso selects strokes and offers "Make task",
  "Pin to Today", "Delete". Undo and redo (two-finger tap or the header's
  buttons). Pages are kept in the user's data folder and survive a restart; a
  damaged page file never takes the shell down.
- **Tasks:** a task is the lassoed ink, shown as a thumbnail of the
  handwriting. It appears in Today's "Next" (up to 2, newest first); tapping
  its box ticks it done; tapping its ink opens its page.
- The classic shell is unchanged and still runs with `--shell classic`.

## Non-goals (slice 1)

- The phone: Folio does not run in the phone image or session in this slice
  (no lock screen, calls, SIM PIN, volume display, phone-specific services).
  Nothing here is tested on a phone.
- Slices 2 to 5 (app menu, open apps, shade, the handle, spanning by drop, the
  keyboard, single-screen layouts, postures, laptop mode).
- Handwriting recognition. Ink stays ink in this slice. Where the mockups show
  handwriting turned into text (search, ink reply, the keyboard's ink pad) is
  a separate, later decision (it needs a recognizer).
- Calendar data (Today's "Next" shows Journal tasks only), the pen's own
  battery, pages beyond previous / next, export or sync of the Journal.
- Menus exported by other apps (the dropdown shows window actions only).

## Anti-goals

- Changing what the phone's shell does, or making the classic shell depend on
  Folio. The classic shell must start and behave as before.
- Microsoft names, logos, icons or fonts anywhere in the code or art.
- Touching `~/Build/SurfaceDuo2` (the main checkout holds another tool's
  uncommitted work on branch `ui/split-gesture-bar`).
- A Folio shell that does not still start when optional services are missing
  (no weather, no media player, no calendar, no modem).

## Approaches considered

1. **A separate Folio shell app (chosen).** New `shell/duo-folio/`, a GTK 4
   Python app that reuses duo-shell's service modules (compositor client
   `wc.py`, readers `status.py`, `notifystore.py`, `notifications.py`, `trust.py`,
   `timefmt.py`, `weather.py`) and draws its own windows. Picked by the
   simulator's session. Cost: a small stable interface into duo-shell and some
   glue.
2. **Re-skin duo-shell in place.** Fastest first screen, but `main.py`'s single
   `Shell` class (about 1,600 lines) is tied to the old windows, every
   step would change the phone's current shell, and the two could not be
   compared side by side.
3. **A shell from scratch with no reuse.** Cleanest, but re-solves trust,
   notifications, battery and compositor events: weeks of plumbing for no
   visible gain.

The owner chose 1 (and chose to build in the order above).

## Constraints and facts the builder needs

- **Panels:** the simulator has two outputs, `DSI-1` (left) and `DSI-2`
  (right), 1344x1892 each at scale 2.5: 538x757 logical px. The mockup draws a
  panel at 432x608, so multiply mockup px by 1.245 for logical px.
- **Layers:** the classic shell's home is a `LayerShell.Layer.BACKGROUND`
  window per output, the bar a `TOP` window with an exclusive zone of
  `BAR_HEIGHT` (48 logical px; keep it: the mockup's smaller bar is the
  drawing scale), the dock `OVERLAY`. Folio's Today and Journal are
  `BACKGROUND` windows per output; apps cover them.
- **Trust:** the shell must be started through `duoctl exec-trusted --wayland
  --keep-trust` (`scripts/sim/sim-session` does it for the classic shell), which
  gives it the layer shell and duo-wc's control connection (`duoshell/trust.py`).
- **Compositor state and events:** `duoshell/wc.py` reads duo-wc's control
  socket (`get_state`, `subscribe` for state and edge-swipe events). The
  windows and the active output come from there; the front app's name needs a
  window title or app id from that state (the builder confirms what
  `get_state` carries; if it is not enough, a small, simulator-agnostic
  addition to duo-wc's state is allowed, with its tests).
- **Edge swipes** are recognized by duo-wc and sent to the shell as events
  (bottom: short / long / hold; top: down; sides: back). In slice 1 the
  shell needs some way to start an app: the builder picks the cheapest
  stopgap (for example reusing duo-shell's existing app grid on the bottom
  swipe, to be replaced in slice 2) and says which.
- **Pen:** duo-wc gives a client the pen as a tablet-v2 device only when its
  app id is in `pen_apps` (config `pen_input = apps`), otherwise the tip is a
  touch. In the simulator there is no pen; the mouse arrives as one **touch**
  (not a pointer), so the Journal must draw from touch, pen and mouse input
  alike. On a phone the Journal's app id has to be added to `pen_apps` for
  pressure and tilt: record that as a follow-up, do not change it here.
- **Rendering in the simulator:** no GPU buffer sharing (no linux-dmabuf), so
  the session sets `GSK_RENDERER=cairo`: all drawing is software. Ink must
  stay smooth at that: keep committed strokes in a cached surface and redraw
  only the live stroke.
- **Services missing on a PC** (modem, sensors, GWeather location): the shell
  must start and show empty states.
- **Repository rules** (AGENTS.md): Python 3.13 on the phone, no pip
  dependencies, ruff with the component's `ruff.toml` (copy duo-shell's),
  `unittest`, shellcheck for scripts, English only, GPL-3.0-or-later for
  new Python code, `scripts/check-personal-data` before every commit,
  commit trailers and the AI disclosure as AGENTS.md says. Status claims
  only what was tested ("not tested on a phone").
- **Tests** that exist for the pattern: duo-shell's `tests/` (unit tests of
  pure models, `run-gtk.sh` to render widgets in a container and save
  pictures). The simulator is the end-to-end check, and the new session is
  verified with screenshots as for the simulator's own proof.

## Decisions

Made by the owner: the five-slice order; approach 1; the status bar rule (the
clock and status once, on the left panel; the dropdown and notifications on
the right panel); ink stays ink in this slice; Today shows real data only
(battery, weather, notifications, music), with empty states elsewhere.

My calls (the owner may change them):

- **Visual system** (from the mockups). Colours: Night `#0F1526`, Slab
  `#1B2440`, Raised `#263152`, Off `#050810` (OLED), Paper `#F3EFE6` (the
  Journal sheet) with the dotted writing area `#F7F4EC` (dots `#D9D1BF`, 18 px
  mockup spacing), Ink `#1E2B4F`, Amber `#E0A33A` (fills; `#F2B54A` for
  glyphs and text on dark), Tide `#2E7D74` (fills; `#4FC3B5` on dark), Mist
  `#A3ADC2`, Dim `#7D879C`. Type: Manrope; weights 200 (display), 300
  (titles), 400/500 (body), 700 caps with 0.16em tracking (labels); falls back
  to the system sans if Manrope is not installed (SIL OFL, Debian's
  `fonts-manrope` if packaged; the builder checks). Radii: slabs 12, pills
  8, panels 16. Handwriting is the user's own ink, drawn as written; the
  mockup's cursive font only stands in for it.
- **Today's "Next"** shows Journal tasks only; calendar is a later slice.
- **Input in the Journal:** pen, mouse (as touch in the simulator) and, when
  "Finger writes" is on (default on), finger all draw. Page turning is by the
  header's previous / next, not by swiping (side swipes are the back
  gesture). Eraser removes whole strokes. The mockup's "Circle ink to turn
  it into a task" becomes: lasso the ink, then "Make task" (no automatic loop
  detection).
- **Storage:** one JSON file per page under
  `$XDG_DATA_HOME/duo-folio/journal/`, strokes in page units (0 to 1 across
  the width, so a rotation or another panel size keeps them), written
  atomically after a short idle (about 1 s) and when the shell stops; a page
  that fails to parse is moved aside (`.bad`) and replaced by an empty page,
  with a log line. Tasks and pins are stored beside the pages.
- **Dropdown content on home:** "Settings" (opens Duo Settings if installed)
  and the "Finger writes" switch.
- **Tasks and pins keep their own copy of the ink** (from the builder check):
  "Make task" and "Pin to Today" leave the lassoed ink on the page and store a
  copy with the task or pin, so erasing the page's ink, or a page file moved
  aside as `.bad`, never empties a task or a pin. A task remembers its page
  number; tapping its ink opens that page (nothing is highlighted if the ink
  is gone).
- **Now playing** is a small MPRIS client on the session bus (a new D-Bus
  reader with its own tests; it follows players coming and going; the
  empty state is "Nothing playing").
- **The pill names the focused window**, wherever it is; with none focused,
  the top window of the active output; with no window, home. Its actions
  (move to the other panel, span or fit, close) act on that window, and use
  the compositor's existing `move_window`, `toggle_span` and `close_window`.
- **Pages** are numbered in sequence (1, 2, 3...), each with a created date
  shown small in the header; "next" on the last page opens a new empty page
  only if the last one has ink; a trailing empty page is dropped at restart.
  There is no per-day page.
- **Notifications in slice 1:** the shell owns `org.freedesktop.Notifications`
  as the classic one does (`notifications.py`, `notifystore.py`) and shows
  the classic banners as they are (restyled in slice 2). The bar's glyph for
  an app clears when it is tapped (which opens the app and dismisses that
  app's notifications), so "+N" counts apps beyond 3 and stays small.
- **What a "message" is** for the Messages slab: a notification whose
  `category` hint starts with `im` (such as `im.received`), or comes from
  SMS (`sms`); anything else is not a message and shows only on the bar.
  (`notify-send -c im.received` makes one in the simulator.)
- **Ticking a task** strikes it through for a few seconds (tap again to
  undo) and then it leaves "Next" for good; it stays on its page. A task is
  deleted by deleting its lasso selection on the page (Delete there removes
  the page's ink only; the task's copy stays until ticked).
- **"Finger writes" in the simulator:** the mouse reaches the shell as a
  touch, so with "Finger writes" off the mouse does not draw there. That is
  accepted: there is no simulator-only input path.
- **Selection of the shell:** `scripts/sim/duo-sim --shell folio|classic`,
  default `classic` until slice 2 gives Folio navigation; then the default
  becomes `folio`.
- **Layout of the code:** `shell/duo-folio/` with `duofolio/` (package),
  `duo-folio` (the entry script, like `duo-shell`), `tests/`, `README.md`,
  `ruff.toml`. Pure models (strokes, undo, hit tests, lasso, tasks, the bar's
  content rules) are separate from GTK so they are unit-tested.

## Left to the builder

- The exact module split and widget code; the stroke smoothing and the
  eraser's and lasso's hit-testing algorithms; the undo depth; the file format
  version field; exact paddings and the mockup-to-logical rounding.
- Whether the bar and the two home windows are three windows per output or
  fewer, as long as the exclusive zone and layers above hold.
- How the stopgap app launcher is done (see Edge swipes).
- Which shared pieces of duo-shell become a documented import surface
  (a short list in `shell/duo-folio/README.md`), and the glue to reach them.

## The visual spec (what the builder cannot read from the canvas)

Sizes below are mockup px: multiply by 1.245 for logical px. Panel: 432x608.

**Status bar** (30 high). Left panel: `9:41` (12 semibold), then signal, Wi-Fi,
battery icons and the percentage in dim text; nothing at the right end. Right
panel: a pill button at the left (24 high, radius 8, background Slab, text 12
semibold, chevron 10), notification glyphs at the right in `#F2B54A`, 13 px,
10 gap, "+N" in Mist 11. Text colour on Night `#EEF1F7`.

**Today** (Night, padding 24). Weekday: 64 px weight 200, tracking -0.03em,
leading 0.95; under it 16 px Mist: date, temperature and sky, sunset. "NEXT":
label (11, 700 caps, tracking 0.16em, Dim), then items: a 3 px bar (Tide for
a calendar item later, Amber for a Journal task), a title 17 px weight 500 and a
line 13 px Mist. Slabs: 2x2 grid, 8 gap, 104 high, Slab background, radius 12,
padding 12x14, a 12 px semibold Mist label top-left; Messages: amber count
badge (20 min, radius 10), sender 15 semibold, text 13; Now playing: title 15
semibold and a 3 px progress line (Mist track `#2C3756`, Tide `#4FC3B5` fill);
Battery: number 34 weight 200 and "% · pen N%" later (phone only now); Pinned
note: the ink snippet. The bottom of the panel is left clear for slice 3's
handle (a 5 px high strip at 120 wide, centred, 6 px from the bottom, drawn
only from slice 3).

**Journal** (Paper `#F3EFE6`, padding 24 header, 16 around the writing area).
Header: label "JOURNAL" (11, 700 caps, `#8C8573`), title "Page 214" 26 weight
300 Ink; right: the page's date, 12 `#8C8573`, and the previous / next
buttons. Writing area: radius 12, dotted background. Tool strip
(62 high): pen colours Ink / Amber / Tide as 22 px dots (the selected one 26
with a ring), eraser and lasso as 34 px buttons, and at the right "Pen ready
· page saves itself" (11 semibold `#8C8573`). A lasso shows a dashed outline
and chips "Make task", "Pin to Today", "Delete".

**Behaviour sketches.** First start: Journal page 1, empty, hint "Write
anywhere"; Today with empty states ("No messages", "Nothing playing",
"Pin ink from the Journal"). Pinned notes and tasks come from the lasso. A
notification arriving adds an amber glyph on the right panel's bar and the
Messages slab updates if it is a message.

## Evidence the builder must produce

- Unit tests: stroke storage and recovery, undo and redo, eraser and lasso hit
  tests, task and pin stores, the bar's content rules (what shows on which
  panel, "+N"), the dropdown's items for an app and for home.
- Rendered pictures from `run-gtk.sh` (or the simulator) of the bar, Today and
  the Journal.
- A scripted simulator run with screenshots: both panels' home; a stroke drawn
  with the mouse; a restart with the ink still there; a lasso made into a
  task showing in "Next"; a notification glyph from `notify-send`;
  `--shell classic` still working. Screenshots stay out of git (they show
  the host desktop).
- `scripts/lint-services shell/duo-folio`, `scripts/check-personal-data`.
