"""The Folio shell: the Journal on the left panel, Today on the right, one bar over both.

Per panel there are two layer-shell windows: the home (BACKGROUND, the whole panel: the Journal on
the left panel, Today on the right) and the bar (TOP, with an exclusive zone so apps start below
it). The notification daemon, the compositor link, the clock and status, the media player reader
and the task and pin stores are wired to the views here; everything with rules of its own lives
in the modules this one imports.
"""

import datetime
import pathlib
import sys
import time
import traceback

from gi.repository import Gdk, Gio, GLib, Gtk
from gi.repository import Gtk4LayerShell as LayerShell

from . import style, tokens
from .barmodel import (
    bar_content,
    distinct_apps,
    front_window,
    seconds_until_next_minute,
    windows_from_state,
)
from .barview import BarView
from .clips import ClipStore
from .compositor import WcLink, window_request
from .journalstore import JournalStore
from .journalview import JournalView
from .launcher import AppList
from .mpris import MprisWatcher
from .settings import FINGER_WRITES, SettingsStore
from .shellfacade import ShellFacade, desktop_app_info
from .todaymodel import NextList, messages_slab, weather_line
from .todayview import TodayView

APP_ID = "org.duo2os.Folio"
STATUS_EVERY_S = 30
SETTINGS_DESKTOP_ID = "org.duo2os.Settings.desktop"
MESSAGES_DESKTOP_ID = "sm.puri.Chatty.desktop"


def log(*args):
    print("duo-folio:", *args, flush=True)


class LayerWindow(Gtk.Window):
    """A layer-shell window on one panel."""

    def __init__(self, app, monitor, layer, namespace, edges, exclusive, keyboard=None):
        super().__init__(application=app)
        self.connector = monitor.get_connector()
        self.set_decorated(False)
        LayerShell.init_for_window(self)
        LayerShell.set_namespace(self, namespace)
        LayerShell.set_layer(self, layer)
        LayerShell.set_monitor(self, monitor)
        for edge in (
            LayerShell.Edge.TOP,
            LayerShell.Edge.BOTTOM,
            LayerShell.Edge.LEFT,
            LayerShell.Edge.RIGHT,
        ):
            LayerShell.set_anchor(self, edge, edge in edges)
        LayerShell.set_exclusive_zone(self, exclusive)
        LayerShell.set_keyboard_mode(self, keyboard or LayerShell.KeyboardMode.NONE)


