"""The Folio look for every app: the stylesheets and colours generated from the tokens, and
applying / removing them without losing the owner's own files (pure apart from a temp home)."""

import os
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import theme, tokens


class Generate(unittest.TestCase):
    def test_gtk4_css_carries_the_palette_for_dark_and_light(self):
        css = theme.gtk4_css()
        self.assertTrue(css.startswith(theme.MARK))
        self.assertIn("prefers-color-scheme: dark", css)
        self.assertIn("--window-bg-color: %s" % tokens.NIGHT, css)
        self.assertIn("--accent-bg-color: %s" % tokens.TIDE, css)
        self.assertIn("--window-bg-color: %s" % tokens.PAPER, css)  # light: paper
        self.assertIn("@define-color window_bg_color", css)  # older libadwaita names too
        # apps are square: no rounded window corners (the owner)
        self.assertIn("--window-radius: 0px", css)
        self.assertNotIn("--window-radius: 16px", css)
        self.assertIn("window { border-radius: 0; }", css)

    def test_gtk3_css_and_kdeglobals(self):
        self.assertIn("@define-color theme_bg_color %s" % tokens.NIGHT, theme.gtk3_css())
        kde = theme.kdeglobals()
        self.assertTrue(kde.startswith("#Folio theme"))
        self.assertIn("[Colors:Window]", kde)
        self.assertIn("BackgroundNormal=15,21,38", kde)  # NIGHT as r,g,b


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


if __name__ == "__main__":
    unittest.main()
