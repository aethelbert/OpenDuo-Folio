"""Settings > Keyboard: the keyboard layouts, in order (the first is in force
at the start), added and removed. The list is the system's
(`org.gnome.desktop.input-sources`, keyboard.py): the on-screen keyboard reads
it, and the shell sends it to duo-wc for a keyboard you connect and for
laptop mode's keyboard (whose layout key switches between them, and adds one
from its list).

Folio's on-screen keyboard (duo-wc's own) has its group here too: the number row, the Linux
row (Esc, Ctrl, Super, Alt, Fn), the theme (Night, Paper, Glass; the keys' and the accent's
colour; the keys' opacity) and the blur under it (oskprefs: the file duo-wc reads when the
keyboard next comes up)."""

from gi.repository import Adw, Gio, GLib, Gtk

from . import keyboard, oskprefs
from .main import Page, SliderRow, _, combo_row, select_quietly, set_quietly, switch_row


def _schema_ok():
    source = Gio.SettingsSchemaSource.get_default()
    return source is not None and source.lookup(keyboard.SCHEMA, True) is not None


class KeyboardPage(Page):
    icon = "input-keyboard-symbolic"
    title = _("Keyboard")

    def build(self):
        self.settings = Gio.Settings.new(keyboard.SCHEMA) if _schema_ok() else None
        self.list_group = self.group(
            _("Layouts"),
            _(
                "For the on-screen keyboard, a keyboard you connect and laptop mode's keyboard. The first "
                "one is used at the start; the layout key on the keyboard switches to the next."
            ),
        )
        self.rows = []
        self.add_group = self.group(_("Add a layout"))
        self.add_rows = []
        if self.settings is not None:
            self.settings.connect("changed::" + keyboard.KEY, lambda *_a: self.refresh())
        self.refresh()
        self.build_osk()

    def shown(self):
        self.refresh()
        self.refresh_osk()

    # -- Folio's on-screen keyboard ---------------------------------------------------------

    def build_osk(self):
        def theme(**kw):
            oskprefs.update(theme=kw)

        g = self.group(
            _("On-screen keyboard"),
            _("Folio's keyboard. Its size, place and mode are set on the keyboard itself (⋯)."),
        )
        self.osk_numbers = switch_row(
            _("Number row"),
            _("1 to 0 over the letters"),
            on_toggle=lambda on: oskprefs.update(numbers=on),
        )
        self.osk_ctrl = switch_row(
            _("Linux row"),
            _("Esc, Ctrl, Super, Alt and Fn under the space bar"),
            on_toggle=lambda on: oskprefs.update(ctrl_row=on),
        )
        self.osk_preset = combo_row(
            _("Theme"),
            [_(name) for _v, name in oskprefs.PRESETS],
            on_select=lambda i: theme(preset=oskprefs.PRESETS[i][0]),
        )
        self.osk_key = combo_row(
            _("Keys"),
            [_(name) for name, _v in oskprefs.KEY_COLOURS],
            on_select=lambda i: theme(key=oskprefs.KEY_COLOURS[i][1]),
        )
        self.osk_accent = combo_row(
            _("Accent"),
            [_(name) for name, _v in oskprefs.ACCENTS],
            on_select=lambda i: theme(accent=oskprefs.ACCENTS[i][1]),
        )
        self.osk_alpha = SliderRow(
            _("Key opacity"),
            "display-brightness-low-symbolic",
            "display-brightness-high-symbolic",
            lambda v: theme(key_alpha=v / 100),
            lower=30,
        )
        self.osk_blur = switch_row(
            _("Blur behind the keyboard"),
            _("Uses more battery while the keyboard is up"),
            on_toggle=lambda on: theme(blur=on),
        )
        self.osk_strength = SliderRow(
            _("Blur strength"),
            "weather-fog-symbolic",
            "weather-fog-symbolic",
            lambda v: theme(blur_strength=v / 100),
        )
        self.osk_tint = SliderRow(
            _("Background over the blur"),
            "display-brightness-low-symbolic",
            "display-brightness-high-symbolic",
            lambda v: theme(tint=v / 100),
        )
        for row in (
            self.osk_numbers,
            self.osk_ctrl,
            self.osk_preset,
            self.osk_key,
            self.osk_accent,
            self.osk_alpha,
            self.osk_blur,
            self.osk_strength,
            self.osk_tint,
        ):
            g.add(row)
        self.refresh_osk()

    def refresh_osk(self):
        p = oskprefs.load()
        t = p["theme"]
        set_quietly(self.osk_numbers, p["numbers"])
        set_quietly(self.osk_ctrl, p["ctrl_row"])
        presets = [v for v, _n in oskprefs.PRESETS]
        select_quietly(self.osk_preset, presets.index(t["preset"]) if t["preset"] in presets else 0)
        select_quietly(self.osk_key, oskprefs.index_of(oskprefs.KEY_COLOURS, t["key"]))
        select_quietly(self.osk_accent, oskprefs.index_of(oskprefs.ACCENTS, t["accent"]))
        self.osk_alpha.set_value(round(float(t["key_alpha"]) * 100))
        set_quietly(self.osk_blur, bool(t["blur"]))
        self.osk_strength.set_value(round(float(t["blur_strength"]) * 100))
        self.osk_tint.set_value(round(float(t["tint"]) * 100))

    def sources(self):
        if self.settings is None:
            return []
        return self.settings.get_value(keyboard.KEY).unpack()

    def save(self, sources):
        if sources is None or self.settings is None:
            return
        self.settings.set_value(keyboard.KEY, GLib.Variant("a(ss)", sources))

    def refresh(self):
        for row in self.rows:
            self.list_group.remove(row)
        for row in self.add_rows:
            self.add_group.remove(row)
        self.rows, self.add_rows = [], []
        sources = self.sources()
        if self.settings is None:
            row = Adw.ActionRow(title=_("Keyboard layouts cannot be set here"), use_markup=False)
            self.list_group.add(row)
            self.rows.append(row)
            return
        for i, source in enumerate(sources):
            title, suggestions = keyboard.describe(source)
            row = Adw.ActionRow(title=title, use_markup=False)
            if suggestions:
                row.set_subtitle(_("With word suggestions in %s") % suggestions)
            if i == 0:
                row.set_subtitle(
                    _("In use at the start")
                    + (" · " + row.get_subtitle() if row.get_subtitle() else "")
                )
            for icon, tip, new in (
                ("go-up-symbolic", _("Move up"), keyboard.move(sources, i, -1)),
                ("go-down-symbolic", _("Move down"), keyboard.move(sources, i, 1)),
                ("list-remove-symbolic", _("Remove"), keyboard.remove(sources, i)),
            ):
                b = Gtk.Button(icon_name=icon, valign=Gtk.Align.CENTER, tooltip_text=tip)
                b.add_css_class("flat")
                b.set_size_request(44, 44)
                b.set_sensitive(new is not None)
                b.connect("clicked", lambda _b, n=new: self.save(n))
                row.add_suffix(b)
            self.list_group.add(row)
            self.rows.append(row)
        if not keyboard.can_add(sources):
            row = Adw.ActionRow(title=_("A keyboard takes at most four layouts"), use_markup=False)
            self.add_group.add(row)
            self.add_rows.append(row)
            return
        expander = Adw.ExpanderRow(title=_("Choose a layout"), use_markup=False)
        for layout, label in keyboard.addable(sources):
            row = Adw.ActionRow(title=label, use_markup=False, activatable=True)
            row.add_suffix(Gtk.Image.new_from_icon_name("list-add-symbolic"))
            row.connect(
                "activated", lambda _r, lt=layout: self.save(keyboard.add(self.sources(), lt))
            )
            expander.add_row(row)
        self.add_group.add(expander)
        self.add_rows.append(expander)
