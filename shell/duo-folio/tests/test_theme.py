"""The Folio look for every app: the stylesheets and colours generated from the tokens, and
applying / removing them without losing the owner's own files (pure apart from a temp home)."""

import os
import pathlib
import re
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, os.path.join(HERE, "..", "..", "duo-settings"))
from duosettings import colourprefs as cp

from duofolio import theme, tokens


def settings_says(path, theme="affluent", scheme="light", **own):
    """colours.json as Settings writes it (its own code)."""
    look = cp.Look(theme, scheme)
    for role, colour in own.items():
        look.set(role, colour)
    cp.save(look, str(path))


def seen(css, name, marker):
    """Variable `name` of the stylesheet as GTK works it out when the red of libadwaita's
    thumbnail colour is `marker` (255 in a light app, 57 in a dark one)."""
    value = re.search(r"--%s: ([^;]+);" % re.escape(name), css).group(1)
    channels = re.fullmatch(r"rgb\(from var\(--thumbnail-bg-color, #\w{6}\) (.*)\)", value)
    if not channels:
        return value
    out = []
    for lo, sign, hi, flat in re.findall(
        r"clamp\((\d+), \((r - 128|128 - r)\) \* 1000, (\d+)\)|(\d+)", channels.group(1)
    ):
        if flat:
            out.append(int(flat))
            continue
        x = (marker - 128 if sign == "r - 128" else 128 - marker) * 1000
        out.append(max(int(lo), min(x, int(hi))))
    return "#%02X%02X%02X" % tuple(out)


