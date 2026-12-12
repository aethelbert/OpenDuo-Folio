"""Settings > Appearance: dark or light apps, or by the time of day
(appearance.py has what follows the choice; duo-appearance applies it), and the interface's
colours (colourprefs.py: written for duo-wc and Folio, which follow at once). Dark and Light
bring the interface along when its colours have a dark and a light theme (Mica, Mica dark);
colours changed by hand stay as they are."""

import time

from gi.repository import Adw, Gdk, Gtk

from . import appearance as ap
from . import colourprefs as cp
from .main import Page, _, combo_row, run_async, select_quietly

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
                "The apps follow it: GNOME apps and Flatpaks at once, KDE apps such as Angelfish at once "
                "or when they start again, Android apps while Android runs (or at its next start). "
                "The interface comes along when its colours are Mica: Dark makes it Mica dark, "
                "Light makes it Mica again (Automatic at the time it switches). Colours of your "
                "own stay as they are."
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
        self.build_colours()

    def build_colours(self):
        g = self.group(
            _("Interface colours"),
            _(
                "Choose a preset, or change any colour below to one of your own: tap it. "
                "Colours of your own show as Custom and stay as they are. The shade, the app "
                "drawer, the keyboard, multitasking and the taskbar change at once; apps take "
                "the accent and the surfaces when they start again. The Journal's paper stays "
                "paper."
            ),
        )
        self.colour_presets = list(cp.PRESETS)
        self.preset = combo_row(
            _("Colours"),
            [_(cp.PRESETS[n][0]) for n in self.colour_presets] + [_("Custom")],
            on_select=self.preset_chosen,
            subtitle=_("Mica is light, Mica dark its dark theme"),
        )
        g.add(self.preset)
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

    def shown(self):
        prefs = ap.load()
        select_quietly(self.style, STYLES.index(prefs["mode"]))
        select_quietly(self.light, nearest(LIGHT_FROM, prefs["light_from"]))
        select_quietly(self.dark, nearest(DARK_FROM, prefs["dark_from"]))
        self.show_times(prefs["mode"])
        self.show_colours(cp.load())

    def show_colours(self, colours):
        """The buttons and the preset row as `colours` are (nothing written)."""
        self._colours_quiet = True
        try:
            for role, button in self.colour_buttons.items():
                rgba = Gdk.RGBA()
                rgba.parse(colours[role])
                button.set_rgba(rgba)
        finally:
            self._colours_quiet = False
        name = cp.preset_of(colours)
        index = self.colour_presets.index(name) if name else len(self.colour_presets)
        select_quietly(self.preset, index)

    def preset_chosen(self, index):
        if index >= len(self.colour_presets):
            return  # Custom: the colours as they are
        colours = dict(cp.PRESETS[self.colour_presets[index]][1])
        self.save_colours(colours)
        self.show_colours(colours)
        # the apps come along: light with a light palette, dark with a dark one
        mode = ap.mode_for_colours(STYLES[self.style.get_selected()], cp.is_light(colours))
        if mode != STYLES[self.style.get_selected()]:
            select_quietly(self.style, STYLES.index(mode))
            self.changed()

    def colour_chosen(self, button, _pspec, role):
        if self._colours_quiet:
            return
        colours = cp.load()
        c = button.get_rgba()
        colours[role] = cp.hex_of(c.red, c.green, c.blue)
        self.save_colours(colours)
        self.show_colours(colours)

    def save_colours(self, colours):
        try:
            cp.save(colours)
        except OSError:
            self.toast(_("Could not save the colours"))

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
        # the interface comes along at once (Mica <-> Mica dark; duo-appearance does the same,
        # and Automatic's timer at the switch); colours of one's own stay
        prefs = {"mode": mode, "light_from": light_from, "dark_from": dark_from}
        try:
            colours = cp.follow(ap.scheme_for(prefs, now_minutes()))
        except OSError:
            colours = None
            self.toast(_("Could not save the colours"))
        if colours:
            self.show_colours(colours)

        def done(ok, out):
            if not ok:
                self.toast(_("Could not change the style"))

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
