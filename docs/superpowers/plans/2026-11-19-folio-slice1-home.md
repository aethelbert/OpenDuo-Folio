# Folio Slice 1 (status bar, Today, Journal) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new Folio shell app, `shell/duo-folio/`, that the desktop simulator runs with `--shell folio`: one status bar over both panels, Today on the right, a writable Journal on the left.

**Architecture:** A GTK 4 Python app next to duo-shell. It reuses duo-shell's compositor client (`wc.py`), battery and Wi-Fi readers (`status.py`), time formatting (`timefmt.py`), weather (`weather.py`) and the notification daemon (`notifications.py`, `notifystore.py`), and draws its own layer-shell windows. Pure models (strokes, history, stores, selection, bar and Today content, MPRIS parsing) are separate from GTK and unit-tested; views are plain widgets so a container can render them to pictures. The classic shell is untouched.

**Tech Stack:** Python 3.13 (3.11+ syntax only), GTK 4, gtk4-layer-shell, pycairo, Gio D-Bus (MPRIS, notifications), `unittest`, ruff 0.17.5, shellcheck 0.11.0.1.

**Spec:** `docs/superpowers/specs/2026-11-19-folio-slice1-home-design.md` (executors read it first; it holds the visual spec).

## Global Constraints

- Work in the Folio worktree (`~/Build/SurfaceDuo2-folio`, branch `folio/shell`) only. Never touch the main checkout `~/Build/SurfaceDuo2` (another tool's uncommitted work is there).
- Python 3.13 on the phone, no pip dependencies; ruff with the component's `ruff.toml` (a copy of `shell/duo-shell/ruff.toml`); `unittest`; shellcheck for scripts; English only; new Python files are GPL-3.0-or-later (SPDX line as duo-shell's files do).
- Panels: `DSI-1` (left), `DSI-2` (right), 1344x1892 at scale 2.5 = 538x757 logical px; mockup px x 1.245 = logical px (`px()`); `BAR_HEIGHT` stays 48.
- Colours (exact): Night `#0F1526`, Slab `#1B2440`, Raised `#263152`, Off `#050810`, Paper `#F3EFE6`, writing area `#F7F4EC` with dots `#D9D1BF`, Ink `#1E2B4F`, Amber `#E0A33A` (`#F2B54A` for glyphs and text on dark), Tide `#2E7D74` (`#4FC3B5` on dark), Mist `#A3ADC2`, Dim `#7D879C`, paper-dim `#8C8573`, text on dark `#EEF1F7`. Type: Manrope (falls back to the system sans).
- Folio never needs a phone, a modem, a pen or weather to start; missing services show empty states.
- The classic shell and the phone session are unchanged; `--shell classic` stays the default of `duo-sim`.
- Before every commit: `scripts/check-personal-data`. Commit subjects `duo-folio: what changed` (or `sim: ...`), a body saying why and what was tested, trailer `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`. Docs say "not tested on a phone". Screenshots stay out of git.
- Component checks (run from `shell/duo-folio`): `python3 -m unittest discover -s tests` and `uvx -q ruff@0.17.5 format --check . && uvx -q ruff@0.17.5 check .`. Called "the checks" below.
- The simulator's mouse reaches clients as a **touch**, one finger, not a pointer.

## Review Focus

1. A page, tasks or pins file that is truncated, has wrong types or comes from a newer version: the shell still starts, the file is moved aside as `.bad`, the page is empty (Task 3, Task 4 tests).
2. The shell killed, or the disk failing, mid-save: the previous page file stays intact and no temporary file is left (Task 3 test).
3. A tap (one-point stroke), duplicate points, out-of-range coordinates, a lasso that is a line or has fewer than 3 points: nothing crashes, a tap leaves a dot, nothing is selected (Task 2 and Task 4 tests).
4. A burst of notifications (50 from 10 apps, some with no app name): the bar shows 3 glyphs and "+7"; unnamed ones group once (Task 5 test).
5. A media player that disappears mid-playback, or two players at once: "Nothing playing" or the playing one (Task 6 tests).

---

### Task 1: Skeleton, tokens and the `--shell` switch

**Files:**
- Create: `shell/duo-folio/duo-folio` (entry script), `shell/duo-folio/duofolio/__init__.py`, `shell/duo-folio/duofolio/tokens.py`, `shell/duo-folio/duofolio/app.py`, `shell/duo-folio/ruff.toml`, `shell/duo-folio/README.md`, `shell/duo-folio/tests/test_tokens.py`
- Modify: `scripts/sim/duo-sim`, `scripts/sim/sim-session`, `scripts/sim/README.md`