class Shell:
    def __init__(self, app):
        from duoshell import status, timefmt
        from duoshell.notifications import NotificationCenter

        self.app = app
        self.status, self.timefmt = status, timefmt
        display = Gdk.Display.get_default()
        provider = Gtk.CssProvider()
        provider.load_from_data(style.css().encode())
        Gtk.StyleContext.add_provider_for_display(
            display, provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )

        data = pathlib.Path(GLib.get_user_data_dir()) / "duo-folio"
        config = pathlib.Path(GLib.get_user_config_dir()) / "duo-folio"
        self.store = JournalStore(data / "journal")
        self.settings = SettingsStore(config / "settings.json")
        self.tasks = ClipStore(data / "tasks.json")
        self.pins = ClipStore(data / "pins.json")
        self.next_list = NextList(2)
        self._next_key = None
        self.finger_writes = bool(self.settings.get(FINGER_WRITES, True))

        self.wc = WcLink(self._on_state, self._on_event)
        self.monitors = display.get_monitors()
        self.facade = ShellFacade(lambda: self.wc.state, self._monitor_list)
        self.notifications = NotificationCenter(app, self.facade, self._notifications_changed)

        self.journal = JournalView(
            self.store,
            self.settings,
            self.tasks,
            self.pins,
            self._clips_changed,
            top_inset=tokens.BAR_HEIGHT,
        )
        self.today = TodayView(top_inset=tokens.BAR_HEIGHT)
        self.today.on_task_toggle = self._task_toggle
        self.today.on_task_open = self._task_open
        self.today.on_messages_tap = lambda: self._launch_desktop_id(MESSAGES_DESKTOP_ID)
        self.today.on_player_toggle = lambda: self.mpris.play_pause()
        self.surfaces: list[Gtk.Window] = []
        self.bars: dict[str, BarView] = {}
        self.applists: list[AppList] = []
        self._connectors: tuple = ()
        self.left = self.right = None

        self.weather = None  # set below: Weather calls back while it is made
        self.battery_path = status.find_battery()
        self.wifi_iface = status.find_wifi_iface()
        log("battery %s, wifi %s" % (self.battery_path, self.wifi_iface))
        self.weather = self._make_weather()
        self.mpris = MprisWatcher(self.today.set_player)

        self.sync_monitors()
        self.monitors.connect("items-changed", lambda *_a: GLib.idle_add(self.sync_monitors))
        self.mpris.start()
        self.wc.start()
        GLib.timeout_add_seconds(STATUS_EVERY_S, self._tick_status)
        self._tick_clock()
        GLib.timeout_add_seconds(1, self._tick_next)
        self._clips_changed()
        self._notifications_changed()

    # -- panels -------------------------------------------------------------------

    def _monitor_list(self) -> list:
        return [self.monitors.get_item(i) for i in range(self.monitors.get_n_items())]

    def sync_monitors(self) -> bool:
        monitors = sorted(self._monitor_list(), key=lambda m: m.get_geometry().x)
        connectors = tuple(m.get_connector() for m in monitors)
        if connectors == self._connectors:
            return False
        self._connectors = connectors
        for window in self.surfaces:
            window.set_child(None)
            window.destroy()
        self.surfaces, self.bars = [], {}
        if not monitors:
            return False
        self.left, self.right = connectors[0], connectors[-1]
        every = (
            LayerShell.Edge.TOP,
            LayerShell.Edge.BOTTOM,
            LayerShell.Edge.LEFT,
            LayerShell.Edge.RIGHT,
        )
        top = (LayerShell.Edge.TOP, LayerShell.Edge.LEFT, LayerShell.Edge.RIGHT)
        for monitor in monitors:
            name = monitor.get_connector()
            home = LayerWindow(
                self.app, monitor, LayerShell.Layer.BACKGROUND, "duo-folio-home", every, -1
            )
            home.set_child(self.journal if name == self.left else self.today)
            bar_window = LayerWindow(
                self.app, monitor, LayerShell.Layer.TOP, "duo-folio-bar", top, tokens.BAR_HEIGHT
            )
            bar = BarView(left=name == self.left)
            bar.on_pill_action = self._pill_action
            bar.on_glyph_tap = self._glyph_tapped
            bar_window.set_child(bar)
            self.bars[name] = bar
            self.surfaces += [home, bar_window]
            home.present()
            bar_window.present()
            log("home and bar on", name, "(left)" if name == self.left else "(right)")
        self._refresh_bars()
        self._tick_status()
        return False

    # -- the bar ------------------------------------------------------------------

    def _front(self):
        state = self.wc.state or {}
        return front_window(windows_from_state(state), state.get("active_output"))

    def _refresh_bars(self) -> None:
        waiting = (
            distinct_apps(self.notifications.store.newest_first())
            if hasattr(self, "notifications")
            else []
        )
        front = self._front()
        for name, bar in self.bars.items():
            bar.set_content(
                bar_content(name, self.left, self.right, front, waiting, self.finger_writes)
            )

    def _on_state(self, _state: dict) -> None:
        self._refresh_bars()

    def _on_event(self, event: dict) -> None:
        if (
            event.get("event") == "edge_swipe"
            and event.get("edge") == "bottom"
            and event.get("kind") == "long"
        ):
            self._open_apps(event.get("output"))

    def _tick_clock(self) -> bool:
        """Refresh the bar at each minute change, whatever goes wrong in a refresh."""
        try:
            self._tick_status()
        finally:
            now = GLib.DateTime.new_now_local()
            delay = seconds_until_next_minute(now.get_second())
            GLib.timeout_add_seconds(delay, self._tick_clock)
        return GLib.SOURCE_REMOVE

    def _tick_status(self) -> bool:
        try:
            self._refresh_status()
        except Exception as e:  # one bad refresh must not stop the timer
            log("status refresh failed: %s" % e)
        return True

    def _refresh_status(self) -> None:
        percent, state = self.status.read_battery(self.battery_path)
        charging = (state or "").lower() == "charging"
        try:
            wifi_icon = self.status.wifi_icon(self.status.read_wifi(self.wifi_iface))
        except Exception as e:  # no wpa socket we may use: no Wi-Fi icon
            log("wifi: %s" % e)
            wifi_icon = None
        clock = GLib.DateTime.new_now_local().format(self.timefmt.hm()) or ""
        bar = self.bars.get(self.left)
        if bar is not None:
            bar.set_status(clock, percent, charging, wifi_icon)
        self.today.set_battery(percent, charging)
        weather = weather_line(self.weather.lines, self.weather.place_set) if self.weather else None
        self.today.set_day(datetime.date.today(), weather)

    def _make_weather(self):
        try:
            from duoshell.weather import Weather

            return Weather(self._tick_status)
        except Exception as e:
            log("no weather: %s" % e)
            return None

    def _pill_action(self, action: str) -> None:
        if action == "settings":
            self._launch_desktop_id(SETTINGS_DESKTOP_ID)
        elif action == "finger_writes":
            self.finger_writes = not self.finger_writes
            self.journal.set_finger_writes(self.finger_writes)
            self._refresh_bars()
        else:
            front = self._front()
            request = window_request(action, front, [self.left, self.right]) if front else None
            if request is not None:
                self.wc.request(request[0], **request[1])

    # -- notifications ------------------------------------------------------------

    def _notifications_changed(self) -> None:
        self._refresh_bars()
        self.today.set_messages(messages_slab(self.notifications.store.newest_first()))

    def _glyph_tapped(self, key: str) -> None:
        notes = [n for n in self.notifications.store.newest_first() if n.key() == key]
        if not notes:
            return
        newest = notes[0]
        if newest.has_default_action():
            self.notifications.invoke(newest.id, "default")
        elif newest.desktop_entry:
            self._launch_desktop_id(newest.desktop_entry + ".desktop")
        for n in notes:
            self.notifications.dismiss(n.id)

    # -- Today --------------------------------------------------------------------

    def _clips_changed(self) -> None:
        self.today.set_pin(self.pins.newest())
        self._refresh_next(force=True)

    def _refresh_next(self, force: bool = False) -> None:
        items = self.next_list.visible(self.tasks.items(), time.monotonic())
        key = tuple((c.id, struck) for c, struck in items)
        if force or key != self._next_key:
            self._next_key = key
            self.today.set_next(items)

    def _tick_next(self) -> bool:
        self._refresh_next()
        return True

    def _task_toggle(self, clip_id: str, done: bool) -> None:
        self.tasks.set_done(clip_id, done)
        if done:
            self.next_list.tick(clip_id, time.monotonic())
        else:
            self.next_list.untick(clip_id)
        self._refresh_next(force=True)

    def _task_open(self, clip_id: str) -> None:
        clip = self.tasks.get(clip_id)
        if clip is not None:
            self.journal.show_page(clip.page)

    # -- starting apps ------------------------------------------------------------

    def _launch_desktop_id(self, desktop_id: str) -> None:
        info = desktop_app_info(desktop_id)
        if info is None:
            log("%s is not installed" % desktop_id)
            return
        self._launch(info, None)

    def _launch(self, info, output: str | None) -> None:
        if output:
            self.wc.request("expect_window", output=output)
        try:
            info.launch([], Gdk.Display.get_default().get_app_launch_context())
        except GLib.Error as e:
            log("could not start %s: %s" % (info.get_id(), e.message))

    def _open_apps(self, output: str | None) -> None:
        monitor = self.facade.monitor_named(output)
        if monitor is None:
            return
        for existing in list(self.applists):
            existing.close_list()
        self.applists.append(
            AppList(
                self.app, monitor, lambda info: self._launch(info, output), self.applists.remove
            )
        )

    # -- the end ------------------------------------------------------------------

    def shutdown(self) -> None:
        try:
            self.journal.flush()
        finally:  # a failing disk must not keep the shell from stopping
            self.mpris.stop()
            self.wc.stop()
            self.app.quit()


def _on_signal(number: int, callback) -> None:
    try:  # GLib 2.78+
        import gi

        gi.require_version("GLibUnix", "2.0")
        from gi.repository import GLibUnix

        GLibUnix.signal_add(GLib.PRIORITY_DEFAULT, number, callback)
    except (ValueError, ImportError):
        GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, number, callback)


def main(argv=None) -> int:
    if not LayerShell.is_supported():
        log("the compositor has no wlr-layer-shell (or libgtk4-layer-shell was loaded too late)")
        return 1
    app = Gtk.Application(application_id=APP_ID, flags=Gio.ApplicationFlags.NON_UNIQUE)
    holder = {}

    def activate(application):
        if "shell" in holder:
            return
        try:
            holder["shell"] = Shell(application)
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
    status = app.run(argv if argv is not None else sys.argv[:1])
    return 1 if holder.get("failed") else status
