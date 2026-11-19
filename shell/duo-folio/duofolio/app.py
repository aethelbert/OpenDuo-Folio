"""The Folio shell: duo-shell's Shell with Folio's home and bars.

`FolioShell` inherits everything the classic shell does for the phone (the lock screen and its
call card, incoming calls, the SIM PIN dialog, notifications, the volume and pen buttons, the
mobile network, the app grid and quick menu) and replaces the two kinds of window slice 1
designed: per panel the home (BACKGROUND, the whole panel: the Journal on the left panel, Today
on the right) and the bar (TOP, with an exclusive zone so apps start below it). The classic code
talks to those through the small adapters below (`FolioBar`, `FolioHome`).
"""

import datetime
import os
import pathlib
import sys
import time
import traceback

from gi.repository import Gdk, Gio, GLib, Gtk
from gi.repository import Gtk4LayerShell as LayerShell

from . import style, tokens
from .appinfo import desktop_app_info
from .appmenu import menu_entries
from .barmodel import bar_content, distinct_apps, front_window, panel_roles, windows_from_state
from .barview import BarView
from .clips import ClipStore
from .compositor import WcLink, window_request
from .drawerviews import AppMenuView, Note, ShadeView
from .journalstore import JournalStore
from .journalview import JournalView
from .mpris import MprisWatcher
from .settings import SettingsStore, finger_writes
from .shademodel import tiles
from .signals import load_glibunix, signal_adder
from .todaymodel import NextList, messages_slab, weather_line
from .todayview import TodayView

SETTINGS_DESKTOP_ID = "org.duo2os.Settings.desktop"
MESSAGES_DESKTOP_ID = "sm.puri.Chatty.desktop"
EVERY = (
    LayerShell.Edge.TOP,
    LayerShell.Edge.BOTTOM,
    LayerShell.Edge.LEFT,
    LayerShell.Edge.RIGHT,
)
TOP_EDGES = (LayerShell.Edge.TOP, LayerShell.Edge.LEFT, LayerShell.Edge.RIGHT)


def log(*args):
    print("duo-folio:", *args, flush=True)


class LayerWindow(Gtk.Window):
    """A layer-shell window on one panel."""

    def __init__(self, app, monitor, layer, namespace, edges, exclusive):
        super().__init__(application=app)
        self.set_decorated(False)
        LayerShell.init_for_window(self)
        LayerShell.set_namespace(self, namespace)
        LayerShell.set_layer(self, layer)
        LayerShell.set_monitor(self, monitor)
        for edge in EVERY:
            LayerShell.set_anchor(self, edge, edge in edges)
        LayerShell.set_exclusive_zone(self, exclusive)
        LayerShell.set_keyboard_mode(self, LayerShell.KeyboardMode.NONE)


class FolioBar:
    """What the classic Shell expects of a panel's status bar, drawn by Folio's BarView."""

    def __init__(self, shell, monitor, left: bool):
        self.shell, self.monitor, self.left = shell, monitor, left
        self.name = monitor.get_connector()
        self.view = BarView(left=left)
        self.view.on_pill_action = shell.pill_action
        self.view.on_glyph_tap = shell.glyph_tapped
        self.locked_sim = False
        self.view.on_mobile_tap = self.mobile_tapped
        self.window = LayerWindow(
            shell.app, monitor, LayerShell.Layer.TOP, "duo-folio-bar", TOP_EDGES, tokens.BAR_HEIGHT
        )
        self.window.set_child(self.view)

    def update(self, state: dict) -> None:
        self.shell.update_bar(self, state)

    def mobile_tapped(self) -> None:
        # A locked SIM: its PIN dialog (classic: the bar's SIM tap); otherwise the quick menu
        if self.locked_sim:
            self.shell.sim_prompt_check(self.name, force=True)
        else:
            self.shell.toggle_quick(self.monitor)

    def present(self) -> None:
        self.window.present()

    def get_visible(self) -> bool:
        return self.window.get_visible()

    def set_visible(self, visible: bool) -> None:
        self.window.set_visible(visible)

    def destroy(self) -> None:
        self.window.set_child(None)
        self.window.destroy()