**Interfaces:**
- Produces: `tokens.py` constants named as in Global Constraints (`NIGHT`, `SLAB`, `RAISED`, `OFF`, `PAPER`, `WRITING`, `DOTS`, `INK`, `AMBER`, `AMBER_TEXT`, `TIDE`, `TIDE_LIGHT`, `MIST`, `DIM`, `PAPER_DIM`, `TEXT`), `BAR_HEIGHT = 48`, `MOCKUP_TO_LOGICAL = 1.245`, `px(mockup: float) -> int` (rounded). `duofolio.app.main() -> int`. `duo-sim --shell folio|classic` (default `classic`; anything else exits 2) sets `DUO_SIM_SHELL`; `sim-session` starts the chosen shell the same trusted way.

- [ ] **Step 1: Write the failing test** `tests/test_tokens.py`: every colour matches `^#[0-9A-F]{6}$`; `px(432) == 538`; `px(608) == 757`; `px(30) == 37`; `BAR_HEIGHT == 48`.
- [ ] **Step 2:** Run `cd shell/duo-folio && python3 -m unittest discover -s tests` -> FAIL (no module `duofolio`).
- [ ] **Step 3:** Implement `tokens.py`; copy `shell/duo-shell/ruff.toml` to `shell/duo-folio/ruff.toml` (first comment names this component).
- [ ] **Step 4:** Run the unittest command -> `OK`.
- [ ] **Step 5:** Write `duo-folio` modelled on `shell/duo-shell/duo-shell` (make undumpable, take the trust factory, load `libgtk4-layer-shell.so.0` before GTK) but first put `../duo-shell` (next to this script) on `sys.path` so `duoshell` imports; mode 755.
- [ ] **Step 6:** Implement `app.py`: a `Gtk.Application` whose `activate` makes, for each monitor of the default display, one `LayerShell.Layer.BACKGROUND` window anchored on all edges (as `duoshell/home.py` does), filled Paper on `DSI-1` and Night on any other; logs `duo-folio: home on <connector>`; returns the exit code from `main()`.
- [ ] **Step 7:** In `scripts/sim/duo-sim` add `--shell folio|classic` (and `--shell=`), validated, exported as `DUO_SIM_SHELL` (default `classic`); in `sim-session` choose `$repo/shell/duo-folio/duo-folio` when `DUO_SIM_SHELL=folio`, else the classic path; the `keep` line is unchanged otherwise. Document the option in `scripts/sim/README.md`.
- [ ] **Step 8: Verify.** `scripts/sim/duo-sim --shell nonsense` exits 2. Run `timeout 40 scripts/sim/duo-sim --no-build --shell folio > $SCRATCH/f1.log 2>&1 &`, wait 20 s, expect `duo-folio: home on DSI-1` and `... DSI-2` in the log and a screenshot (`spectacle -b -n -f -o`) showing Paper left, Night right. Then the same with `--shell classic`: `duo-shell: status bar on DSI-1` appears as before. `uvx -q --from shellcheck-py==0.11.0.1 shellcheck scripts/sim/duo-sim scripts/sim/sim-session` is clean; the checks pass.
- [ ] **Step 9: Commit** `duo-folio: skeleton, tokens and duo-sim --shell`.

### Task 2: Ink model and undo history (pure)

**Files:**
- Create: `shell/duo-folio/duofolio/strokes.py`, `shell/duo-folio/duofolio/history.py`, `shell/duo-folio/tests/test_strokes.py`, `shell/duo-folio/tests/test_history.py`

**Interfaces:**
- Produces: in `strokes.py`: `PEN_COLORS = {"ink": INK, "amber": AMBER, "tide": TIDE}`; `MAX_POINTS = 20000`; `Y_MAX = 4.0`; `@dataclass(frozen=True) Point(x: float, y: float, p: float = 0.5)`; `@dataclass Stroke(id: str, color: str, width: float, points: list[Point])` with `bbox() -> tuple[float, float, float, float]` and `is_dot -> bool`; `new_id() -> str` (12 hex chars); `new_stroke(color, width, points) -> Stroke`; `stroke_to_dict(s) -> dict`; `stroke_from_dict(d) -> Stroke` (raises `ValueError`; clamps x to 0..1, y to 0..`Y_MAX`, p to 0..1); `smooth(points: list[Point], tolerance: float = 0.0015) -> list[Point]` (keeps first and last, never returns an empty list for a non-empty input); `@dataclass Page(number: int, created: str, strokes: list[Stroke])`; `page_to_dict(page) -> dict` (adds `"v": 1`); `page_from_dict(d) -> Page` (raises `ValueError` on a wrong version or shape). In `history.py`: `class History(page: Page, limit: int = 100)` with `add(stroke) -> None`, `remove(ids: list[str]) -> list[Stroke]` (returns the removed; unknown ids are a no-op and record nothing), `undo() -> bool`, `redo() -> bool`, `can_undo`, `can_redo` (properties); all mutate `page.strokes` in place.

