"""The drawers' contents: the app menu (pulled up from the bottom edge) and the shade (pulled
down from the top edge). duo-wc moves the drawers with the finger (crate::drawer); these are
plain widgets the shell fills and listens to (app.py), Night, Folio's type.
"""

from collections.abc import Callable
from dataclasses import dataclass

from gi.repository import Gio, GLib, Gtk, Pango

from . import tokens
from .appmenu import AppEntry, matches

PAD = tokens.px(20)


@dataclass(frozen=True)
class Note:
    id: int
    app: str  # "Messages · Mira": the app and who or what
    summary: str
    body: str
    time: str = ""  # "now", "09:12"
    actions: tuple = ()  # ((key, label), ...) the notification's own buttons


def _image(icon: str | None, size: int) -> Gtk.Image:
    image = Gtk.Image()
    if icon:
        try:
            image.set_from_gicon(Gio.Icon.new_for_string(icon))
        except Exception:  # an icon string Gio cannot read: the generic one
            image.set_from_icon_name("application-x-executable")
    else:
        image.set_from_icon_name("application-x-executable")
    image.set_pixel_size(size)
    return image


def _handle() -> Gtk.Widget:
    bar = Gtk.Box(halign=Gtk.Align.CENTER)
    bar.add_css_class("folio-handle")
    bar.set_size_request(tokens.px(56), tokens.px(5))
    return bar


