"""The status bar: one view per panel, by role.

The left panel's bar carries the clock and the status icons (Wi-Fi, battery); the right panel's
bar a pill naming what is in front (a dropdown of window actions, or of home's items) and the
notification glyphs. `set_content` shows what the content rules (barmodel) say; the owner feeds
the clock and status with `set_status` and assigns the callbacks.

A plain widget (no layer-shell code), so a container can render it. The pill is drawn small but
its tap target is a full 44 px.
"""

from collections.abc import Callable

from gi.repository import Gtk

from . import (
    tokens,
)
from .appinfo import desktop_app_info
from .barmodel import BarContent, battery_icon_name

PAD = tokens.px(16)


def _icon(name: str, size: int = 18) -> Gtk.Image:
    image = Gtk.Image.new_from_icon_name(name)
    image.set_pixel_size(size)
    return image


def _glyph_image(icon: str) -> Gtk.Image:
    if icon.startswith("desktop:"):
        info = desktop_app_info(icon[len("desktop:") :] + ".desktop")
        gicon = info.get_icon() if info is not None else None
        if gicon is not None:
            image = Gtk.Image.new_from_gicon(gicon)
            image.set_pixel_size(20)
            return image
        icon = ""
    if icon.startswith("/"):
        image = Gtk.Image.new_from_file(icon)
        image.set_pixel_size(20)
        return image
    return _icon(icon or "mail-unread-symbolic", 20)