- [ ] **Step 1: Write the failing tests.** `test_strokes.py`: `test_stroke_round_trip` (two points with pressure survive dict and back, equal); `test_from_dict_rejects_bad_data` (missing `points`, a string coordinate, `NaN`, `inf`, an empty colour, `MAX_POINTS + 1` points each raise `ValueError`); `test_coordinates_are_clamped` (x -1 -> 0, x 2 -> 1, y 9 -> 4.0, p 3 -> 1); `test_single_point_stroke_is_a_dot` (`is_dot`, `bbox` equal to the point twice, `smooth` returns that one point); `test_smooth_keeps_the_ends_and_drops_duplicates`; `test_page_round_trip_and_version` (`"v": 2` raises `ValueError`). `test_history.py`: `test_undo_redo_order` (add s1, s2; undo leaves [s1]; redo gives [s1, s2]); `test_add_after_undo_clears_redo`; `test_remove_is_undoable_and_restores_position`; `test_unknown_ids_record_nothing` (`can_undo` stays False); `test_limit` (limit 3, five adds: three `undo()` True, the fourth False).
- [ ] **Step 2:** Run the unittest command -> FAIL.
- [ ] **Step 3:** Implement `strokes.py` and `history.py` as specified (history stores operations, not snapshots).
- [ ] **Step 4:** Run the unittest command -> `OK`; run the ruff commands -> clean.
- [ ] **Step 5: Commit** `duo-folio: ink model and undo history`.

### Task 3: Page store and settings store (pure)

**Files:**
- Create: `shell/duo-folio/duofolio/journalstore.py`, `shell/duo-folio/duofolio/settings.py`, `shell/duo-folio/tests/test_journalstore.py`, `shell/duo-folio/tests/test_settings.py`

**Interfaces:**
- Consumes: `strokes.Page`, `page_to_dict`, `page_from_dict`.
- Produces: `journalstore.set_aside(path: pathlib.Path) -> pathlib.Path` (renames a bad file to `<name>.bad`, then `.bad.1`, `.bad.2`... never overwriting; logs one line; returns the new path). `JournalStore(root: pathlib.Path, today: Callable[[], str] = <today as YYYY-MM-DD>)` with `numbers() -> list[int]`, `start_number() -> int` (last existing page, else 1), `load(number: int) -> Page` (missing: empty page dated `today()`; unreadable or invalid: `set_aside` then an empty page), `save(page) -> None` (writes `page-NNNN.json` through a temporary file in the same directory, `fsync`, `os.replace`; on any failure removes the temporary file and re-raises), `next_number(current: int) -> int | None` (`current + 1` when that page exists, or when page `current` is the last and has ink; else `None`), `previous_number(current: int) -> int | None` (`None` at the first page), `prune_trailing_empty() -> None` (removes empty last pages, always keeps page 1). `settings.SettingsStore(path: pathlib.Path)` with `get(key: str, default)` and `set(key: str, value) -> None` (JSON object, same atomic write, a bad file is set aside and replaced by `{}`); known key `finger_writes` (default True).

- [ ] **Step 1: Write the failing tests** (a `tempfile.TemporaryDirectory` per test). `test_journalstore.py`: `test_missing_page_is_empty_and_dated_today`; `test_save_then_load_round_trip`; `test_failed_save_keeps_the_old_file` (save a page, patch `os.replace` to raise `OSError`, save a changed page -> raises, the file still loads as the first version, no `.tmp` file remains); `test_truncated_json_is_set_aside` (`{"v":1,"strokes":[` -> `load` returns an empty page, `page-0003.json.bad` holds the old bytes; a second bad file makes `.bad.1`); `test_wrong_types_are_set_aside` (valid JSON, `points` a string); `test_newer_version_is_set_aside`; `test_next_and_previous_rules` (last page with ink -> next is `n + 1`; last page empty -> `None`; a middle page -> `n + 1`; `previous_number(1)` is `None`); `test_prune_trailing_empty_keeps_page_one`; `test_start_number_is_the_last_page`. `test_settings.py`: default, set and reload, bad file set aside.
- [ ] **Step 2:** Run the unittest command -> FAIL.
- [ ] **Step 3:** Implement both modules. File names `page-0001.json` (4-digit zero padded).
- [ ] **Step 4:** Run the unittest command and ruff -> `OK`, clean.
- [ ] **Step 5: Commit** `duo-folio: page store with recovery, and settings`.

### Task 4: Eraser, lasso, tasks and pins (pure)

**Files:**
- Create: `shell/duo-folio/duofolio/selection.py`, `shell/duo-folio/duofolio/clips.py`, `shell/duo-folio/tests/test_selection.py`, `shell/duo-folio/tests/test_clips.py`