class AppMenuView(Gtk.Box):
    """Every app in a grid; a tap reports the app (on_launch)."""

    def __init__(self):
        super().__init__(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(12))
        self.add_css_class("folio-drawer")
        self.set_margin_top(tokens.BAR_HEIGHT)
        self.on_launch: Callable[[str], None] = lambda _app_id: None
        self.buttons: dict[str, Gtk.Button] = {}
        self._key: tuple = ()
        self.handle = _handle()
        self.append(self.handle)
        self.title = title = Gtk.Label(label="Apps", xalign=0)
        title.add_css_class("folio-drawer-title")
        title.set_margin_start(PAD)
        self.append(title)
        # Over stacked panels the lower menu continues the upper one's list (set_spread).
        self._above: AppMenuView | None = None
        # Search: the grid narrows as a name is typed (appmenu.matches).
        self.search = Gtk.SearchEntry(placeholder_text="Search apps")
        self.search.add_css_class("folio-search")
        self.search.set_search_delay(60)
        self.search.set_margin_start(PAD)
        self.search.set_margin_end(PAD)
        self.search.connect("search-changed", lambda _e: self.grid.invalidate_filter())
        self.append(self.search)
        self.grid = Gtk.FlowBox(homogeneous=True, selection_mode=Gtk.SelectionMode.NONE)
        self.grid.set_filter_func(self._keep)
        self.grid.set_min_children_per_line(3)
        self.grid.set_max_children_per_line(4)
        self.grid.set_row_spacing(tokens.px(8))
        self.grid.set_margin_start(PAD - 8)
        self.grid.set_margin_end(PAD - 8)
        self.scroll = scroll = Gtk.ScrolledWindow(vexpand=True)
        scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        scroll.set_child(self.grid)
        self.append(scroll)
        self._syncing = False
        self._links: list = []
        # At the top of the list a drag down inside closes the menu (duo-wc); further down
        # it scrolls. Reported on each change of that answer.
        self.on_closable: Callable[[bool], None] = lambda _closable: None
        self._at_top = None
        scroll.get_vadjustment().connect("value-changed", self._scrolled)

    def _scrolled(self, adj) -> None:
        # Spread over two panels the list's top is the upper part's (set_spread).
        lead = (self._above.scroll if self._above else self.scroll).get_vadjustment()
        at_top = lead.get_value() <= lead.get_lower() + 1
        if at_top != self._at_top:
            self._at_top = at_top
            self.on_closable(at_top)

    def _keep(self, child) -> bool:
        entry = getattr(child.get_child(), "_entry", None)
        search = (self._above or self).search
        return entry is None or matches(entry, search.get_text())

    def set_spread(self, above: "AppMenuView | None") -> None:
        """Stacked panels: this menu is the lower part of one menu over both panels. It has the
        same list as `above` and shows what comes after `above`'s view; the two scroll as one
        (a scroll on either moves both), `above`'s title and search are the menu's, and that
        search narrows this list too. None: a whole menu of its own."""
        if above is self._above:
            return
        for widget, handler in self._links:
            widget.disconnect(handler)
        self._links = []
        self._above = above
        self.handle.set_visible(above is None)
        self.title.set_visible(above is None)
        self.search.set_visible(above is None)
        if above is not None:
            mine, theirs = self.scroll.get_vadjustment(), above.scroll.get_vadjustment()
            self._links = [
                (above.search, above.search.connect("search-changed", self._refilter)),
                (theirs, theirs.connect("value-changed", lambda _a: self._follow_above())),
                (theirs, theirs.connect("changed", lambda _a: self._follow_above())),
                (mine, mine.connect("changed", lambda _a: self._follow_above())),
                (mine, mine.connect("value-changed", lambda _a: self._lead_above())),
            ]
            self._follow_above()
        self.grid.invalidate_filter()

    @property
    def lower_part(self) -> bool:
        """Whether this menu is the lower part of one spread over stacked panels."""
        return self._above is not None

    def to_start(self) -> None:
        """The menu opens at the top of its list (spread: the lower part right after the upper
        part's view; again once GTK has laid the list out)."""
        if self._above is None:
            self.scroll.get_vadjustment().set_value(0)
        else:
            self._follow_above()
            GLib.idle_add(lambda: self._follow_above() and False)

    def _refilter(self, _entry=None) -> None:
        self.grid.invalidate_filter()

    def _follow_above(self) -> None:
        """The upper part moved (or a size changed): this part starts where its view ends."""
        if self._above is None or self._syncing:
            return
        theirs, mine = self._above.scroll.get_vadjustment(), self.scroll.get_vadjustment()
        self._syncing = True
        try:
            mine.set_value(theirs.get_value() + theirs.get_page_size())
            # At the end of the list this part stops: the upper one goes no further either.
            if mine.get_value() < theirs.get_value() + theirs.get_page_size() - 1:
                theirs.set_value(mine.get_value() - theirs.get_page_size())
        finally:
            self._syncing = False

    def _lead_above(self) -> None:
        """This part was scrolled: the upper part moves with it."""
        if self._above is None or self._syncing:
            return
        theirs, mine = self._above.scroll.get_vadjustment(), self.scroll.get_vadjustment()
        self._syncing = True
        try:
            theirs.set_value(mine.get_value() - theirs.get_page_size())
            mine.set_value(theirs.get_value() + theirs.get_page_size())
        finally:
            self._syncing = False

    def clear_search(self) -> None:
        self.search.set_text("")
        self.grid.invalidate_filter()

    def set_entries(self, entries: list[AppEntry]) -> None:
        key = tuple(entries)
        if key == self._key:
            return  # the same apps: keep the grid (no rebuild while it is pulled)
        self._key = key
        while (child := self.grid.get_first_child()) is not None:
            self.grid.remove(child)
        self.buttons = {}
        for entry in entries:
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(6))
            box.append(_image(entry.icon, tokens.px(44)))
            label = Gtk.Label(label=entry.name, justify=Gtk.Justification.CENTER)
            label.set_wrap(True)
            label.set_lines(2)
            label.set_ellipsize(Pango.EllipsizeMode.END)
            label.set_max_width_chars(10)
            label.add_css_class("folio-app-label")
            box.append(label)
            button = Gtk.Button(child=box)
            button.add_css_class("folio-app")
            button.set_has_frame(False)
            button.connect("clicked", lambda _b, app_id=entry.id: self.on_launch(app_id))
            button._entry = entry
            self.buttons[entry.id] = button
            self.grid.append(button)


