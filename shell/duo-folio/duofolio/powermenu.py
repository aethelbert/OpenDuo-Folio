"""The power menu (the power key held: duo-wc's power_menu): Power off, Restart, Lock. The
shade, the dock and the app drawer are duo-wc's own (compositor/duo-wc/src/shadestate.rs,
dockstate.rs).
"""

from collections.abc import Callable

from gi.repository import Gtk

from . import tokens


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