**Interfaces:**
- Consumes: `strokes.Stroke`, `Point`, `new_id`, `stroke_to_dict`, `stroke_from_dict`; `journalstore.set_aside`.
- Produces: `selection.erase_hits(strokes: list[Stroke], x: float, y: float, radius: float) -> list[str]` (ids of strokes whose polyline, including its segments, passes within `radius` of the point; a dot is hit within `radius`); `selection.polygon_area(polygon: list[tuple[float, float]]) -> float` (absolute, shoelace); `selection.MIN_LASSO_AREA = 1e-4`; `selection.lasso_select(strokes, polygon) -> list[str]` (strokes with at least 60 % of their points inside; `[]` when the polygon has fewer than 3 vertices or an area under `MIN_LASSO_AREA`). `clips.Clip(id: str, page: int, created: str, strokes: list[Stroke], done: bool = False)`; `clips.ClipStore(path: pathlib.Path)` with `add(page: int, strokes: list[Stroke], created: str) -> Clip` (deep copy of the strokes, saved at once), `items() -> list[Clip]` (newest first), `get(clip_id) -> Clip | None`, `set_done(clip_id: str, done: bool) -> None`, `pending(limit: int) -> list[Clip]` (not done, newest first), `newest() -> Clip | None`; same atomic write and `.bad` recovery as the page store.