class ShadeView(Gtk.Box):
    """The shade (mockup board 9). Two faces: "notes" (the first pull: the time and date line, a
    row of round quick icons, the notifications with their actions, what plays) and "settings"
    (the second pull: brightness and every setting as a tile with what it is set to). With both
    panels lit one panel shows each; on one panel the notes face says "pull again for every
    setting" and a second pull turns it to settings."""

    def __init__(self):
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.add_css_class("folio-drawer")
        self.add_css_class("folio-shade")
        self.on_tile: Callable[[str], None] = lambda _key: None
        self.on_note_open: Callable[[int], None] = lambda _nid: None
        self.on_note_dismiss: Callable[[int], None] = lambda _nid: None
        self.on_note_action: Callable[[int, str], None] = lambda _nid, _key: None
        self.on_clear: Callable[[], None] = lambda: None
        self.on_close: Callable[[], None] = lambda: None
        self.on_settings: Callable[[], None] = lambda: None
        self.on_brightness: Callable[[int], None] = lambda _value: None
        self.on_auto_brightness: Callable[[bool], None] = lambda _on: None
        self.on_player_toggle: Callable[[], None] = lambda: None
        self.on_closable: Callable[[bool], None] = lambda _closable: None
        self.quick_buttons: dict[str, Gtk.Button] = {}
        self.setting_buttons: dict[str, Gtk.Button] = {}
        self.note_rows: dict[int, tuple] = {}
        self._quiet = False

        # The header: the time (on one panel only), the date line or the gear.
        head = Gtk.Box(spacing=tokens.px(12))
        head.set_margin_start(PAD)
        head.set_margin_end(PAD)
        head.set_margin_top(tokens.px(22))
        self.time = Gtk.Label(xalign=0)
        self.time.add_css_class("folio-shade-time")
        head.append(self.time)
        head.append(Gtk.Box(hexpand=True))
        self.date_line = Gtk.Label(xalign=1, valign=Gtk.Align.CENTER)
        self.date_line.add_css_class("folio-shade-date")
        head.append(self.date_line)
        self.gear = Gtk.Button.new_from_icon_name("emblem-system-symbolic")
        self.gear.add_css_class("folio-round")
        self.gear.set_valign(Gtk.Align.CENTER)
        self.gear.update_property([Gtk.AccessibleProperty.LABEL], ["Settings"])
        self.gear.connect("clicked", lambda _b: self.on_settings())
        head.append(self.gear)
        self.append(head)

        self.stack = Gtk.Stack(vexpand=True)
        self.stack.set_transition_type(Gtk.StackTransitionType.NONE)
        self.stack.add_named(self._notes_face(), "notes")
        self.stack.add_named(self._settings_face(), "settings")
        self.append(self.stack)
        self.set_face("notes")
        self.set_notes([])
        self.set_player(None)

    # -- the two faces ------------------------------------------------------------

    def _notes_face(self) -> Gtk.Widget:
        face = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(16))
        face.set_margin_top(tokens.px(18))
        self.quick = Gtk.Box(spacing=tokens.px(10), halign=Gtk.Align.FILL, homogeneous=True)
        self.quick.set_margin_start(PAD)
        self.quick.set_margin_end(PAD)
        face.append(self.quick)

        head = Gtk.Box()
        head.set_margin_start(PAD)
        head.set_margin_end(PAD)
        heading = Gtk.Label(label="NOTIFICATIONS", xalign=0, hexpand=True)
        heading.add_css_class("folio-drawer-heading")
        head.append(heading)
        self.clear_button = Gtk.Button(label="Clear all")
        self.clear_button.add_css_class("folio-pill-outline")
        self.clear_button.connect("clicked", lambda _b: self.on_clear())
        head.append(self.clear_button)
        face.append(head)

        self.notes = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(10))
        self.notes.set_margin_start(PAD - 4)
        self.notes.set_margin_end(PAD - 4)
        self.media = Gtk.Box(spacing=tokens.px(12))
        self.media.add_css_class("folio-card")
        self.media.set_margin_start(PAD - 4)
        self.media.set_margin_end(PAD - 4)
        art = Gtk.Box()
        art.add_css_class("folio-art")
        art.set_size_request(tokens.px(46), tokens.px(46))
        self.media.append(art)
        info = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True, valign=Gtk.Align.CENTER)
        info.set_spacing(tokens.px(6))
        self.media_title = Gtk.Label(xalign=0)
        self.media_title.set_ellipsize(Pango.EllipsizeMode.END)
        self.media_title.add_css_class("folio-note-summary")
        info.append(self.media_title)
        self.media_bar = Gtk.ProgressBar()
        self.media_bar.add_css_class("folio-media-bar")
        info.append(self.media_bar)
        self.media.append(info)
        self.media_button = Gtk.Button.new_from_icon_name("media-playback-pause-symbolic")
        self.media_button.add_css_class("folio-round-small")
        self.media_button.set_valign(Gtk.Align.CENTER)
        self.media_button.connect("clicked", lambda _b: self.on_player_toggle())
        self.media.append(self.media_button)

        body = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(10))
        body.append(self.notes)
        body.append(self.media)
        self.notes_scroll = Gtk.ScrolledWindow(vexpand=True)
        self.notes_scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        self.notes_scroll.set_child(body)
        self.notes_scroll.get_vadjustment().connect("changed", lambda _a: self._report())
        self.notes_scroll.get_vadjustment().connect("value-changed", lambda _a: self._report())
        # Empty space below the cards closes the shade when tapped.
        tap = Gtk.GestureClick()
        tap.connect("released", self._released_below)
        self.notes_scroll.add_controller(tap)
        face.append(self.notes_scroll)

        self.footer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, halign=Gtk.Align.CENTER)
        self.footer.set_margin_bottom(tokens.px(14))
        hint = Gtk.Label(label="pull again for every setting")
        hint.add_css_class("folio-dim-small")
        self.footer.append(hint)
        chevron = Gtk.Image.new_from_icon_name("pan-down-symbolic")
        chevron.add_css_class("folio-dim")
        self.footer.append(chevron)
        face.append(self.footer)
        return face

    def _settings_face(self) -> Gtk.Widget:
        face = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(12))
        face.set_margin_top(tokens.px(18))
        face.set_margin_start(PAD - 4)
        face.set_margin_end(PAD - 4)
        self.brightness_row = Gtk.Box(spacing=tokens.px(10))
        self.brightness_row.add_css_class("folio-brightness")
        icon = Gtk.Image.new_from_icon_name("display-brightness-symbolic")
        icon.set_pixel_size(tokens.px(18))
        self.brightness_row.append(icon)
        label = Gtk.Label(label="Brightness")
        self.brightness_row.append(label)
        self.brightness = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 1, 100, 1)
        self.brightness.set_hexpand(True)
        self.brightness.set_draw_value(False)
        self.brightness.update_property([Gtk.AccessibleProperty.LABEL], ["Brightness"])
        self.brightness.connect("value-changed", self._brightness_changed)
        self.brightness_row.append(self.brightness)
        self.auto = Gtk.ToggleButton(label="auto")
        self.auto.add_css_class("folio-pill-outline")
        self.auto.connect("toggled", self._auto_toggled)
        self.brightness_row.append(self.auto)
        face.append(self.brightness_row)
        self.settings = Gtk.Grid(column_homogeneous=True)
        self.settings.set_column_spacing(tokens.px(10))
        self.settings.set_row_spacing(tokens.px(10))
        self._columns = 2
        # A panel too low for every tile scrolls them rather than cutting the last row off.
        tiles = Gtk.ScrolledWindow(propagate_natural_height=True, has_frame=False)
        tiles.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        tiles.set_child(self.settings)
        face.append(tiles)
        rest = Gtk.Box(vexpand=True)
        tap = Gtk.GestureClick()
        tap.connect("released", lambda *_a: self.on_close())
        rest.add_controller(tap)
        face.append(rest)
        return face

    # -- filling ------------------------------------------------------------------

    @property
    def face(self) -> str:
        return self.stack.get_visible_child_name() or "notes"

    def set_face(self, face: str) -> None:
        self.stack.set_visible_child_name(face)
        self.date_line.set_visible(face == "notes")
        self.gear.set_visible(face == "settings")
        self._report()

    def set_single(self, single: bool) -> None:
        """One panel lit: the notes face offers the second pull and keeps the quick icons. Two:
        the other panel shows every setting, so the icons would only repeat them."""
        self.footer.set_visible(single)
        self.quick.set_visible(single)

    def set_header(self, time_text: str, date_line: str, show_time: bool) -> None:
        self.time.set_text(time_text)
        self.time.set_visible(show_time)
        self.date_line.set_text(date_line)

    def set_quick(self, tiles: list) -> None:
        while (child := self.quick.get_first_child()) is not None:
            self.quick.remove(child)
        self.quick_buttons = {}
        for tile in tiles:
            button = Gtk.Button.new_from_icon_name(tile.icon)
            button.add_css_class("folio-quick")
            if tile.on:
                button.add_css_class("accent" if tile.accent else "on")
            button.set_sensitive(tile.available)
            button.update_property([Gtk.AccessibleProperty.LABEL], [tile.label])
            button.connect("clicked", lambda _b, key=tile.key: self.on_tile(key))
            self.quick_buttons[tile.key] = button
            self.quick.append(button)

    def set_settings(self, tiles: list) -> None:
        while (child := self.settings.get_first_child()) is not None:
            self.settings.remove(child)
        self.setting_buttons = {}
        for i, tile in enumerate(tiles):
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(2))
            title = Gtk.Label(label=tile.title, xalign=0)
            title.add_css_class("folio-setting-title")
            sub = Gtk.Label(label=tile.subtitle, xalign=0)
            sub.set_ellipsize(Pango.EllipsizeMode.END)
            sub.add_css_class("folio-setting-sub")
            box.append(title)
            box.append(sub)
            button = Gtk.Button(child=box)
            button.add_css_class("folio-setting")
            if tile.on:
                button.add_css_class("accent" if tile.accent else "on")
            button.set_sensitive(tile.available)
            button.connect("clicked", lambda _b, key=tile.key: self.on_tile(key))
            self.setting_buttons[tile.key] = button
            self.settings.attach(button, i % self._columns, i // self._columns, 1, 1)

    def set_columns(self, columns: int) -> None:
        """How many setting tiles go across (shademodel.tile_columns): laid out again now."""
        columns = max(1, columns)
        if columns == self._columns:
            return
        self._columns = columns
        buttons = list(self.setting_buttons.values())
        for button in buttons:
            self.settings.remove(button)
        for i, button in enumerate(buttons):
            self.settings.attach(button, i % columns, i // columns, 1, 1)

    def set_brightness(self, percent: int | None, auto: bool | None) -> None:
        self._quiet = True
        try:
            self.brightness_row.set_visible(percent is not None)
            if percent is not None:
                self.brightness.set_value(percent)
            self.auto.set_visible(auto is not None)
            self.auto.set_active(bool(auto))
        finally:
            self._quiet = False

    def set_notes(self, notes: list[Note]) -> None:
        while (child := self.notes.get_first_child()) is not None:
            self.notes.remove(child)
        self.note_rows = {}
        self.clear_button.set_visible(bool(notes))
        if not notes:
            empty = Gtk.Label(label="No notifications", xalign=0)
            empty.add_css_class("folio-dim")
            empty.set_margin_start(4)
            self.notes.append(empty)
            return
        for note in notes:
            card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(6))
            card.add_css_class("folio-card")
            top = Gtk.Box(spacing=tokens.px(6))
            app = Gtk.Label(label=note.app, xalign=0, hexpand=True)
            app.set_ellipsize(Pango.EllipsizeMode.END)
            app.add_css_class("folio-note-app")
            top.append(app)
            when = Gtk.Label(label=note.time)
            when.add_css_class("folio-dim-small")
            top.append(when)
            dismiss = Gtk.Button.new_from_icon_name("window-close-symbolic")
            dismiss.add_css_class("folio-dismiss")
            dismiss.update_property([Gtk.AccessibleProperty.LABEL], ["Dismiss"])
            dismiss.connect("clicked", lambda _b, nid=note.id: self.on_note_dismiss(nid))
            top.append(dismiss)
            card.append(top)
            text = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(2))
            summary = Gtk.Label(label=note.summary, xalign=0)
            summary.set_ellipsize(Pango.EllipsizeMode.END)
            summary.add_css_class("folio-note-summary")
            text.append(summary)
            if note.body:
                body = Gtk.Label(label=note.body, xalign=0)
                body.set_ellipsize(Pango.EllipsizeMode.END)
                body.add_css_class("folio-dim")
                text.append(body)
            open_button = Gtk.Button(child=text)
            open_button.add_css_class("folio-plain")
            open_button.connect("clicked", lambda _b, nid=note.id: self.on_note_open(nid))
            card.append(open_button)
            actions = {}
            if note.actions:
                row = Gtk.Box(spacing=tokens.px(8))
                for key, label in note.actions[:3]:
                    button = Gtk.Button(label=label)
                    button.add_css_class("folio-action")
                    button.connect(
                        "clicked", lambda _b, nid=note.id, k=key: self.on_note_action(nid, k)
                    )
                    actions[key] = button
                    row.append(button)
                card.append(row)
            self.note_rows[note.id] = (open_button, dismiss, actions)
            self.notes.append(card)

    def set_player(self, info) -> None:
        self.media.set_visible(info is not None)
        if info is None:
            return
        self.media_title.set_text(info.title)
        self.media_bar.set_fraction(
            min(1.0, info.position_s / info.length_s) if info.length_s else 0.0
        )
        self.media_button.set_icon_name(
            "media-playback-pause-symbolic" if info.playing else "media-playback-start-symbolic"
        )

    # -- reporting ----------------------------------------------------------------

    def closable(self) -> bool:
        """Whether a drag up inside may close the shade: not while the notes can scroll on."""
        if self.face != "notes":
            return True
        adj = self.notes_scroll.get_vadjustment()
        return adj.get_value() >= adj.get_upper() - adj.get_page_size() - 1

    def _report(self) -> None:
        if hasattr(self, "notes_scroll"):
            self.on_closable(self.closable())

    def _released_below(self, gesture, _n, _x, y) -> None:
        # Below the last card: close (a tap on a card is the card's).
        body = self.notes_scroll.get_child()
        if (
            body is not None
            and y > body.get_height() - self.notes_scroll.get_vadjustment().get_value()
        ):
            self.on_close()

    def _brightness_changed(self, scale) -> None:
        if not self._quiet:
            self.on_brightness(int(scale.get_value()))

    def _auto_toggled(self, button) -> None:
        if not self._quiet:
            self.on_auto_brightness(button.get_active())


