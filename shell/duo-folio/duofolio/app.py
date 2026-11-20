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
from .barmodel import (
    Roles,
    content_roles,
    distinct_apps,
    front_window,
    handle_panels,
    layout_roles,
    role_content,
    windows_from_state,
)
from .barview import BarView
from .clips import ClipStore
from .compositor import WcLink, drawer_request, window_request
from .drawerviews import AppMenuView, Note, PowerMenuView, ShadeView
from .journalstore import JournalStore
from .journalview import JournalView
from .keyboard import FolioKeyboard
from .mpris import MprisWatcher
from .settings import SettingsStore, finger_writes
from .shademodel import Readings, quick_icons, setting_tiles, shade_face, tile_columns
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


class HandleWindow(LayerWindow):
    """The bottom handle: a short pill at the bottom centre of a panel with an app open, the cue
    for the swipe up (duo-wc carries the app). It never takes a touch (an empty input region):
    the edge swipe under it is duo-wc's."""

    def __init__(self, app, monitor):
        edges = (LayerShell.Edge.BOTTOM, LayerShell.Edge.LEFT, LayerShell.Edge.RIGHT)
        super().__init__(app, monitor, LayerShell.Layer.TOP, "duo-folio-handle", edges, 0)
        self.add_css_class("folio-handle-window")
        self.set_default_size(-1, tokens.px(16))
        pill = Gtk.Box(halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER)
        pill.add_css_class("folio-app-handle")
        pill.set_size_request(tokens.px(112), tokens.px(5))
        self.set_child(pill)
        self.connect("map", lambda *_a: self._no_input())

    def _no_input(self) -> None:
        import cairo

        surface = self.get_surface()
        if surface is not None:
            surface.set_input_region(cairo.Region())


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
        self.handle = None
        if drawers:
            self.handle = HandleWindow(shell.app, monitor)
            self.drawer_windows.append(self.handle)
            self.apps = AppMenuView()
            self.apps.on_launch = lambda app_id: shell.launch_from_menu(self.name, app_id)
            self.shade = ShadeView()
            self.shade.on_tile = lambda key: shell.shade_tile(self.name, key)
            self.shade.on_note_open = lambda nid: shell.note_open(self.name, nid)
            self.shade.on_note_dismiss = shell.note_dismiss
            self.shade.on_clear = shell.notes_clear
            self.shade.on_close = lambda: shell.close_drawer(self.name, "shade")
            self.shade.on_note_action = lambda nid, key: shell.note_action(self.name, nid, key)
            self.shade.on_settings = lambda: shell.open_settings_from_shade(self.name)
            self.shade.on_brightness = shell.set_brightness
            self.shade.on_auto_brightness = shell.set_auto_brightness
            self.shade.on_player_toggle = lambda: shell.mpris.play_pause()
            self.shade.on_closable = lambda ok: shell.drawer_closable(self.name, "shade", ok)
            self.apps.on_closable = lambda ok: shell.drawer_closable(self.name, "apps", ok)
            for view, namespace in ((self.apps, "duo-folio-apps"), (self.shade, "duo-folio-shade")):
                window = LayerWindow(
                    shell.app, monitor, LayerShell.Layer.OVERLAY, namespace, EVERY, -1
                )
                window.add_css_class("folio-drawer")  # Night behind the margins too
                if namespace == "duo-folio-apps":
                    # Its search takes the keyboard (the on-screen one) when tapped.
                    LayerShell.set_keyboard_mode(window, LayerShell.KeyboardMode.ON_DEMAND)
                window.set_child(view)
                self.drawer_windows.append(window)

    def present(self) -> None:
        self.window.present()
        for window in self.drawer_windows:
            if window is not self.handle:  # shown only with an app open (_sync_handles)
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
    from duoshell import mobilemodel, status, timefmt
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
                extra=(("view-dual-symbolic", "Open as notebook", self.open_notebook),),
            )
            self.today = TodayView(top_inset=tokens.BAR_HEIGHT)
            # Today scrolls if a panel is ever too short for it (a safety net: on its side it
            # also turns wide, _relayout).
            self.today_scroll = Gtk.ScrolledWindow()
            self.today_scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
            self.today_scroll.set_child(self.today)
            self._roles_now = None
            self._placed = False
            self.today.on_task_toggle = self.task_toggle
            self.today.on_task_open = self.task_open
            self.today.on_messages_tap = lambda: self.launch_desktop_id(MESSAGES_DESKTOP_ID)
            self.player = None
            self.mpris = MprisWatcher(self.player_changed)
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
            return layout_roles(
                [
                    (m.get_connector(), m.get_geometry().x, m.get_geometry().y)
                    for m in monitors
                    if m.get_connector()
                ]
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
            return FolioHome(self, monitor, child, drawers=name in (self.left, self.right))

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
                clock = GLib.DateTime.new_now_local().format(timefmt.hm()) or ""
                bar.view.set_status(
                    clock, percent, (charge or "").lower() == "charging", wifi_icon, mobile
                )
            waiting = distinct_apps(self.notifications.store.newest_first())
            bar.view.set_content(role_content(role, self.front(), waiting, self.finger_writes))

        def refresh(self):
            self._relayout(refresh=False)
            super().refresh()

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
            return False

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

        def player_changed(self, info) -> None:
            self.player = info
            self.today.set_player(info)
            for home in self._drawer_homes():
                home.shade.set_player(info)

        def on_event(self, message):
            super().on_event(message)
            if message.get("event") == "state" or isinstance(message.get("ok"), dict):
                self._watch_notebook()
                self._sync_handles()
                # Folio's keyboard (duofolio/keyboard.py): made once the panels are known.
                # (Not `keyboard`: the classic shell's keyboard helper is that.)
                if getattr(self, "folio_keys", None) is None:
                    self.folio_keys = FolioKeyboard(self)
                self.folio_keys.state_changed(self.wc_state)
            if message.get("event") == "power_menu":
                self.show_power_menu(message.get("output"))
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
            if message.get("event") != "drawer":
                return
            output, name, state = message.get("output"), message.get("name"), message.get("state")
            home = self.homes.get(output)
            if getattr(home, "shade", None) is None:
                return
            shades = getattr(self, "_shade_open", None)
            if shades is None:
                shades = self._shade_open = {}
            if name == "apps" and state == "opening":
                # Being pulled: up to date (unchanged apps keep their grid), no search left over.
                home.apps.clear_search()
                self._fill_apps()
                # From the start of the list (the upper part first: the lower one follows it).
                homes = self._drawer_homes()
                for h in sorted(homes, key=lambda h: h.apps.lower_part):
                    h.apps.to_start()
            elif name == "shade" and state == "opening":
                shades[output] = True
                self._fill_shade(home)
            elif name == "shade" and state == "again":
                home.shade.set_face("settings")  # the second pull: every setting
            elif name == "shade" and state == "closed":
                shades[output] = False
                # The shade went up on one panel (a tap, back): up on the other one too.
                for other, is_open in list(shades.items()):
                    if is_open and other != output:
                        shades[other] = False
                        self.close_drawer(other, "shade")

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

        def _sync_handles(self) -> None:
            """The bottom handle on each phone panel with an app open (barmodel.handle_panels)."""
            state = self.wc_state or {}
            layout = self._roles_now or self._layout()
            lit = set(state.get("lit") or [])
            both = {layout.first, layout.second} <= lit if lit else True
            lower = layout.second if layout.stacked and both else None
            shown = handle_panels(windows_from_state(state), (self.left, self.right), lower)
            for name, home in self.homes.items():
                handle = getattr(home, "handle", None)
                if handle is not None and handle.get_visible() != (name in shown):
                    if name in shown:
                        handle.present()
                    else:
                        handle.set_visible(False)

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

        # -- the power menu (the power key held: duo-wc's power_menu) -----------------

        def show_power_menu(self, output) -> None:
            self.close_power_menu()
            monitor = self.monitor_named(output) or self.monitor_named(self.right or self.left)
            if monitor is None:
                return
            window = LayerWindow(
                self.app, monitor, LayerShell.Layer.OVERLAY, "duo-folio-power", EVERY, -1
            )
            window.add_css_class("folio-power-window")
            view = PowerMenuView()
            view.on_action = self.power_action
            window.set_child(view)
            self._power_window = window
            window.present()
            log("power menu on", monitor.get_connector())

        def close_power_menu(self) -> None:
            window = getattr(self, "_power_window", None)
            self._power_window = None
            if window is not None:
                window.set_child(None)
                window.destroy()

        def power_action(self, key: str) -> None:
            from duoshell import system

            self.close_power_menu()
            log("power menu:", key)
            if key == "poweroff":
                self.journal.flush()
                system.helper("poweroff")
            elif key == "reboot":
                self.journal.flush()
                system.helper("reboot")
            elif key == "lock":
                self.lock_now("the power menu")

        def apps_changed(self):
            super().apps_changed()
            self._apps = None
            self._fill_apps()

        def _fill_apps(self) -> None:
            """Every panel's app menu. Over two stacked lit panels it is one menu over both
            (duo-wc brings it up over the lower panel, then the upper): the title, the search
            and the start of the list above, the list going on below, the two scrolling as one
            (AppMenuView.set_spread). Otherwise each panel's menu is a whole one."""
            entries = self._app_entries()
            lit = list((self.wc_state or {}).get("lit") or [])
            layout = self._roles_now or self._layout()
            upper, lower = self.homes.get(layout.first), self.homes.get(layout.second)
            spread = (
                layout.stacked
                and upper is not None
                and lower is not None
                and upper is not lower
                and getattr(upper, "apps", None) is not None
                and getattr(lower, "apps", None) is not None
                and layout.first in lit
                and layout.second in lit
            )
            for home in self._drawer_homes():
                if spread and home in (upper, lower):
                    home.apps.set_spread(upper.apps if home is lower else None)
                    home.apps.set_entries(entries)
                else:
                    home.apps.set_spread(None)
                    home.apps.set_entries(entries)

        def _app_entries(self):
            if getattr(self, "_apps", None) is None:

                def icon(info):
                    gicon = info.get_icon()
                    return gicon.to_string() if gicon is not None else None

                self._apps = menu_entries(Gio.AppInfo.get_all(), icon)
            return self._apps

        def _notes(self):
            now = time.time()
            notes = []
            for n in self.notifications.store.newest_first()[:8]:
                app = n.app_name or n.key()
                when = (
                    "now"
                    if now - n.at < 60
                    else GLib.DateTime.new_from_unix_local(int(n.at)).format(timefmt.hm()) or ""
                )
                lines = (n.body or "").splitlines()
                notes.append(
                    Note(
                        n.id,
                        "%s · %s" % (app, n.summary) if n.summary and lines else app,
                        lines[0] if lines else n.summary,
                        " ".join(lines[1:]),
                        when,
                        tuple((k, label) for k, label in n.actions if k != "default"),
                    )
                )
            return notes

        def _readings(self) -> Readings:
            from duoshell import system, torchmodel

            blocked = system.rfkill_blocked("wlan")
            torch = None
            try:
                led = torchmodel.find()
                state = torchmodel.read(led) if led else None
                torch = torchmodel.is_on(state) if state is not None else None
            except Exception:
                torch = None
            rotate = system.read_auto_rotate()
            return Readings(
                wifi=None if blocked is None else not blocked,
                wifi_name=(self.state.get("wifi") or {}).get("ssid") or "",
                bluetooth=bool(self.state.get("bluetooth")),
                dnd=bool(self.state.get("dnd")),
                airplane=bool(self.state.get("airplane")),
                torch=torch,
                rotate_auto=None if rotate is None else rotate != "off",
                finger_writes=self.finger_writes,
                mobile=self.state.get("mobile") or {},
            )

        def _fill_shade(self, home) -> None:
            from duoshell import system

            lit = list((self.wc_state or {}).get("lit") or [])
            layout = self._roles_now or self._layout()
            panels = [p for p in (layout.first, layout.second) if p]
            two = len(panels) == 2 and len(set(panels)) == 2 and all(p in lit for p in panels)
            # Both panels lit: the notes on one, every setting on the other (stacked: the
            # controls above), the time with the settings only (one clock). One panel: notes,
            # a second pull for more (shademodel.shade_face).
            face = shade_face(home.name, tuple(panels) if two else (home.name,), layout.stacked)
            now = GLib.DateTime.new_now_local()
            percent, _charge = self.state.get("battery") or (None, None)
            date_line = (now.format("%a %-d %b") or "") + (
                " · %d%%" % percent if percent is not None else ""
            )
            home.shade.set_header(
                now.format(timefmt.hm()) or "", date_line, (not two) or face == "settings"
            )
            readings = self._readings()
            home.shade.set_quick(quick_icons(readings))
            home.shade.set_settings(setting_tiles(readings))
            home.shade.set_brightness(system.backlight_percent(), system.read_auto_brightness())
            home.shade.set_notes(self._notes())
            home.shade.set_player(self.player)
            home.shade.set_single(not two)
            home.shade.set_face(face)
            home.shade.set_columns(tile_columns(*self._panel_size(home.name)))

        def _panel_size(self, connector: str) -> tuple[int, int]:
            """A panel's size as it is turned now (logical px; 0, 0 if unknown)."""
            for i in range(self.monitors.get_n_items()):
                monitor = self.monitors.get_item(i)
                if monitor.get_connector() == connector:
                    geometry = monitor.get_geometry()
                    return geometry.width, geometry.height
            return 0, 0

        def _refill_shades(self) -> None:
            for home in self._drawer_homes():
                if getattr(self, "_shade_open", {}).get(home.name):
                    face = home.shade.face
                    self._fill_shade(home)
                    home.shade.set_face(face)  # a tap keeps the face it was on

        def drawer_closable(self, output: str, name: str, closable: bool) -> None:
            seen = getattr(self, "_closable", None)
            if seen is None:
                seen = self._closable = {}
            if seen.get((output, name)) != closable:
                seen[(output, name)] = closable
                request, args = drawer_request(output, name, closable=closable)
                self.link.request(request, **args)

        def close_drawer(self, output: str, name: str) -> None:
            request, args = drawer_request(output, name, open=False)
            self.link.request(request, **args)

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

        def open_settings_from_shade(self, output: str) -> None:
            self.launch_desktop_id(SETTINGS_DESKTOP_ID)
            self.close_drawer(output, "shade")

        def set_brightness(self, value: int) -> None:
            from duoshell import system

            # At most a few writes a second while the finger moves (as the classic slider).
            self._brightness_value = value
            if getattr(self, "_brightness_timer", None) is None:

                def write():
                    self._brightness_timer = None
                    system.helper("brightness", int(self._brightness_value))
                    return False

                self._brightness_timer = GLib.timeout_add(120, write)

        def set_auto_brightness(self, on: bool) -> None:
            from duoshell import system

            system.helper("auto-brightness", "on" if on else "off")

        def shade_tile(self, output: str, key: str) -> None:
            from duoshell import system, torchmodel

            def again(*_a):
                self._refill_shades()
                return False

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
                GLib.timeout_add(600, again)
            elif key == "dnd" and getattr(self, "dnd", None) is not None and self.dnd.available:
                self.dnd.toggle()
                GLib.timeout_add(300, again)
            elif key == "airplane":
                on = not system.read_airplane()

                def done(_ok):
                    self.airplane_changed()
                    self.bluetooth.refresh()
                    again()

                system.helper("airplane", "on" if on else "off", done=done)
            elif key == "torch":
                led = torchmodel.find()
                state = torchmodel.read(led) if led else None
                if state is not None and state["writable"]:
                    torchmodel.write(led, torchmodel.level(state, not torchmodel.is_on(state)))
                again()
            elif key == "rotate":
                rot = system.read_auto_rotate()
                if rot is not None:
                    system.helper("auto-rotate", "on" if rot == "off" else "off", done=again)
            elif key == "data":
                mobile = self.state.get("mobile") or {}
                if mobile.get("state") == "locked":
                    self.close_drawer(output, "shade")
                    self.sim_prompt_check(output, force=True)
                elif mobile.get("present"):
                    system.helper(
                        "mobile-data", "off" if mobile.get("data") == "on" else "on", done=again
                    )
            elif key == "pen":
                self.pill_action("finger_writes")
                again()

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

        def note_action(self, output: str, nid: int, key: str) -> None:
            self.notifications.invoke(nid, key)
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