class _NoWall:
    """Folio's home has no wallpaper layer; the classic wallpaper watcher is told nothing."""

    texture = None

    def set_layout(self, *_args) -> None:
        pass


class FolioHome:
    """What the classic Shell expects of a panel's home screen."""

    editing = False

    def __init__(self, shell, monitor, child: Gtk.Widget, drawers: bool = False):
        self.shell, self.monitor = shell, monitor
        self.name = monitor.get_connector()
        self.wall = _NoWall()
        self.window = LayerWindow(
            shell.app, monitor, LayerShell.Layer.BACKGROUND, "duo-folio-home", EVERY, -1
        )
        self.window.set_child(child)
        # The drawers (a phone panel only): mapped now and kept, duo-wc draws and moves them
        # (crate::drawer). Overlay, the whole panel, the bar's zone included.
        self.drawer_windows: list[Gtk.Window] = []
        self.apps = self.shade = None
        if drawers:
            self.apps = AppMenuView()
            self.apps.on_launch = lambda app_id: shell.launch_from_menu(self.name, app_id)
            self.shade = ShadeView()
            self.shade.on_tile = lambda key: shell.shade_tile(self.name, key)
            self.shade.on_note_open = lambda nid: shell.note_open(self.name, nid)
            self.shade.on_note_dismiss = shell.note_dismiss
            self.shade.on_clear = shell.notes_clear
            self.shade.on_close = lambda: shell.close_drawer(self.name, "shade")
            for view, namespace in ((self.apps, "duo-folio-apps"), (self.shade, "duo-folio-shade")):
                window = LayerWindow(
                    shell.app, monitor, LayerShell.Layer.OVERLAY, namespace, EVERY, -1
                )
                window.add_css_class("folio-drawer")  # Night behind the margins too
                window.set_child(view)
                self.drawer_windows.append(window)

    def present(self) -> None:
        self.window.present()
        for window in self.drawer_windows:
            window.present()

    def populate(self) -> None:
        pass

    def update_widgets(self) -> None:
        self.shell.refresh_today()

    def set_wallpaper(self, *_args) -> None:
        pass

    def set_caption(self, *_args) -> None:
        pass

    def set_desk(self, *_args) -> None:
        pass

    def set_editing(self, *_args) -> None:
        pass

    def destroy(self) -> None:
        for window in [self.window, *self.drawer_windows]:
            window.set_child(None)
            window.destroy()