class BarView(Gtk.Box):
    def __init__(self, left: bool):
        super().__init__(spacing=10)
        self.left = left
        self.add_css_class("folio-bar")
        self.add_css_class("folio-bar-left" if left else "folio-bar-right")
        self.set_size_request(-1, tokens.BAR_HEIGHT)
        self.set_margin_start(0)
        self.on_pill_action: Callable[[str], None] = lambda _action: None
        self.on_glyph_tap: Callable[[str], None] = lambda _key: None
        self.pill_items: list[tuple[str, Gtk.Button]] = []
        self.glyph_buttons: list[tuple[str, Gtk.Button]] = []

        # Left role: clock and status.
        self.status_box = Gtk.Box(spacing=10, valign=Gtk.Align.CENTER)
        self.status_box.set_margin_start(PAD)
        self.clock = Gtk.Label(label="")
        self.wifi = Gtk.Image()
        self.battery = Gtk.Image()
        self.battery_label = Gtk.Label(label="")
        self.battery_label.add_css_class("folio-bar-dim")
        # The mobile network (only with a SIM): the signal, the operator; a tap brings back the
        # SIM PIN dialog when the SIM is locked, else it is the shell's to say (on_mobile_tap).
        self.on_mobile_tap: Callable[[], None] = lambda: None
        self.mobile_icon = Gtk.Image()
        self.mobile_button = Gtk.Button()
        self.mobile_button.add_css_class("flat")
        self.mobile_button.set_child(self.mobile_icon)
        self.mobile_button.set_visible(False)
        self.mobile_button.connect("clicked", lambda _b: self.on_mobile_tap())
        self.operator = Gtk.Label(label="")
        self.operator.add_css_class("folio-bar-dim")
        self.operator.set_visible(False)
        for w in (
            self.clock,
            self.wifi,
            self.mobile_button,
            self.operator,
            self.battery,
            self.battery_label,
        ):
            self.status_box.append(w)
        self.append(self.status_box)

        # Right role: the pill, then the glyphs.
        self.pill = Gtk.MenuButton()
        self.pill.add_css_class("folio-pill-button")
        self.pill.set_has_frame(False)
        self.pill.set_margin_start(PAD - 4)
        self.pill.set_valign(Gtk.Align.CENTER)
        self.pill_label = Gtk.Label(label="Today")
        inner = Gtk.Box(spacing=4)
        inner.add_css_class("folio-pill")
        inner.append(self.pill_label)
        inner.append(_icon("pan-down-symbolic", 12))
        self.pill.set_child(inner)
        self.pill.update_property([Gtk.AccessibleProperty.LABEL], ["Menu of what is in front"])
        self.popover = Gtk.Popover()
        self.popover.add_css_class("folio-menu")
        self.menu = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.popover.set_child(self.menu)
        self.pill.set_popover(self.popover)
        self.append(self.pill)
        self.append(Gtk.Box(hexpand=True))
        self.glyphs = Gtk.Box(spacing=0, valign=Gtk.Align.CENTER)
        self.glyphs.set_margin_end(PAD - 8)
        self.more = Gtk.Label(label="")
        self.more.add_css_class("folio-more")
        self.append(self.glyphs)
        self.set_content(BarContent(left, left, None if left else "Today", (), (), 0))

    # -- content ------------------------------------------------------------------

    # -- the colour of the app under it -------------------------------------------

    def _tint_css(self) -> Gtk.CssProvider:
        """This bar's own stylesheet (above Folio's), by its widget name."""
        if getattr(self, "_tint_provider", None) is None:
            self._tint_provider = Gtk.CssProvider()
            self.set_name("folio-bar-%x" % id(self))
            display = self.get_display()
            Gtk.StyleContext.add_provider_for_display(
                display, self._tint_provider, Gtk.STYLE_PROVIDER_PRIORITY_USER
            )
            self.tint = None
        return self._tint_provider

    def tint_foreground(self) -> str | None:
        """The text colour on the tint: dark on a light app, light on a dark one."""
        if getattr(self, "tint", None) is None:
            return None
        r, g, b = self.tint
        light = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255 > 0.55
        return tokens.INK if light else "#FFFFFF"

    def set_tint(self, rgb) -> None:
        """An app is open under the bar: take its colour (duo-wc samples the app's top, the
        top_colour event); None: no app there, the panel's own colours again."""
        provider = self._tint_css()
        self.tint = tuple(rgb) if rgb is not None else None
        if self.tint is None:
            provider.load_from_data(b"")
            return
        fg = self.tint_foreground()
        css = (
            "#%(n)s { background-color: rgb(%(r)d, %(g)d, %(b)d); color: %(fg)s; }\n"
            "#%(n)s label, #%(n)s image { color: %(fg)s; }\n"
        ) % {
            "n": self.get_name(),
            "r": self.tint[0],
            "g": self.tint[1],
            "b": self.tint[2],
            "fg": fg,
        }
        provider.load_from_data(css.encode())

    def set_paper(self, paper: bool) -> None:
        """The Journal's panel (paper) or Today's (night): the bar takes its panel's colours."""
        self.left = paper
        self.add_css_class("folio-bar-left" if paper else "folio-bar-right")
        self.remove_css_class("folio-bar-right" if paper else "folio-bar-left")

    def set_status(
        self,
        clock: str,
        battery_percent: int | None,
        charging: bool,
        wifi_icon: str | None,
        mobile: dict | None = None,
    ) -> None:
        """`mobile`: duoshell.mobilemodel.bar()'s {"icon", "text", "locked"}, or None (no SIM)."""
        self.clock.set_text(clock)
        self.mobile_button.set_visible(mobile is not None)
        self.operator.set_visible(bool(mobile and mobile.get("text")))
        if mobile is not None:
            self.mobile_icon.set_from_icon_name(
                mobile.get("icon") or "network-cellular-offline-symbolic"
            )
            self.mobile_icon.set_pixel_size(18)
            self.operator.set_text(mobile.get("text") or "")
        self.wifi.set_visible(bool(wifi_icon))
        if wifi_icon:
            self.wifi.set_from_icon_name(wifi_icon)
            self.wifi.set_pixel_size(18)
        if battery_percent is None:
            self.battery.set_visible(False)
            self.battery_label.set_text("")
        else:
            self.battery.set_visible(True)
            self.battery.set_from_icon_name(battery_icon_name(battery_percent, charging))
            self.battery.set_pixel_size(18)
            self.battery_label.set_text("%d%%" % battery_percent)

    def set_content(self, content: BarContent) -> None:
        self.status_box.set_visible(content.clock or content.status)
        self.clock.set_visible(content.clock)
        self.pill.set_visible(content.pill_label is not None)
        if content.pill_label is not None:
            self.pill_label.set_text(content.pill_label)
        self._rebuild_menu(content)
        self._rebuild_glyphs(content)

    def _rebuild_menu(self, content: BarContent) -> None:
        self.pill_items = []
        child = self.menu.get_first_child()
        while child is not None:
            nxt = child.get_next_sibling()
            self.menu.remove(child)
            child = nxt
        for item in content.pill_items:
            button = Gtk.Button(label=item.label)
            button.add_css_class("folio-menu-item")
            button.set_focus_on_click(False)
            button.connect("clicked", lambda _b, a=item.action: self._pill_chosen(a))
            self.menu.append(button)
            self.pill_items.append((item.action, button))

    def _pill_chosen(self, action: str) -> None:
        self.popover.popdown()
        self.on_pill_action(action)

    def _rebuild_glyphs(self, content: BarContent) -> None:
        self.glyph_buttons = []
        child = self.glyphs.get_first_child()
        while child is not None:
            nxt = child.get_next_sibling()
            self.glyphs.remove(child)
            child = nxt
        for glyph in content.glyphs:
            button = Gtk.Button()
            button.add_css_class("folio-glyph")
            button.set_child(_glyph_image(glyph.icon))
            button.update_property(
                [Gtk.AccessibleProperty.LABEL], ["Notifications from %s" % glyph.name]
            )
            button.set_focus_on_click(False)
            button.connect("clicked", lambda _b, k=glyph.key: self.on_glyph_tap(k))
            self.glyphs.append(button)
            self.glyph_buttons.append((glyph.key, button))
        if content.more:
            self.more.set_text("+%d" % content.more)
            self.glyphs.append(self.more)

    def menu_labels(self) -> list[str]:
        """The pill menu's item labels (for tests)."""
        return [b.get_label() for _a, b in self.pill_items]
