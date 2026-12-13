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

from . import haptics, pentool, style, theme, tokens
from .appinfo import desktop_app_info
from .barmodel import (
    Roles,
    content_roles,
    distinct_apps,
    front_window,
    home_margins,
    layout_roles,
    role_content,
    windows_from_state,
)
from .barview import BarView
from .clips import ClipStore
from .compositor import WcLink, window_request
from .hinge import HingeStore, facing_edge
from .journalstore import JournalStore
from .journalview import JournalView
from .keyglue import KeyboardGlue
from .settings import SettingsStore, finger_writes
from .shadefeed import icon_name, shade_list
from .signals import load_glibunix, signal_adder
from .todaymodel import (
    NextList,
    agenda_time,
    alarm_line,
    calendar_span,
    day_rows,
    event_line,
    next_and_todo,
    next_event,
    parse_events,
    today_events,
    weather_line,
)
from .todayview import TodayView

SETTINGS_DESKTOP_ID = "org.duo2os.Settings.desktop"
DAYS_MAX = 14  # the pages Today's "Days" lists
TASKS_MAX = 8  # the open tasks its "Agenda" lists
# Android's calendar (Outlook's synced events) for Today: root's helper, sudo without a
# password for the GUI user (android/install-files.sh).
ANDROID_TASK = "/usr/local/sbin/duo2-android-task"
EVENTS_EVERY_S = 300
EVERY = (
    LayerShell.Edge.TOP,
    LayerShell.Edge.BOTTOM,
    LayerShell.Edge.LEFT,
    LayerShell.Edge.RIGHT,
)
TOP_EDGES = (LayerShell.Edge.TOP, LayerShell.Edge.LEFT, LayerShell.Edge.RIGHT)


HOME_APP = "duo-folio-home"  # the home's panels, as duo-wc knows them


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
        # A locked SIM: its PIN dialog (classic: the bar's SIM tap); otherwise the shade
        # (duo-wc's own: crate::shadestate)
        if self.locked_sim:
            self.shell.sim_prompt_check(self.name, force=True)
        else:
            self.shell.link.request("shade", action="open", output=self.name)

    def present(self) -> None:
        # not on a panel duo-wc's taskbar serves (barmodel.Roles.bar): no flash of a bar and
        # its exclusive zone at the start
        if self.shell._layout().bar(self.name) != "none":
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

    def __init__(self, shell, monitor, child: Gtk.Widget):
        self.shell, self.monitor = shell, monitor
        self.name = monitor.get_connector()
        self.wall = _NoWall()
        self.window = LayerWindow(
            shell.app, monitor, LayerShell.Layer.BACKGROUND, HOME_APP, EVERY, -1
        )
        self.window.set_child(child)
        # The taskbar, the app drawer and the notification shade are duo-wc's own
        # (compositor/duo-wc/src/taskbar.rs, dockstate.rs, shadestate.rs).
        self.margins = {}

    def set_margins(self, margins: dict) -> None:
        """Keep clear of duo-wc's taskbar (barmodel.home_margins): the layer's margins."""
        if margins == self.margins:
            return
        self.margins = dict(margins)
        edges = {
            "top": LayerShell.Edge.TOP,
            "bottom": LayerShell.Edge.BOTTOM,
            "left": LayerShell.Edge.LEFT,
            "right": LayerShell.Edge.RIGHT,
        }
        for name, edge in edges.items():
            LayerShell.set_margin(self.window, edge, margins.get(name, 0))

    def present(self) -> None:
        self.window.present()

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
        self.window.set_child(None)
        self.window.destroy()


