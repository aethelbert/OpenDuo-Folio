"""desktop_app_info: a missing app is None, not an exception."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.appinfo import desktop_app_info


class DesktopAppInfoTest(unittest.TestCase):
    def test_an_app_that_is_not_installed_is_none_not_an_exception(self):
        # PyGObject raises TypeError for Gio.DesktopAppInfo.new of a missing file; a tap on the
        # Messages slab or a notification on a phone without that app must not become a traceback.
        self.assertIsNone(desktop_app_info("duo-folio-no-such-app.desktop"))


if __name__ == "__main__":
    unittest.main()