class Generate(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.path = pathlib.Path(self.tmp.name) / "colours.json"
        self.addCleanup(self.tmp.cleanup)
        self.addCleanup(tokens.apply_colours, str(self.path) + ".none")

    def apply(self, *args, **own):
        settings_says(self.path, *args, **own)
        tokens.apply_colours(str(self.path))

    def test_a_running_app_turns_dark_and_light_by_itself(self):
        # GTK reads the file once, when the app starts; GTK 4.18 has no media query for it. So
        # the colours follow one of libadwaita's that is light in a light app, dark in a dark one.
        for name, theme_ in cp.THEMES.items():
            for now in cp.SCHEMES:
                self.apply(name, now)
                css = theme.gtk4_css()
                for scheme, marker in (("light", 255), ("dark", 57)):
                    t = tokens.all_tokens(theme_.colours[scheme])
                    where = (name, now, scheme)
                    self.assertEqual(seen(css, "window-bg-color", marker), t["NIGHT"], where)
                    self.assertEqual(seen(css, "window-fg-color", marker), t["TEXT"], where)
                    self.assertEqual(seen(css, "accent-bg-color", marker), t["TIDE"], where)
                    self.assertEqual(seen(css, "accent-fg-color", marker), t["ON_TIDE"], where)
        self.assertNotIn("--thumbnail-bg-color:", css)  # it is what the others go by
        self.assertNotIn("@media", css)

    def test_gtk4_css(self):
        css = theme.gtk4_css()
        self.assertTrue(css.startswith(theme.MARK))
        # apps are square: no rounded window corners (the owner)
        self.assertIn("--window-radius: 0px", css)
        self.assertIn("window { border-radius: 0; }", css)
        # a plain GTK 4 app has none of libadwaita's colours: the interface's own there
        self.assertIn("var(--thumbnail-bg-color, #FFFFFF)", css)
        self.apply("affluent", "dark")
        self.assertIn("var(--thumbnail-bg-color, #000000)", theme.gtk4_css())

    def test_a_switch_that_is_on_shows_its_knob(self):
        # the accent of a dark theme can be white (Ink): so is libadwaita's knob
        self.assertIn(
            "switch:checked > slider { background-color: var(--accent-fg-color); }",
            theme.gtk4_css(),
        )

    def test_every_theme_says_the_same_things(self):
        # or a window that takes another theme while it runs keeps something of the last
        def rules(css):
            css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
            return {
                # `border` sets the colour of one side as well
                selector.strip(): set(re.findall(r"(?:^|;)\s*([\w-]+):", body))
                - {"border-bottom-color"}
                for selector, body in re.findall(r"([^{}]+)\{([^}]*)\}", css)
            }

        affluent = rules(theme.gtk4_css())
        self.assertGreater(len(affluent), 8)
        for name in cp.THEMES:
            self.apply(name)
            self.assertEqual(rules(theme.gtk4_css()), affluent, name)

    def test_gtk3_css_and_kdeglobals(self):
        self.apply("metronome", "dark", accent="#60CDFF")
        self.assertIn("@define-color theme_bg_color %s" % tokens.NIGHT, theme.gtk3_css())
        # black on the light blue, white would not read
        self.assertIn("@define-color theme_selected_fg_color #000000", theme.gtk3_css())
        kde = theme.kdeglobals()
        self.assertTrue(kde.startswith("#Folio theme"))
        self.assertIn("[Colors:Window]", kde)
        r, g, b = (int(tokens.NIGHT[i : i + 2], 16) for i in (1, 3, 5))
        self.assertIn("BackgroundNormal=%d,%d,%d" % (r, g, b), kde)  # the interface's, as r,g,b
        self.assertIn(
            "[Colors:Selection]\nBackgroundNormal=96,205,255\nForegroundNormal=0,0,0", kde
        )
        self.assertIn("font=Open Sans,11,", kde)

    def test_the_type_is_the_themes(self):
        def font():
            return {key: value for _schema, key, value in theme.settings()}["font-name"]

        self.assertEqual(font(), "'Open Sans 11'")
        self.apply("classic")
        self.assertEqual(font(), "'DejaVu Sans Condensed 11'")
        self.assertIn('font-family: "DejaVu Sans Condensed"', theme.gtk4_css())
        self.apply("ink")
        self.assertEqual(font(), "'JetBrains Mono 10'")  # its letters are wide


class ApplyRemove(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.home = pathlib.Path(self.tmp.name)
        self.calls = []

    def tearDown(self):
        self.tmp.cleanup()

    def gsettings(self, *args):
        self.calls.append(args)
        if args[0] == "get":
            return {"button-layout": "'appmenu:close'", "font-name": "'Cantarell 11'"}[args[2]]
        return ""

    def test_apply_writes_every_file_and_remove_restores_the_owners_own(self):
        own = self.home / ".config/gtk-4.0/gtk.css"
        own.parent.mkdir(parents=True)
        own.write_text("/* mine */\n")
        theme.apply(self.home, self.gsettings)
        for rel in theme.FILES:
            self.assertTrue((self.home / rel).read_text().count("Folio") >= 1, rel)
        self.assertEqual(own.with_name("gtk.css.before-folio").read_text(), "/* mine */\n")
        self.assertIn(("set", "org.gnome.desktop.wm.preferences", "button-layout", ":"), self.calls)
        theme.remove(self.home, self.gsettings)
        self.assertEqual(own.read_text(), "/* mine */\n")
        self.assertFalse((self.home / ".config/gtk-3.0/gtk.css").exists())  # was not there
        self.assertIn(
            ("set", "org.gnome.desktop.wm.preferences", "button-layout", "'appmenu:close'"),
            self.calls,
        )

    def test_apply_twice_keeps_the_first_backup(self):
        own = self.home / ".config/gtk-4.0/gtk.css"
        own.parent.mkdir(parents=True)
        own.write_text("/* mine */\n")
        theme.apply(self.home, self.gsettings)
        theme.apply(self.home, self.gsettings)
        self.assertEqual(own.with_name("gtk.css.before-folio").read_text(), "/* mine */\n")
        theme.remove(self.home, self.gsettings)
        self.assertEqual(own.read_text(), "/* mine */\n")

    def test_applied_once_folio_wrote_it(self):
        # Folio applies its look at its first start in a home (the image cannot: no session)
        self.assertFalse(theme.applied(self.home))
        theme.apply(self.home, self.gsettings)
        self.assertTrue(theme.applied(self.home))
        theme.remove(self.home, self.gsettings)
        self.assertFalse(theme.applied(self.home))

    def test_refresh_follows_the_theme_where_the_look_is_on(self):
        path = self.home / "colours.json"
        self.addCleanup(tokens.apply_colours, str(path) + ".none")
        self.assertFalse(theme.refresh(self.home, self.gsettings))  # never applied: left alone
        self.assertFalse((self.home / ".config/gtk-4.0/gtk.css").exists())
        theme.apply(self.home, self.gsettings)
        self.assertFalse(theme.refresh(self.home, self.gsettings), "nothing to do")
        settings_says(path, "classic", "dark")
        tokens.apply_colours(str(path))
        self.calls.clear()
        self.assertTrue(theme.refresh(self.home, self.gsettings))
        self.assertIn("DejaVu Sans Condensed", (self.home / ".config/gtk-4.0/gtk.css").read_text())
        self.assertIn("font=DejaVu Sans Condensed", (self.home / ".config/kdeglobals").read_text())
        self.assertIn(
            ("set", "org.gnome.desktop.interface", "font-name", "'DejaVu Sans Condensed 11'"),
            self.calls,
        )
        # what was there before Folio is still what `remove` puts back
        theme.remove(self.home, self.gsettings)
        self.assertEqual(self.calls[-1][-1], "'Cantarell 11'")


if __name__ == "__main__":
    unittest.main()