def _build_class():
    """`FolioShell`: duo-shell's Shell with Folio's panels (built here, as duo-shell is imported late)."""
    from duoshell import alarmsmodel, mobilemodel, status, timefmt
    from duoshell.main import APP_ID as SHELL_APP_ID
    from duoshell.main import Shell

    class Impl(Shell):
        APP_ID = SHELL_APP_ID

        def __init__(self, app):
            # The classic constructor builds the panels (make_bar / make_home) before it
            # returns, so everything they use exists first.
            # The theme (Settings > Appearance) before anything, the Journal too, is built from it.
            tokens.apply_colours()
            self.status, self.timefmt = status, timefmt
            os.environ.setdefault("DUO_LOCK_STYLE", "folio")  # duo-lock paints Folio's look
            data = pathlib.Path(GLib.get_user_data_dir()) / "duo-folio"
            config = pathlib.Path(GLib.get_user_config_dir()) / "duo-folio"
            self.store = JournalStore(data / "journal")
            self.settings = SettingsStore(config / "settings.json")
            self.tasks = ClipStore(data / "tasks.json")
            self.pins = ClipStore(data / "pins.json")
            # the hinge's pocket: what Today clipped, until it is placed on a page
            self.hinge = HingeStore(data / "hinge.json")
            self.next_list = NextList(TASKS_MAX)
            self._next_key = None
            self._agenda_key = None
            self._date = datetime.date.today()
            self._event_line = None
            # not self.events: duo-shell's Shell keeps duo-wc's event stream under that name
            self.calendar_events = []
            self._events_busy = False
            self.finger_writes = finger_writes(self.settings)
            self.link = WcLink(lambda _state: None)  # requests only; the classic shell listens
            # No top inset: duo-wc's taskbar carries the status on the phone's panels (no Folio
            # bar there, barmodel.Roles.bar), so the page and the clock start at the top.
            self.journal = JournalView(
                self.store,
                self.settings,
                self.tasks,
                self.pins,
                self.clips_changed,
                more=(("view-dual-symbolic", "Open as notebook", self.open_notebook),),
                on_pen_menu=self.pen_menu,
                hinge=self.hinge,
                glance=True,
            )
            self.journal.on_page_shown = self.page_shown
            self.journal.on_saved = self.page_saved
            self.journal.on_hinge_changed = self.show_in_hinge
            self.today = TodayView()
            # Today scrolls if a panel is ever too short for it (a safety net: its lists
            # scroll by themselves, and on its side it turns wide, _relayout).
            self.today_scroll = Gtk.ScrolledWindow()
            self.today_scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
            self.today_scroll.set_child(self.today)
            self._roles_now = None
            self._placed = False
            self.today.on_day_open = self.journal.show_page
            self.today.on_task_toggle = self.task_toggle
            self.today.on_task_open = self.task_open
            self.today.on_clip_event = self.clip_event
            self.today.on_clip_ink = self.clip_ink
            self.today.on_alarms = lambda: self.open_alarms(self.right or self.left)
            self.today.on_clock_format = self.set_clock_format
            # The clock on 12 or 24 hours (Settings, or the clock held), and Clocks' alarms: the
            # screens follow both as they change.
            self.clock_settings = timefmt.settings()
            if self.clock_settings is not None:
                key = "changed::" + timefmt.KEY
                self.clock_settings.connect(key, lambda _s, _k: self.clock_changed())
            self.alarms, self.alarm_settings = [], self._alarm_settings()
            self.left = self.right = None
            super().__init__(app)
            self._first_look()
            self._css = Gtk.CssProvider()
            self._css.load_from_data(style.css().encode())
            Gtk.StyleContext.add_provider_for_display(
                Gdk.Display.get_default(), self._css, style.PRIORITY
            )
            colours = Gio.File.new_for_path(tokens.colours_path())
            self._colours_monitor = colours.monitor_file(Gio.FileMonitorFlags.NONE, None)
            self._colours_monitor.connect("changed", self._colours_changed)
            GLib.timeout_add_seconds(1, self.tick)
            GLib.timeout_add_seconds(EVENTS_EVERY_S, self.fetch_events)
            self.fetch_events()
            self.clips_changed()
            self.refresh_days()
            self.show_in_hinge()
            self.tick()
            self.notifications_changed()

        def _colours_changed(self, _monitor, _file, _other, _event) -> None:
            """Settings wrote other colours: Folio's screens and the apps' look follow (duo-wc
            reads the file itself)."""
            try:
                if not tokens.apply_colours():
                    return
                self._css.load_from_data(style.css().encode())
                self.journal.look_changed()
                self.clips_changed()  # Today's pictures of ink
                self.refresh_days()
                self._look_tool("refresh")
            except Exception:
                traceback.print_exc()

        def _first_look(self) -> None:
            """The Folio look for every app: the image cannot write it (it needs the user's
            session for gsettings), so Folio does at its first start in a home; at later ones it
            is written again if the theme or Folio is another. And dark or light for all of them
            as Settings has it: an image's apps are dark until it was said, Folio is not."""
            first = not theme.applied(pathlib.Path.home())
            self._look_tool("apply" if first else "refresh")
            self._run(["duo-appearance"])

        def _look_tool(self, what: str) -> None:
            here = os.path.dirname(os.path.dirname(__file__))
            self._run([os.path.join(here, "duo-folio-theme"), what])

        def _run(self, argv: list[str]) -> None:
            try:
                Gio.Subprocess.new(argv, Gio.SubprocessFlags.NONE)
            except GLib.Error as e:
                log("the apps' look: %s" % e.message)

        # -- the panels ---------------------------------------------------------------

        def _content(self):
            """(the Journal's panel, Today's panel): by the screen, never by the layout."""
            return content_roles(
                [
                    self.monitors.get_item(i).get_connector()
                    for i in range(self.monitors.get_n_items())
                    if self.monitors.get_item(i).get_connector()
                ]
            )

        def _layout(self) -> Roles:
            monitors = [self.monitors.get_item(i) for i in range(self.monitors.get_n_items())]
            # duo-wc's taskbar carries the status on the phone's panels: no top bar there
            return layout_roles(
                [
                    (m.get_connector(), m.get_geometry().x, m.get_geometry().y)
                    for m in monitors
                    if m.get_connector()
                ],
                taskbar=True,
            )

        def make_bar(self, monitor):
            self.left, self.right = self._content()
            # A rotation changes the layout: the roles follow (the bar to the top, Today wide).
            monitor.connect("notify::geometry", lambda *_a: GLib.idle_add(self._relayout))
            log("bar on", monitor.get_connector())
            return FolioBar(self, monitor, left=monitor.get_connector() == self.left)

        def make_home(self, monitor):
            self.left, self.right = self._content()
            name = monitor.get_connector()
            # Only the phone's two panels carry the Journal and Today; a display plugged in
            # gets an empty home (a desk, as in the classic shell).
            child = (
                self.journal
                if name == self.left
                else self.today_scroll
                if name == self.right
                else Gtk.Box()
            )
            log("home on", name)
            return FolioHome(self, monitor, child)

        def dock_wanted(self, st, name):
            # No classic dock in Folio: not on the home (the Journal owns the bottom), not in the
            # overview (Folio's columns), not on a swipe (a swipe up carries the app). A desk (a
            # display plugged in) keeps its taskbar.
            want = super().dock_wanted(st, name)
            return want if want == "taskbar" else None

        # -- keeping the views current ------------------------------------------------

        def front(self):
            state = self.wc_state or {}
            return front_window(windows_from_state(state), state.get("active_output"))

        def update_bar(self, bar: FolioBar, state: dict) -> None:
            roles = self._roles_now or self._layout()
            role = roles.bar(bar.name)
            bar.window.set_visible(role != "none")
            bar.view.set_paper(bar.name == self.left)  # the Journal's panel: paper
            if role in ("status", "all"):
                percent, charge = state.get("battery") or (None, None)
                try:
                    wifi_icon = status.wifi_icon(state.get("wifi") or {})
                except Exception:  # no Wi-Fi state yet: no icon
                    wifi_icon = None
                mobile = mobilemodel.bar(state.get("mobile"), bool(state.get("airplane")))
                bar.locked_sim = bool(mobile and mobile.get("locked"))
                clock = timefmt.clock(GLib.DateTime.new_now_local())
                bar.view.set_status(
                    clock, percent, (charge or "").lower() == "charging", wifi_icon, mobile
                )
            waiting = distinct_apps(self.notifications.store.newest_first())
            bar.view.set_content(role_content(role, self.front(), waiting, self.finger_writes))

        def refresh(self):
            self._relayout(refresh=False)
            super().refresh()

        def keep_clear_of_taskbar(self) -> None:
            """duo-wc's taskbar along the absolute bottom (its state's `taskbar`): the Journal
            and Today keep clear of it, following the keyboard and laptop mode."""
            taskbar = (self.wc_state or {}).get("taskbar")
            for home in list(self.homes.values()):
                if isinstance(home, FolioHome):
                    home.set_margins(home_margins(taskbar, home.name))

        def _relayout(self, refresh: bool = True) -> bool:
            """The roles from the panels' layout now: the Journal on the first panel, Today on
            the second, the bar at the absolute top (stacked: the upper panel's), Today wide
            on its side. Idle-safe (returns False)."""
            roles = self._layout()
            content = self._content()
            if (roles, content) != (self._roles_now, (self.left, self.right)) or not self._placed:
                self._roles_now = roles
                self.left, self.right = content
                # The Journal and Today stay on their screens; only the bar follows the layout.
                for home in self.homes.values():
                    if home.window.get_child() in (self.journal, self.today_scroll):
                        home.window.set_child(None)
                if self.left in self.homes:
                    self.homes[self.left].window.set_child(self.journal)
                if self.right in self.homes and self.right != self.left:
                    self.homes[self.right].window.set_child(self.today_scroll)
                self._placed = bool(self.homes)
                log(
                    "Journal on %s, Today on %s; bar on %s%s"
                    % (
                        self.left,
                        self.right,
                        roles.first,
                        " (stacked)" if roles.stacked else "",
                    )
                )
                if refresh:
                    super().refresh()
            today = self.homes.get(self.right)
            if today is not None:
                g = today.monitor.get_geometry()
                self.today.set_wide(g.width > g.height)
            journal = self.homes.get(self.left)
            if journal is not None:
                g = journal.monitor.get_geometry()
                self.journal.set_wide(g.width > g.height)
                # the hinge on the Journal's edge that faces Today (stacked: the top edge)
                other = today.monitor.get_geometry() if today is not None else None
                self.journal.set_hinge_edge(
                    facing_edge((g.x, g.y), (other.x, other.y) if other is not None else None)
                )
            return False

        def refresh_today(self) -> None:
            weather = (
                weather_line(self.weather.lines, self.weather.place_set) if self.weather else None
            )
            self.today.set_day(datetime.date.today(), weather)
            self.show_event()

        # -- the next calendar event (Android's calendar: Outlook's synced events) ------

        def fetch_events(self) -> bool:
            """Today and tomorrow from Android's calendar, every few minutes and at the start.
            When Android does not run (the helper's exit 3) or the query fails, the events
            read last stay; ended ones drop out by themselves (show_event)."""
            self.show_event()
            if self._events_busy or not os.path.exists(ANDROID_TASK):
                return True
            start, end = calendar_span(datetime.datetime.now())
            words = ["events", str(start), str(end)]
            # the helper reads the calendar for the shell only: duo-wc's grant says it is us
            grant = self.link.request("grant", action=" ".join(words)) or {}
            argv = ["sudo", "-n", ANDROID_TASK, *words]
            flags = (
                Gio.SubprocessFlags.STDIN_PIPE
                | Gio.SubprocessFlags.STDOUT_PIPE
                | Gio.SubprocessFlags.STDERR_SILENCE
            )
            try:
                proc = Gio.Subprocess.new(argv, flags)
            except GLib.Error as e:
                log("calendar: %s" % e.message)
                return True
            self._events_busy = True
            token = "%s\n" % grant.get("token", "")
            proc.communicate_async(GLib.Bytes.new(token.encode()), None, self._events_read)
            return True

        def _events_read(self, proc, result) -> None:
            self._events_busy = False
            try:
                _ok, out, _err = proc.communicate_finish(result)
            except GLib.Error as e:
                log("calendar: %s" % e.message)
                return
            if not (proc.get_if_exited() and proc.get_exit_status() == 0):
                return
            # Bytes, decoded leniently: the helper cuts a title at 200 bytes, perhaps inside a
            # character, which would fail a UTF-8 read of the whole output.
            data = out.get_data() if out is not None else b""
            self.calendar_events = parse_events(bytes(data).decode("utf-8", "replace"))
            self.show_event()

        def show_event(self) -> None:
            now = datetime.datetime.now()
            ev = next_event(self.calendar_events, int(now.timestamp() * 1000))
            self._event_line = event_line(ev, now, timefmt.clock) if ev is not None else None
            self.today.set_event(self._event_line)
            self.refresh_agenda()

        def notifications_changed(self):
            # The messages are in duo-wc's shade (Today has no Messages card any more).
            super().notifications_changed()
            self.send_shade_notes()

        # -- the notification shade (duo-wc's own: crate::shadestate) -----------------

        def send_shade_notes(self) -> None:
            """The notifications, for duo-wc's shade to list (on every change, and to a
            duo-wc that started again)."""

            def time_of(at: float) -> str:
                return timefmt.clock(GLib.DateTime.new_from_unix_local(int(at)))

            def desktop_icon(desktop_id: str) -> str | None:
                info = desktop_app_info(desktop_id + ".desktop")
                icon = info.get_icon() if info is not None else None
                return icon.to_string() if icon is not None else None

            notes = shade_list(
                self.notifications.store.newest_first(),
                time.time(),
                time_of,
                lambda n: icon_name(n.icon(), desktop_icon),
            )
            self.link.request("set_notifications", notes=notes)

        def shade_action(self, message: dict) -> None:
            """What was tapped on duo-wc's shade (it closes itself)."""
            action, output = message.get("action"), message.get("output") or self.right
            nid = message.get("id")
            if action == "open" and isinstance(nid, int):
                self.note_open(output, nid)
            elif action == "dismiss" and isinstance(nid, int):
                self.notifications.dismiss(nid)
            elif action == "clear":
                for n in list(self.notifications.store.newest_first()):
                    self.notifications.dismiss(n.id)
            elif action == "pen":
                # the state the shade showed and asked for (a toggle only when it differs)
                on = message.get("on")
                if not isinstance(on, bool) or on != self.finger_writes:
                    self.pill_action("finger_writes")
            elif action == "sim":
                self.sim_prompt_check(output, force=True)

        def on_event(self, message):
            super().on_event(message)
            if message.get("event") == "state" or isinstance(message.get("ok"), dict):
                self._watch_notebook()
                self.keep_clear_of_taskbar()
            if isinstance(message.get("ok"), dict):
                # a (new) subscription: duo-wc may have started again with an empty shade
                self.send_shade_notes()
                self.send_clock()
            if pentool.follow(message, HOME_APP, self.journal.set_pen, self.journal.undo):
                return
            if message.get("event") == "shade_action":
                self.shade_action(message)
                return
            if haptics.play(self, message):
                # multitasking opened, an app closed there (duo-wc): felt
                return
            # Folio's keyboard, drawn and typed by duo-wc (keyglue: its claim, haptics,
            # suggestions). (Not `keyboard`: the classic shell's keyboard helper is that.)
            if getattr(self, "folio_keys", None) is None:
                self.folio_keys = KeyboardGlue(self)
            self.folio_keys.on_event(message)
            if message.get("event") == "power_action":
                self.power_action(message.get("action"))
                return
            if message.get("event") == "top_colour":
                # The app open under a panel's bar: the bar takes its colour (null: home).
                bar = self.bars.get(message.get("output"))
                if bar is not None:
                    rgb = message.get("rgb")
                    bar.view.set_tint(
                        tuple(rgb) if isinstance(rgb, list) and len(rgb) == 3 else None
                    )
                return

        def pen_menu(self) -> None:
            """The pen's menu by hand (the Journal's "..."), on the Journal's panel."""
            if self.left is not None:
                self.link.request("pen_menu", output=self.left)

        # -- the Journal as a notebook (org.duo2os.Journal, spread over both panels) ----

        NOTEBOOK = "org.duo2os.Journal"

        def open_notebook(self) -> None:
            """The Journal as two facing pages over both panels, from the page shown here."""
            self.journal.flush()
            command = "duo-folio-journal --page %d" % self.journal.page.number
            try:
                info = Gio.AppInfo.create_from_commandline(
                    command, "Journal", Gio.AppInfoCreateFlags.NONE
                )
                info.launch([], Gdk.Display.get_default().get_app_launch_context())
                self._notebook_pending = True
                log("notebook opened from page", self.journal.page.number)
            except GLib.Error as e:
                log("could not open the notebook: %s" % e.message)

        def _watch_notebook(self) -> None:
            """Span the notebook as it comes; when it goes, show its ink here."""
            windows = (self.wc_state or {}).get("windows") or []
            mine = [w for w in windows if w.get("app_id") == self.NOTEBOOK]
            if mine and getattr(self, "_notebook_pending", False):
                self._notebook_pending = False
                if mine[0].get("placement") != "span":
                    self.link.request("move_window", app_id=self.NOTEBOOK, target="span")
            was_open = getattr(self, "_notebook_open", False)
            self._notebook_open = bool(mine)
            if was_open and not mine:
                self.journal.show_page(self.journal.page.number)  # reload: the notebook wrote

        # -- the power menu (duo-wc's own: its crate::powermenu) ----------------------

        def power_action(self, action) -> None:
            """What was chosen there: the lock screen is the shell's; before the phone goes off
            (duo-wc sees to that, half a second from now) the page's ink is put on the disk."""
            log("power menu:", action)
            if action == "lock":
                self.lock_now("the power menu")
            elif action in ("poweroff", "reboot"):
                self.journal.flush()

        def note_open(self, output: str, nid: int) -> None:
            note = next((n for n in self.notifications.store.newest_first() if n.id == nid), None)
            if note is None:
                return
            if note.has_default_action():
                self.notifications.invoke(nid, "default")
            elif note.desktop_entry:
                self.launch_desktop_id(note.desktop_entry + ".desktop")
            self.notifications.dismiss(nid)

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
            self.today.set_clippings(self.pins.items())
            self.refresh_next(force=True)

        def refresh_next(self, force: bool = False) -> None:
            """The Agenda's tasks (ticked ones stay a few seconds, NextList) when they changed."""
            items = self.next_list.visible(self.tasks.items(), time.monotonic())
            key = tuple((c.id, struck) for c, struck in items)
            if force or key != self._next_key:
                self._next_key = key
                self.refresh_agenda(force=True)

        def refresh_agenda(self, force: bool = False) -> None:
            """Today's Agenda (today's events and the open tasks) and the Journal's Next and
            To do, when they changed."""
            now = datetime.datetime.now()
            events = [
                (
                    "event:%d:%s" % (e.begin_ms, e.title),
                    agenda_time(e, now, timefmt.clock),
                    e.title,
                    ended,
                )
                for e, ended in today_events(self.calendar_events, now)
            ]
            tasks = self.next_list.visible(self.tasks.items(), time.monotonic())
            key = (tuple(events), tuple((c.id, s) for c, s in tasks), self._event_line)
            if not force and key == self._agenda_key:
                return
            self._agenda_key = key
            self.today.set_agenda(events, tasks)
            open_tasks = [c for c in self.tasks.items() if not c.done]
            self.journal.set_glance(*next_and_todo(self._event_line, open_tasks))

        def tick(self) -> bool:
            """Every second: the clock, a new day, and the tasks ticked a moment ago."""
            time.tzset()  # another time zone, set while Folio runs (GLib's clock sees it itself)
            self.today.set_clock(timefmt.clock(GLib.DateTime.new_now_local()))
            self.show_alarms()
            if datetime.date.today() != self._date:
                self._date = datetime.date.today()
                self.refresh_today()
                self.refresh_days()  # "Today" and "Yesterday" move on
            if self.journal.follow_today():
                self.refresh_days()
            self.refresh_next()
            return True

        # -- the clock's hours, the alarms ------------------------------------------------

        def set_clock_format(self, value: str) -> None:
            """Chosen on the clock: for every app (GNOME's setting, as Settings writes it)."""
            if self.clock_settings is not None and value in timefmt.FORMATS:
                log("the clock:", value)
                self.clock_settings.set_string(timefmt.KEY, value)

        def clock_changed(self) -> None:
            """Every time shown is written anew: Today, the Journal's cards, the shade, duo-wc's
            taskbar."""
            self.tick()
            self.show_event()
            self.refresh_agenda(force=True)
            self.send_clock()
            self.send_shade_notes()

        def send_clock(self) -> None:
            self.link.request("set_clock", hours=24 if timefmt.is_24h() else 12)

        def _alarm_settings(self):
            """GNOME Clocks' settings, or None without Clocks."""
            source = Gio.SettingsSchemaSource.get_default()
            if source is None or source.lookup(alarmsmodel.SCHEMA, True) is None:
                return None
            settings = Gio.Settings.new(alarmsmodel.SCHEMA)
            settings.connect("changed::" + alarmsmodel.ALARMS_KEY, lambda s, _k: self._alarms(s))
            self._alarms(settings)
            return settings

        def _alarms(self, settings) -> None:
            self.alarms = settings.get_value(alarmsmodel.ALARMS_KEY).unpack()
            self.show_alarms()

        def show_alarms(self) -> None:
            now = datetime.datetime.now().astimezone()
            rings = alarmsmodel.will_ring(self.alarms, now)
            self.today.set_alarm(alarm_line(rings, now, timefmt.clock))

        # -- Days: the Journal's pages on Today -----------------------------------------

        def refresh_days(self) -> None:
            pages = self.store.pages_newest(DAYS_MAX)
            shown = self.journal.page  # as it is now, saved or not
            pages = [shown if p.number == shown.number else p for p in pages]
            if all(p.number != shown.number for p in pages):
                pages.append(shown)
            rows = day_rows([(p.number, p.created) for p in pages], self._date.isoformat())
            self.today.set_days(rows, {p.number: p.strokes for p in pages}, shown.number)

        def page_shown(self, number: int) -> None:
            if number in self.today.day_rows:
                self.today.select_day(number)
            else:
                self.refresh_days()

        def page_saved(self, page) -> None:
            if page.number in self.today.day_rows:
                self.today.set_day_ink(page.number, page.strokes)
            else:
                self.refresh_days()

        # -- the hinge ---------------------------------------------------------------------

        def clip_event(self, source: str, label: str, text: str) -> None:
            """A clip tapped on the Agenda: into the hinge, or out of it when it is there."""
            if self.hinge.take_source(source) is None:
                self.hinge.add_event(source, label, text)
            self.journal.refresh_hinge()
            self.show_in_hinge()

        def clip_ink(self, source: str, label: str, clip) -> None:
            """A task's or a pin's clip tapped: its ink into the hinge, or out of it."""
            if self.hinge.take_source(source) is None:
                self.hinge.add_ink(source, label, clip.strokes)
            self.journal.refresh_hinge()
            self.show_in_hinge()

        def show_in_hinge(self) -> None:
            """Today's clip buttons show what the hinge holds."""
            self.today.set_in_hinge({i.source for i in self.hinge.items()})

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