- [ ] **Step 1: Write the failing tests.** `test_selection.py`: `test_erase_hits_a_segment_not_only_points` (stroke (0,0)->(1,0): eraser (0.5, 0.01) radius 0.02 hits, (0.5, 0.1) does not); `test_erase_hits_a_dot`; `test_lasso_selects_inside_only` (square 0.4..0.6 selects the stroke inside and not one outside; a stroke 50 % inside is not selected); `test_degenerate_lasso_selects_nothing` (two points; three collinear points; a repeated single point -> `[]`, no exception). `test_clips.py`: `test_add_copies_the_ink` (mutating or removing the source stroke leaves the clip's strokes unchanged); `test_pending_excludes_done_and_limits` (3 clips, one done, limit 1 -> newest not-done); `test_persists_across_instances`; `test_corrupt_file_is_set_aside` (clips file with invalid JSON -> empty store, `.bad` exists); `test_newest`.
- [ ] **Step 2:** Run the unittest command -> FAIL.
- [ ] **Step 3:** Implement both modules (segment distance by projection; ray casting for point in polygon).
- [ ] **Step 4:** Run the unittest command and ruff -> `OK`, clean.
- [ ] **Step 5: Commit** `duo-folio: eraser, lasso, tasks and pins`.

### Task 5: Bar and Today content rules (pure)

**Files:**
- Create: `shell/duo-folio/duofolio/barmodel.py`, `shell/duo-folio/duofolio/todaymodel.py`, `shell/duo-folio/tests/fixtures/get_state.json`, `shell/duo-folio/tests/test_barmodel.py`, `shell/duo-folio/tests/test_todaymodel.py`

**Interfaces:**
- Consumes: `clips.Clip`.
- Produces: `barmodel.GLYPH_LIMIT = 3`; `WindowInfo(id: int, app_id: str, title: str, output: str | None, spanned: bool, focused: bool, minimized: bool)`; `windows_from_state(state: dict) -> list[WindowInfo]` (from duo-wc's `get_state`: `placement` is `"Span"` or `{"Output": "DSI-1"}`, `keyboard` is the focus flag; skips `accessory` windows; tolerant of missing keys); `front_window(windows, active_output: str | None) -> WindowInfo | None` (the focused window; else the topmost non-minimized on `active_output`; else `None`); `Waiting(key: str, name: str, icon: str)`; `distinct_apps(notifications) -> list[Waiting]` (objects with `key()`, `app_name`, `icon`; newest first, one per `key()`, an empty key is one group named from `app_name` or `"Unknown"`); `PillItem(action: str, label: str)`; `Glyph(key: str, icon: str, name: str)`; `BarContent(clock: bool, status: bool, pill_label: str | None, pill_items: tuple[PillItem, ...], glyphs: tuple[Glyph, ...], more: int)`; `bar_content(output: str, left: str, right: str, window: WindowInfo | None, waiting: list[Waiting], finger_writes: bool) -> BarContent`. `todaymodel.WEEKDAYS` (English names, locale independent); `weekday(d: date) -> str`; `date_line(d: date, weather: str | None) -> str` (`"19 November · 21° clear"`, or the date alone); `is_message(hints: dict) -> bool` (`category` starting `im`, or equal to `sms` / `sms.received`); `MessagesSlab(count: int, sender: str, text: str)`; `messages_slab(notifications) -> MessagesSlab | None` (objects with `hints`, `summary`, `body`, newest first); `NextList(limit: int = 2)` with `GRACE_S = 5.0`, `tick(clip_id: str, now: float)`, `untick(clip_id: str)`, `visible(clips: list[Clip], now: float) -> list[tuple[Clip, bool]]` (not-done clips plus done ones ticked within the grace, newest first, limited; the bool is "struck through").

- [ ] **Step 1: Capture a fixture.** Run the simulator (`duo-sim --no-build`, classic shell is fine) with `konsole` open, run `python3 compositor/duo-wc/dist/duoctl get_state` with the session's `DUO_WC_SOCKET`, save the JSON as `tests/fixtures/get_state.json` after removing anything personal (window titles become `Konsole`); keep windows, outputs and focus fields.
- [ ] **Step 2: Write the failing tests.** `test_barmodel.py`: `test_windows_from_the_captured_state` (the Konsole window: `keyboard` -> `focused`, `output` set, not spanned); `test_front_window_prefers_focus_then_active_output_then_none`; `test_left_panel_has_clock_and_status_only` (`clock` and `status` True, `pill_label` None, no glyphs); `test_right_panel_pill_names_the_window` (items `move`, `span`, `close`; a spanned window gives `fit` instead of `span` and no `move`); `test_no_window_is_home` (label `"Today"`, items `settings` and `finger_writes`); `test_glyph_burst` (50 notification fakes from 10 apps, some with `key()` empty and `app_name` empty: `distinct_apps` gives 10 entries, the unnamed ones once; `bar_content` on the right panel has 3 glyphs and `more == 7`); `test_glyphs_hidden_on_the_left_panel`. `test_todaymodel.py`: `test_weekday_and_date_line` (`date(2026, 11, 19)`: `"Thursday"`, `"19 November · 21° clear"`, `"19 November"` without weather); `test_is_message` (`im.received` True, `email` False, `sms` True, no category False); `test_messages_slab_counts_and_names_the_newest`; `test_next_list_grace` (tick at t=0: visible and struck at 4.9, gone at 5.1; `untick` restores unstruck; limit 2).
- [ ] **Step 3:** Run the unittest command -> FAIL.
- [ ] **Step 4:** Implement both modules (labels are plain English strings for now; translation is not part of slice 1).
- [ ] **Step 5:** Run the unittest command and ruff -> `OK`, clean.
- [ ] **Step 6: Commit** `duo-folio: bar and Today content rules`.

### Task 6: The media player reader

**Files:**
- Create: `shell/duo-folio/duofolio/mpris.py`, `shell/duo-folio/tests/test_mpris.py`, `shell/duo-folio/tests/fake_mpris.py`, `shell/duo-folio/tests/mpris_integration.sh`

**Interfaces:**
- Produces: `PlayerInfo(bus_name: str, title: str, artist: str, playing: bool, position_s: float, length_s: float)`; `parse_player(bus_name: str, props: dict) -> PlayerInfo | None` (`props` holds plain Python values: `PlaybackStatus` str, `Metadata` dict with `xesam:title`, `xesam:artist` (list or str), `mpris:length` (microseconds), `Position` microseconds or `None`; `None` when there is no title and the status is `Stopped`); `choose_player(players: list[PlayerInfo]) -> PlayerInfo | None` (a playing one, else a paused one with a title, else `None`; ties by `bus_name`); `MprisWatcher(changed: Callable[[PlayerInfo | None], None])` with `start()`, `stop()`, `play_pause() -> None` (calls `PlayPause` on the chosen player). It watches `org.mpris.MediaPlayer2.*` names and their `PropertiesChanged`, polls `Position` once a second while playing, and calls `changed` only on a change.

- [ ] **Step 1: Write the failing tests** `test_mpris.py`: `test_parse_title_artist_length` (artist list -> joined with ", "; length 276 s from microseconds); `test_parse_stopped_without_title_is_none`; `test_parse_tolerates_missing_position`; `test_choose_prefers_playing`; `test_choose_two_paused_is_stable_by_name`; `test_choose_none_when_empty_or_all_stopped`.
- [ ] **Step 2:** Run the unittest command -> FAIL.
- [ ] **Step 3:** Implement `parse_player`, `choose_player` and `MprisWatcher` (Gio session bus, no threads, GLib main loop).
- [ ] **Step 4:** Run the unittest command -> `OK`.
- [ ] **Step 5: Integration check.** `tests/fake_mpris.py` is a small Gio service owning `org.mpris.MediaPlayer2.fake` with `Player` properties (title "Night Drive", artist "Test", Playing, a length) that exits when told to via SIGTERM; `tests/mpris_integration.sh` runs under `dbus-run-session`: starts the fake, runs a Python snippet that starts a `MprisWatcher` on a `GLib.MainLoop`, asserts `changed` receives "Night Drive", kills the fake, asserts `changed(None)` arrives within 3 s. Run it -> exits 0 (review-focus 5: the player vanishes). shellcheck the script.
- [ ] **Step 6: Commit** `duo-folio: media player reader (MPRIS)`.

### Task 7: The Journal view

**Files:**
- Create: `shell/duo-folio/duofolio/inkdraw.py`, `shell/duo-folio/duofolio/canvas.py`, `shell/duo-folio/duofolio/journalview.py`, `shell/duo-folio/duofolio/style.css`, `shell/duo-folio/tests/run-gtk.sh`, `shell/duo-folio/tests/gtk.Dockerfile` (both copied from `shell/duo-shell/tests/` and adapted to mount `shell/duo-folio` and put `shell/duo-shell` on the path), `shell/duo-folio/tests/gtk_journal.py`

**Interfaces:**
- Consumes: Tasks 2 to 4 (`Page`, `History`, `JournalStore`, `SettingsStore`, `selection`, `ClipStore`), `tokens`.
- Produces: `inkdraw.draw_strokes(cr, strokes: list[Stroke], width_px: float) -> None` (pycairo; round caps and joins; width in page units times `width_px`; pressure scales the width; a dot is a filled circle) and `inkdraw.thumbnail(strokes: list[Stroke], width_px: int, height_px: int) -> cairo.ImageSurface` (the strokes' bounding box fitted with a margin). `canvas.InkCanvas(Gtk.DrawingArea)` with attributes `tool: str` (`"pen"` / `"eraser"` / `"lasso"`), `color: str`, `finger_writes: bool`, and an API the gesture handlers call and tests use directly: `set_page(page: Page, history: History) -> None`, `stroke_begin(x_px: float, y_px: float, pressure: float = 0.5) -> None`, `stroke_move(x_px, y_px, pressure=0.5)`, `stroke_end() -> None`, `erase_at(x_px, y_px) -> None`, `lasso_begin(x_px, y_px)`, `lasso_move(x_px, y_px)`, `lasso_end() -> list[str]` (selected ids), `selection: list[str]`, `clear_selection()`, `on_changed: Callable[[], None]` (called after any change to the page). Committed strokes are drawn from a cached `cairo.ImageSurface` rebuilt on `set_page`, undo, redo, erase and resize; only the live stroke is redrawn per event. Pen, mouse-as-touch and finger all draw, except touch when `finger_writes` is False (a Gdk device-source check). `journalview.JournalView(Gtk.Box)`: `JournalView(store: JournalStore, settings: SettingsStore, tasks: ClipStore, pins: ClipStore, on_clips_changed: Callable[[], None])` with the header (label "JOURNAL", "Page N", the page's date, previous / next, undo / redo), the canvas, the tool strip (three colour dots, eraser, lasso, "Pen ready · page saves itself"), lasso chips "Make task", "Pin to Today", "Delete" shown only with a selection; `show_page(number: int) -> None`, `flush() -> None` (saves now); autosave about 1 s after the last change; at start it shows `store.start_number()` after `store.prune_trailing_empty()`.

- [ ] **Step 1: Write the failing test** `tests/gtk_journal.py` (run in the container): build a `JournalView` on a temporary store; with the `InkCanvas` API draw one stroke (ink colour) and a one-point tap; assert `page.strokes` has 2 and the tap `is_dot`; `erase_at` the tap removes it and undo brings it back; `lasso_begin/move/end` around the stroke returns its id and "Make task" adds one clip to the tasks store and one to pins on "Pin to Today"; a lasso that is a line selects nothing and shows no chips; call `flush()`, build a **second** `JournalView` on the same directory and assert the stroke is there (persistence); render the view at 538x757 to `$OUT/journal.png` and assert the picture has more than 3 distinct colours and contains the Ink colour.
- [ ] **Step 2:** Run `shell/duo-folio/tests/run-gtk.sh tests/gtk_journal.py` -> FAIL.
- [ ] **Step 3:** Implement `inkdraw.py`, `canvas.py`, `journalview.py`, `style.css` (the tokens and the Journal's layout from the spec's visual spec; `px()` for sizes). The view is a widget, with no layer-shell code, so the container can render it.
- [ ] **Step 4:** Run the gtk test -> passes; look at `journal.png` (the Journal's header, dotted page, ink, tool strip) and compare with the spec's visual spec; fix differences.
- [ ] **Step 5:** The checks pass.
- [ ] **Step 6: Commit** `duo-folio: the Journal view with ink, eraser, lasso`.

### Task 8: The Today view

**Files:**
- Create: `shell/duo-folio/duofolio/todayview.py`, `shell/duo-folio/tests/gtk_today.py`
- Modify: `shell/duo-folio/duofolio/style.css`

**Interfaces:**
- Consumes: `todaymodel` (`weekday`, `date_line`, `MessagesSlab`, `NextList`), `mpris.PlayerInfo`, `clips.Clip`, `inkdraw.thumbnail`.
- Produces: `TodayView(Gtk.Box)` with `set_day(d: date, weather: str | None)`, `set_next(items: list[tuple[Clip, bool]])`, `set_messages(slab: MessagesSlab | None)`, `set_player(info: PlayerInfo | None)`, `set_battery(percent: int | None, charging: bool)`, `set_pin(clip: Clip | None)`, and callbacks assigned by the owner: `on_task_toggle(clip_id: str, done: bool)`, `on_task_open(clip_id: str)`, `on_messages_tap()`, `on_player_toggle()`. Layout from the spec's visual spec: the weekday at 64 mockup px weight 200, the date line, "NEXT" label and up to 2 entries (3 px Amber bar, the ink thumbnail, a tick box), the 2x2 slabs (Messages with badge, Now playing with a progress line, Battery, Pinned note). Empty states: "No messages", "Nothing playing", "Pin ink from the Journal", and no "Next" section content except the label's hint "Lasso ink in the Journal".

- [ ] **Step 1: Write the failing test** `tests/gtk_today.py`: build a `TodayView`, fill it with fake data (two clips with strokes, one struck; a message slab; a player; battery 78; a pin) and render 538x757 to `$OUT/today.png`; then build it empty and render `$OUT/today-empty.png`; assert both pictures are non-uniform and the full one contains the Amber and Tide colours; simulate `on_task_toggle` by calling the tick box's handler and assert the callback received `(clip_id, True)`.
- [ ] **Step 2:** Run `shell/duo-folio/tests/run-gtk.sh tests/gtk_today.py` -> FAIL.
- [ ] **Step 3:** Implement `todayview.py` and its CSS.
- [ ] **Step 4:** Run the gtk test -> passes; look at both pictures against the spec's visual spec; fix differences.
- [ ] **Step 5:** The checks pass.
- [ ] **Step 6: Commit** `duo-folio: the Today view`.

### Task 9: The status bar view and the compositor link

**Files:**
- Create: `shell/duo-folio/duofolio/barview.py`, `shell/duo-folio/duofolio/compositor.py`, `shell/duo-folio/tests/test_compositor.py`, `shell/duo-folio/tests/gtk_bar.py`
- Modify: `shell/duo-folio/duofolio/style.css`

**Interfaces:**
- Consumes: `barmodel.BarContent`, `PillItem`, `Glyph`, `WindowInfo`, `tokens`; `duoshell.wc` (`request`, `Subscription`).
- Produces: `compositor.WcLink(on_state: Callable[[dict], None])` with `start()`, `stop()`, `state: dict | None` (updated from `Subscription` messages, calling `on_state` with the full `get_state`-shaped dict), `request(name: str, **args)` that swallows `OSError` / `RuntimeError` (logs once, returns `None`); `compositor.window_request(action: str, window: WindowInfo, outputs: list[str]) -> tuple[str, dict] | None` (pure: `move` -> `("move_window", {"window": id, "target": <the other output>})`, `span` / `fit` -> `("toggle_span", {"window": id})`, `close` -> `("close_window", {"window": id})`, anything else `None`). `barview.BarView(Gtk.Box)` with `set_content(content: BarContent)`, `set_status(clock: str, battery_percent: int | None, charging: bool, wifi_icon: str | None)`, and callbacks `on_pill_action(action: str)`, `on_glyph_tap(key: str)`. The pill is a `Gtk.MenuButton` with a popover of the `PillItem`s; its tap target is at least 44 px (padding), though the pill is drawn small; glyphs are amber, up to 3, then "+N" in Mist.

- [ ] **Step 1: Write the failing tests.** `test_compositor.py`: `test_window_request_mapping` (move from `DSI-1` targets `DSI-2` and back; span and fit map to `toggle_span`; close; an unknown action -> `None`); `test_request_swallows_a_dead_compositor` (the socket path points at nothing: returns `None`, no exception). `gtk_bar.py`: render `BarView` at 538x48-logical width for the left role (clock, signal, Wi-Fi, battery, nothing at the right) and the right role (pill "Today ▾", three glyphs and "+4") to `$OUT/bar-left.png` and `$OUT/bar-right.png`; assert both non-uniform, and the right one contains `#F2B54A`; open the pill's popover item list and assert it has the labels from `bar_content` for a window.
- [ ] **Step 2:** Run the unittest command and the gtk test -> FAIL.
- [ ] **Step 3:** Implement `compositor.py` and `barview.py`.
- [ ] **Step 4:** Run both -> pass; look at the two pictures against the spec's visual spec.
- [ ] **Step 5:** The checks pass.
- [ ] **Step 6: Commit** `duo-folio: the status bar view and the compositor link`.

### Task 10: Assemble the shell

**Files:**
- Create: `shell/duo-folio/duofolio/shellfacade.py`, `shell/duo-folio/duofolio/launcher.py`, `shell/duo-folio/tests/test_shellfacade.py`
- Modify: `shell/duo-folio/duofolio/app.py`

**Interfaces:**
- Consumes: everything above; `duoshell.notifications.NotificationCenter(app, shell, on_change)`, `duoshell.status`, `duoshell.timefmt`, `duoshell.weather.Weather(changed)`.
- Produces: `shellfacade.ShellFacade(display_monitors: Callable[[], list], wc_request: Callable[..., object])` giving the `NotificationCenter` the attributes it reads (`lit` True, `focus_output(name)`, `monitor_named(name)`, `wake_for_alarm()` a no-op; read `duoshell/notifications.py` for the exact calls). `launcher.AppList(Gtk.Window)` (stopgap, replaced in slice 2): an overlay layer-shell window on one output with a search entry and the installed apps (`Gio.AppInfo.get_all()` filtered by `should_show()`), tapping one launches it after `expect_window` for that output and closes the list. `app.py` builds, per monitor: a Journal window (BACKGROUND) on the left output and a Today window on the right, plus a bar window (TOP, exclusive zone `BAR_HEIGHT`) on each; left and right come from `get_outputs` x order, falling back to `DSI-1` / `DSI-2`.

- [ ] **Step 1: Write the failing test** `test_shellfacade.py`: `monitor_named("DSI-2")` returns the monitor with that connector from a fake list, `None` for an unknown name; `focus_output` calls the injected `wc_request("focus_output", output=name)` once; `lit` is True.
- [ ] **Step 2:** Run the unittest command -> FAIL.
- [ ] **Step 3:** Implement `shellfacade.py`, `launcher.py` and the assembly in `app.py`: a 30 s timer refreshes clock, battery, Wi-Fi (via `duoshell.status`), weather and the day; `NotificationCenter.on_change` recomputes `distinct_apps` and `messages_slab` and refreshes both views; a glyph tap dismisses that app's notifications and launches the app by its desktop entry; `WcLink` state feeds `windows_from_state`, `front_window` and `bar_content` for each bar; pill actions go through `window_request` and `WcLink.request`, "Settings" launches `org.duo2os.Settings` if installed, "Finger writes" flips `SettingsStore` and the canvas; an `edge_swipe` event with `edge == "bottom"` and `kind == "long"` opens `AppList` on its `output`; `MprisWatcher` feeds `set_player` and `on_player_toggle` calls `play_pause`; Today's task tick calls `ClipStore.set_done` and `NextList.tick` (refresh after the grace); "Make task" and "Pin to Today" refresh Today; a task's ink tap calls `JournalView.show_page`; SIGTERM and SIGINT call `JournalView.flush()` and quit (`GLib.unix_signal_add`).
- [ ] **Step 4:** Run the unittest command and ruff -> `OK`, clean.
- [ ] **Step 5: Verify in the simulator.** `timeout 60 scripts/sim/duo-sim --no-build --shell folio` (in the background, log to the scratchpad): the log has no traceback; both bars, Today and the Journal appear (screenshot); `notify-send -c im.received Mira "leaving at 5"` against the simulator's session bus makes an amber glyph on the right bar and fills the Messages slab; `duoctl get_state` still answers; a SIGTERM to the launcher ends it cleanly with the Journal's files written. Then `--shell classic` still starts as before.
- [ ] **Step 6: Commit** `duo-folio: assemble the Folio shell`.

### Task 11: Evidence and docs

**Files:**
- Create: `shell/duo-folio/tests/seed_journal.py` (writes a fixture page, task and pin into a given profile directory through the stores, for the proof run)
- Modify: `shell/duo-folio/README.md`, `scripts/sim/README.md`, `CHANGELOG.md`

- [ ] **Step 1:** README says what Folio is, how to run it (`scripts/sim/duo-sim --shell folio`), the list of duo-shell modules it imports (its reuse surface), where data lives (`$XDG_DATA_HOME/duo-folio/journal/`, `$XDG_CONFIG_HOME/duo-folio/settings.json`; the simulator keeps them in its profile unless `--fresh`), what slice 1 covers and what it does not (spec Non-goals), and "not tested on a phone". `scripts/sim/README.md` documents `--shell` and the "What has been tried" list as it stands after this task. CHANGELOG "Development" gets a Folio entry that claims only what was tried.
- [ ] **Step 2: Proof run.** Seed a profile with `seed_journal.py` (a page of handwriting-like strokes, two tasks, one pin), run `duo-sim --no-build --shell folio` with a scripted session in the scratchpad (not committed) that screenshots the host window after 15 s, sends `notify-send -c im.received`, screenshots again, and with `duoctl` opens a terminal so the pill shows its window and its popover items; look at the pictures: left Journal with ink and tool strip, right Today with weekday, "Next" thumbnails, slabs, the bar rule (clock only on the left; pill and glyphs on the right). Stop it with SIGTERM and confirm `page-0001.json` still parses. Screenshots stay out of git.
- [ ] **Step 3:** Run all checks: component unittest and ruff, the `run-gtk.sh` tests, `mpris_integration.sh`, shellcheck on `scripts/sim/*` and the new script, `cd compositor/duo-wc && cargo test --features windowed` (unchanged, still green), `scripts/check-personal-data --all`.
- [ ] **Step 4: Commit** `duo-folio: evidence run, docs and changelog`.
- [ ] **Step 5:** Tell the owner what was tried and what was not: drawing with the mouse, the eraser, lasso and tasks by hand, the pill's actions on a real window, and a restart with their own ink are the things only they can try.