def _build_class():
    """`FolioShell`: duo-shell's Shell with Folio's panels (built here, as duo-shell is imported late)."""
    from duoshell import status, timefmt
    from duoshell.main import APP_ID as SHELL_APP_ID
    from duoshell.main import Shell

    class Impl(Shell):
        APP_ID = SHELL_APP_ID

        def __init__(self, app):
            # The classic constructor builds the panels (make_bar / make_home) before it
            # returns, so everything they use exists first.
            self.status, self.timefmt = status, timefmt
            os.environ.setdefault("DUO_LOCK_STYLE", "folio")  # duo-lock paints Folio's look
            data = pathlib.Path(GLib.get_user_data_dir()) / "duo-folio"
            config = pathlib.Path(GLib.get_user_config_dir()) / "duo-folio"
            self.store = JournalStore(data / "journal")
            self.settings = SettingsStore(config / "settings.json")
            self.tasks = ClipStore(data / "tasks.json")
            self.pins = ClipStore(data / "pins.json")
            self.next_list = NextList(2)
            self._next_key = None
            self.finger_writes = finger_writes(self.settings)
            self.link = WcLink(lambda _state: None)  # requests only; the classic shell listens
            self.journal = JournalView(
                self.store,
                self.settings,
                self.tasks,
                self.pins,
                self.clips_changed,
                top_inset=tokens.BAR_HEIGHT,
            )
            self.today = TodayView(top_inset=tokens.BAR_HEIGHT)
            self.today.on_task_toggle = self.task_toggle
            self.today.on_task_open = self.task_open
            self.today.on_messages_tap = lambda: self.launch_desktop_id(MESSAGES_DESKTOP_ID)
            self.mpris = MprisWatcher(self.today.set_player)
            self.today.on_player_toggle = self.mpris.play_pause
            self.left = self.right = None
            super().__init__(app)
            provider = Gtk.CssProvider()
            provider.load_from_data(style.css().encode())
            Gtk.StyleContext.add_provider_for_display(
                Gdk.Display.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION + 1
            )
            self.mpris.start()
            GLib.timeout_add_seconds(1, self.tick_next)
            self.clips_changed()
            self.notifications_changed()

        # -- the panels ---------------------------------------------------------------

        def _roles(self):
            monitors = [self.monitors.get_item(i) for i in range(self.monitors.get_n_items())]
            return panel_roles(
                [
                    (m.get_connector() or "", m.get_geometry().x)
                    for m in monitors
                    if m.get_connector()
                ]
            )

        def make_bar(self, monitor):
            self.left, self.right = self._roles()
            log("bar on", monitor.get_connector())
            return FolioBar(self, monitor, left=monitor.get_connector() == self.left)

        def make_home(self, monitor):
            self.left, self.right = self._roles()
            name = monitor.get_connector()
            # Only the phone's two panels carry the Journal and Today; a display plugged in
            # gets an empty home (a desk, as in the classic shell).
            child = (
                self.journal
                if name == self.left
                else self.today
                if name == self.right
                else Gtk.Box()
            )
            log("home on", name)
            return FolioHome(self, monitor, child, drawers=name in (self.left, self.right))

        def dock_wanted(self, st, name):
            # No permanent dock on the home: the Journal owns the bottom. A short swipe up
            # still peeks the dock, and the overview and desks keep theirs.
            want = super().dock_wanted(st, name)
            return None if want == "home" else want

        # -- keeping the views current ------------------------------------------------

        def front(self):
            state = self.wc_state or {}
            return front_window(windows_from_state(state), state.get("active_output"))

        def update_bar(self, bar: FolioBar, state: dict) -> None:
            if bar.left:
                percent, charge = state.get("battery") or (None, None)
                try:
                    wifi_icon = status.wifi_icon(state.get("wifi") or {})
                except Exception:  # no Wi-Fi state yet: no icon
                    wifi_icon = None
                clock = GLib.DateTime.new_now_local().format(timefmt.hm()) or ""
                bar.view.set_status(clock, percent, (charge or "").lower() == "charging", wifi_icon)
            waiting = distinct_apps(self.notifications.store.newest_first())
            bar.view.set_content(
                bar_content(
                    bar.name, self.left, self.right, self.front(), waiting, self.finger_writes
                )
            )

        def refresh_today(self) -> None:
            percent, charge = self.state.get("battery") or (None, None)
            self.today.set_battery(percent, (charge or "").lower() == "charging")
            weather = (
                weather_line(self.weather.lines, self.weather.place_set) if self.weather else None
            )
            self.today.set_day(datetime.date.today(), weather)

        def notifications_changed(self):
            super().notifications_changed()
            self.today.set_messages(messages_slab(self.notifications.store.newest_first()))
            for home in self._drawer_homes():
                home.shade.set_notes(self._notes())

        # -- the drawers (duo-wc moves them: crate::drawer) ---------------------------

        def _drawer_homes(self):
            return [h for h in self.homes.values() if getattr(h, "shade", None) is not None]

        def on_event(self, message):
            super().on_event(message)
            if message.get("event") == "drawer" and message.get("state") == "opening":
                # Being pulled: bring its content up to date (cheap; unchanged apps keep
                # their grid).
                home = self.homes.get(message.get("output"))
                if getattr(home, "shade", None) is not None:
                    if message.get("name") == "apps":
                        home.apps.set_entries(self._app_entries())
                    else:
                        self._fill_shade(home)

        def apps_changed(self):
            super().apps_changed()
            self._apps = None
            for home in self._drawer_homes():
                home.apps.set_entries(self._app_entries())

        def _app_entries(self):
            if getattr(self, "_apps", None) is None:

                def icon(info):
                    gicon = info.get_icon()
                    return gicon.to_string() if gicon is not None else None

                self._apps = menu_entries(Gio.AppInfo.get_all(), icon)
            return self._apps

        def _notes(self):
            return [
                Note(n.id, n.app_name or n.key(), n.summary, n.body)
                for n in self.notifications.store.newest_first()[:8]
            ]

        def _fill_shade(self, home) -> None:
            from duoshell import system

            lit = list((self.wc_state or {}).get("lit") or [])
            panels = [p for p in (self.left, self.right) if p]
            # The time on one panel only: the rightmost lit (as the lock screen).
            shown_on = next((p for p in reversed(panels) if p in lit), self.right)
            now = GLib.DateTime.new_now_local()
            home.shade.set_clock(
                now.format(timefmt.hm()) or "",
                now.format(timefmt.date_long()) or "",
                home.name == shown_on,
            )
            blocked = system.rfkill_blocked("wlan")
            home.shade.set_tiles(tiles(self.state, None if blocked is None else not blocked))
            home.shade.set_notes(self._notes())

        def close_drawer(self, output: str, name: str) -> None:
            self.link.request("set_drawer", output=output, name=name, open=False)

        def launch_from_menu(self, output: str, app_id: str) -> None:
            info = desktop_app_info(app_id)
            if info is None:
                log("%s is not installed" % app_id)
                return
            self.expect_window(output, app_id)
            try:
                info.launch([], Gdk.Display.get_default().get_app_launch_context())
            except GLib.Error as e:
                log("could not start %s: %s" % (app_id, e.message))
            self.close_drawer(output, "apps")

        def shade_tile(self, output: str, key: str) -> None:
            from duoshell import system

            def again(*_a):
                home = self.homes.get(output)
                if getattr(home, "shade", None) is not None:
                    self._fill_shade(home)

            if key == "wifi":
                blocked = system.rfkill_blocked("wlan")
                if blocked is not None:
                    system.helper("wifi", "on" if blocked else "off", done=again)
            elif key == "bluetooth":
                if self.state.get("bluetooth"):
                    self.bluetooth.set_powered(False)
                elif system.rfkill_blocked("bluetooth"):
                    system.helper(
                        "bluetooth", "on", done=lambda _ok: self.bluetooth.set_powered(True)
                    )
                else:
                    self.bluetooth.set_powered(True)
                GLib.timeout_add(600, lambda: again() or False)
            elif key == "dnd" and getattr(self, "dnd", None) is not None and self.dnd.available:
                self.dnd.toggle()
                GLib.timeout_add(300, lambda: again() or False)
            elif key == "airplane":
                on = not system.read_airplane()

                def done(_ok):
                    self.airplane_changed()
                    self.bluetooth.refresh()
                    again()

                system.helper("airplane", "on" if on else "off", done=done)

        def note_open(self, output: str, nid: int) -> None:
            note = next((n for n in self.notifications.store.newest_first() if n.id == nid), None)
            if note is None:
                return
            if note.has_default_action():
                self.notifications.invoke(nid, "default")
            elif note.desktop_entry:
                self.launch_desktop_id(note.desktop_entry + ".desktop")
            self.notifications.dismiss(nid)
            self.close_drawer(output, "shade")

        def note_dismiss(self, nid: int) -> None:
            self.notifications.dismiss(nid)

        def notes_clear(self) -> None:
            for n in list(self.notifications.store.newest_first()):
                self.notifications.dismiss(n.id)

        # -- the bar's actions --------------------------------------------------------

        def pill_action(self, action: str) -> None:
            if action == "settings":
                self.launch_desktop_id(SETTINGS_DESKTOP_ID)
            elif action == "finger_writes":
                self.finger_writes = not self.finger_writes
                self.journal.set_finger_writes(self.finger_writes)
                self.refresh()
            else:
                front = self.front()
                request = window_request(action, front, [self.left, self.right]) if front else None
                if request is not None:
                    self.link.request(request[0], **request[1])

        def glyph_tapped(self, key: str) -> None:
            notes = [n for n in self.notifications.store.newest_first() if n.key() == key]
            if not notes:
                return
            newest = notes[0]
            if newest.has_default_action():
                self.notifications.invoke(newest.id, "default")
            elif newest.desktop_entry:
                self.launch_desktop_id(newest.desktop_entry + ".desktop")
            for n in notes:
                self.notifications.dismiss(n.id)

        # -- Today --------------------------------------------------------------------

        def clips_changed(self) -> None:
            self.today.set_pin(self.pins.newest())
            self.refresh_next(force=True)

        def refresh_next(self, force: bool = False) -> None:
            items = self.next_list.visible(self.tasks.items(), time.monotonic())
            key = tuple((c.id, struck) for c, struck in items)
            if force or key != self._next_key:
                self._next_key = key
                self.today.set_next(items)

        def tick_next(self) -> bool:
            self.refresh_next()
            return True

        def task_toggle(self, clip_id: str, done: bool) -> None:
            self.tasks.set_done(clip_id, done)
            if done:
                self.next_list.tick(clip_id, time.monotonic())
            else:
                self.next_list.untick(clip_id)
            self.refresh_next(force=True)

        def task_open(self, clip_id: str) -> None:
            clip = self.tasks.get(clip_id)
            if clip is not None:
                self.journal.show_page(clip.page)

        # -- starting apps ------------------------------------------------------------

        def launch_desktop_id(self, desktop_id: str) -> None:
            info = desktop_app_info(desktop_id)
            if info is None:
                log("%s is not installed" % desktop_id)
                return
            try:
                info.launch([], Gdk.Display.get_default().get_app_launch_context())
            except GLib.Error as e:
                log("could not start %s: %s" % (desktop_id, e.message))

        # -- the end ------------------------------------------------------------------

        def shutdown(self) -> None:
            try:
                self.journal.flush()
            finally:  # a failing disk must not keep the shell from stopping
                self.mpris.stop()
                self.app.quit()

    return Impl


