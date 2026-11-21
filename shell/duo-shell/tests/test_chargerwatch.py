"""The charger plugged in (duoshell/chargerwatch.py): what lights a closed phone's spine."""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from duoshell import chargerwatch as cw  # noqa: E402


def supply(root, name, kind, online="", scope=None):
    d = os.path.join(root, name)
    os.makedirs(d)
    for attr, value in (("type", kind), ("online", online), ("scope", scope)):
        if value is not None:
            with open(os.path.join(d, attr), "w") as f:
                f.write("%s\n" % value)


class TestExternalPower(unittest.TestCase):
    def test_usb_or_wireless_online(self):
        with tempfile.TemporaryDirectory() as d:
            supply(d, "qcom-battmgr-bat", "Battery")
            supply(d, "qcom-battmgr-usb", "USB", "0")
            supply(d, "qcom-battmgr-wls", "Wireless", "1")
            self.assertTrue(cw.external_power(d))

    def test_nothing_online(self):
        with tempfile.TemporaryDirectory() as d:
            supply(d, "qcom-battmgr-bat", "Battery")
            supply(d, "qcom-battmgr-usb", "USB", "0")
            self.assertFalse(cw.external_power(d))

    def test_a_devices_own_supply_is_not_the_phones(self):
        # a Bluetooth pen's or mouse's battery charging over USB
        with tempfile.TemporaryDirectory() as d:
            supply(d, "hid-pen-battery", "USB", "1", scope="Device")
            self.assertFalse(cw.external_power(d))

    def test_no_power_supplies(self):
        self.assertFalse(cw.external_power("/nonexistent/power_supply"))


class TestUevent(unittest.TestCase):
    def test_parse(self):
        data = b"change@/devices/x/power_supply/usb\0ACTION=change\0SUBSYSTEM=power_supply\0"
        self.assertEqual(cw.parse_uevent(data), {"ACTION": "change", "SUBSYSTEM": "power_supply"})

    def test_only_power_supplies_matter(self):
        self.assertTrue(cw.matters({"ACTION": "change", "SUBSYSTEM": "power_supply"}))
        self.assertFalse(cw.matters({"ACTION": "change", "SUBSYSTEM": "input"}))
        self.assertFalse(cw.matters({}))


class TestPluggedIn(unittest.TestCase):
    def test_only_the_moment_it_goes_on(self):
        self.assertTrue(cw.plugged_in(False, True))
        self.assertFalse(cw.plugged_in(True, True))
        self.assertFalse(cw.plugged_in(True, False))
        self.assertFalse(cw.plugged_in(False, False))


if __name__ == "__main__":
    unittest.main()