class PowerMenuView(Gtk.Box):
    """The power key held (duo-wc's power_menu): Power off, Restart, Lock, as large round
    buttons on a dimmed panel; a tap beside them goes back (on_action("cancel"))."""

    ACTIONS = (
        ("poweroff", "system-shutdown-symbolic", "Power off"),
        ("reboot", "system-reboot-symbolic", "Restart"),
        ("lock", "system-lock-screen-symbolic", "Lock"),
    )

    def __init__(self):
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.add_css_class("folio-power")
        self.on_action: Callable[[str], None] = lambda _key: None
        self.buttons: dict[str, Gtk.Button] = {}
        outside = Gtk.GestureClick()
        outside.connect("released", self._released)
        self.add_controller(outside)
        column = Gtk.Box(
            orientation=Gtk.Orientation.VERTICAL,
            spacing=tokens.px(18),
            halign=Gtk.Align.CENTER,
            valign=Gtk.Align.CENTER,
            vexpand=True,
        )
        self.card = column
        for key, icon, label in self.ACTIONS:
            row = Gtk.Box(spacing=tokens.px(16))
            image = Gtk.Image.new_from_icon_name(icon)
            image.set_pixel_size(tokens.px(26))
            round_ = Gtk.Box(halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER)
            round_.add_css_class("folio-power-round")
            round_.append(image)
            row.append(round_)
            text = Gtk.Label(label=label, xalign=0)
            text.add_css_class("folio-power-label")
            row.append(text)
            button = Gtk.Button(child=row)
            button.add_css_class("folio-power-item")
            if key == "poweroff":
                button.add_css_class("danger")
            button.connect("clicked", lambda _b, k=key: self.on_action(k))
            self.buttons[key] = button
            column.append(button)
        self.append(column)

    def cancel(self) -> None:
        self.on_action("cancel")

    def _released(self, gesture, _n, x, y) -> None:
        # Outside the buttons: back to what was there.
        picked = self.pick(x, y, Gtk.PickFlags.DEFAULT)
        while picked is not None and picked is not self:
            if picked in self.buttons.values():
                return
            picked = picked.get_parent()
        self.cancel()