def _on_signal(number: int, callback) -> None:
    signal_adder(load_glibunix, GLib)(GLib.PRIORITY_DEFAULT, number, callback)


def main(argv=None) -> int:
    from duoshell import trust

    # Children (the apps the grid starts) must not inherit the layer-shell preload nor the
    # trusted Wayland connection's number (as the classic shell's main does).
    os.environ.pop("LD_PRELOAD", None)
    trust.forget_wayland_socket()
    if not LayerShell.is_supported():
        log("the compositor has no wlr-layer-shell (or libgtk4-layer-shell was loaded too late)")
        return 1
    shell_class = _build_class()
    # The classic shell's own application id: what talks to the shell on the bus (Duo Settings,
    # the session) finds Folio under the same name; only one of the two runs.
    app = Gtk.Application(application_id=shell_class.APP_ID, flags=Gio.ApplicationFlags.NON_UNIQUE)
    holder = {}

    def activate(application):
        if "shell" in holder:
            return
        try:
            holder["shell"] = shell_class(application)
        except Exception:  # a shell that cannot start must end, not sit without windows
            traceback.print_exc()
            holder["failed"] = True
            application.quit()
            return
        application.hold()

    def stop():
        if "shell" in holder:
            holder["shell"].shutdown()
        else:
            app.quit()
        return GLib.SOURCE_REMOVE

    app.connect("activate", activate)
    _on_signal(15, stop)  # SIGTERM
    _on_signal(2, stop)  # SIGINT
    status_code = app.run(argv if argv is not None else sys.argv[:1])
    return 1 if holder.get("failed") else status_code
