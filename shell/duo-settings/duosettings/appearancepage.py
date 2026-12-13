"""Settings > Appearance: the theme (colourprefs.py: written for duo-wc and Folio, which follow
at once), dark or light or by the time of day for everything (appearance.py has what follows the
choice; duo-appearance applies it), and colours of one's own in place of the theme's."""

import time

from gi.repository import Adw, Gdk, Gio, Gtk

from . import appearance as ap
from . import colourprefs as cp
from .main import Page, _, combo_row, run_async, select_quietly
from .themepreview import ThemePreview

STYLES = ["dark", "light", "auto"]
LIGHT_FROM = [h * 60 for h in range(5, 12)]  # 05:00 .. 11:00
DARK_FROM = [h * 60 for h in range(16, 24)]  # 16:00 .. 23:00
TOOL = "duo-appearance"


def nearest(options, value):
    return min(range(len(options)), key=lambda i: abs(options[i] - value))


def now_minutes():
    t = time.localtime()
    return t.tm_hour * 60 + t.tm_min


class AppearancePage(Page):
    icon = "preferences-desktop-appearance-symbolic"
    title = _("Appearance")

    def build(self):
        g = self.group(
            _("Style"),
            _(
                "For everything: the taskbar, the notifications, the Journal's paper and every "
                "app. GNOME apps and Flatpaks follow at once, KDE apps such as Angelfish at once "
                "or when they start again, Android apps while Android runs (or at its next start)."
            ),
        )
        self.style = combo_row(
            _("Style"),
            [_("Dark"), _("Light"), _("Automatic")],
            on_select=lambda i: self.changed(),
            subtitle=_("Automatic: light by day, dark in the evening"),
        )
        g.add(self.style)
        self.light = combo_row(
            _("Light from"), [ap.hhmm(m) for m in LIGHT_FROM], on_select=lambda i: self.changed()
        )
        self.dark = combo_row(
            _("Dark from"), [ap.hhmm(m) for m in DARK_FROM], on_select=lambda i: self.changed()
        )
        g.add(self.light)
        g.add(self.dark)
        self.build_themes()
        self.build_colours()
        # the notifications' Dark button and Automatic's timer change both while this is open
        self.applying = 0
        self.watches = []
        for path in (cp.PATH, ap.config_path()):
            watch = Gio.File.new_for_path(path).monitor_file(Gio.FileMonitorFlags.WATCH_MOVES)
            watch.connect("changed", self.written)
            self.watches.append(watch)

    def build_themes(self):
        g = self.group(
            _("Theme"),
            _(
                "The whole interface changes at once: its type, its corners, its colours and what "
                "its buttons are made of. Other apps take it when they start again."
            ),
        )
        grid = Gtk.FlowBox(
            selection_mode=Gtk.SelectionMode.NONE,
            homogeneous=True,
            min_children_per_line=2,
            max_children_per_line=3,
            column_spacing=10,
            row_spacing=10,
        )
        self.tiles, self.previews = {}, {}
        for name, theme in cp.THEMES.items():
            preview = ThemePreview(name, theme)
            title = Gtk.Label(label=_(theme.title), xalign=0)
            title.add_css_class("heading")
            about = Gtk.Label(label=_(theme.about), xalign=0, yalign=0, wrap=True)
            about.add_css_class("caption")
            about.add_css_class("dim-label")
            about.set_vexpand(True)
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
            for child in (preview, title, about):
                box.append(child)
            tile = Gtk.Button(child=box)
            tile.add_css_class("flat")
            tile.add_css_class("theme-tile")
            tile.set_focus_on_click(False)
            tile.connect("clicked", lambda _b, n=name: self.theme_chosen(n))
            grid.append(tile)
            tile.get_parent().set_focusable(False)  # the button is what one reaches
            self.tiles[name], self.previews[name] = tile, preview
        g.add(grid)

    def build_colours(self):
        g = self.group(
            _("Colours of your own"),
            _(
                "Tap a colour to change it in this theme. The accent is one for light and dark; "
                "the others are kept for each."
            ),
        )
        self.colour_buttons = {}
        self._colours_quiet = False
        for role, (title, subtitle) in cp.ROLES.items():
            row = Adw.ActionRow(title=_(title), subtitle=_(subtitle))
            dialog = Gtk.ColorDialog(with_alpha=False, modal=True, title=_(title))
            button = Gtk.ColorDialogButton(dialog=dialog, valign=Gtk.Align.CENTER)
            button.connect("notify::rgba", self.colour_chosen, role)
            row.add_suffix(button)
            row.set_activatable_widget(button)
            g.add(row)
            self.colour_buttons[role] = button
        self.reset = Adw.ActionRow(title=_("The theme's own colours again"), activatable=True)
        self.reset.connect("activated", self.reset_chosen)
        g.add(self.reset)

    def shown(self):
        prefs = ap.load()
        select_quietly(self.style, STYLES.index(prefs["mode"]))
        select_quietly(self.light, nearest(LIGHT_FROM, prefs["light_from"]))
        select_quietly(self.dark, nearest(DARK_FROM, prefs["dark_from"]))
        self.show_times(prefs["mode"])
        self.show_look(cp.load())

    def written(self, *_args):
        """Another wrote the choice: show it. Not while this page's own is on its way to both
        files, the first of which would bring back what the second still says."""
        if not self.applying:
            self.shown()

    def show_look(self, look):
        """The tiles and the colours as `look` is (nothing written)."""
        for name, tile in self.tiles.items():
            chosen = name == look.theme
            (tile.add_css_class if chosen else tile.remove_css_class)("selected")
            title = _(cp.THEMES[name].title)
            tile.update_property(
                [Gtk.AccessibleProperty.LABEL], [_("%s, chosen") % title if chosen else title]
            )
            self.previews[name].show_colours(cp.Look(name, look.scheme, look.own).colours())
        colours = look.colours()
        self._colours_quiet = True
        try:
            for role, button in self.colour_buttons.items():
                rgba = Gdk.RGBA()
                rgba.parse(colours[role])
                button.set_rgba(rgba)
        finally:
            self._colours_quiet = False
        self.reset.set_sensitive(look.customised())

    def theme_chosen(self, name):
        look = cp.load()
        look.theme = name
        self.save_look(look)

    def colour_chosen(self, button, _pspec, role):
        if self._colours_quiet:
            return
        look = cp.load()
        c = button.get_rgba()
        look.set(role, cp.hex_of(c.red, c.green, c.blue))
        self.save_look(look)

    def reset_chosen(self, _row):
        look = cp.load()
        look.reset()
        self.save_look(look)

    def save_look(self, look):
        try:
            cp.save(look)
        except OSError:
            self.toast(_("Could not save the theme"))
        self.show_look(cp.load())

    def show_times(self, mode):
        self.light.set_visible(mode == "auto")
        self.dark.set_visible(mode == "auto")

    def choice(self):
        return (
            STYLES[self.style.get_selected()],
            LIGHT_FROM[self.light.get_selected()],
            DARK_FROM[self.dark.get_selected()],
        )

    def changed(self):
        mode, light_from, dark_from = self.choice()
        self.show_times(mode)
        # the interface at once (duo-appearance does the same, and Automatic's timer when it
        # switches)
        prefs = {"mode": mode, "light_from": light_from, "dark_from": dark_from}
        try:
            cp.follow(ap.scheme_for(prefs, now_minutes()))
        except OSError:
            self.toast(_("Could not change the style"))
        self.show_look(cp.load())

        def done(ok, out):
            self.applying -= 1
            if not ok:
                self.toast(_("Could not change the style"))
            self.written()

        self.applying += 1
        run_async(
            [
                TOOL,
                "set",
                mode,
                "--light-from",
                ap.hhmm(light_from),
                "--dark-from",
                ap.hhmm(dark_from),
            ],
            done,
        )
