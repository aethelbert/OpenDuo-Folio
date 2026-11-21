"""duo2-waydroid-props: the properties OpenDuo's Android needs (one window per app) in
waydroid.cfg's [properties] (kept by `waydroid init` and `upgrade`) and in waydroid_base.prop
(what every container start makes waydroid.prop from), before the container starts
(python3 -m unittest discover -s tests, in android/)."""

import importlib.machinery
import importlib.util
import os
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOL = os.path.join(os.path.dirname(HERE), "duo2-waydroid-props")


def load():
    loader = importlib.machinery.SourceFileLoader("duo2_waydroid_props", TOOL)
    spec = importlib.util.spec_from_loader(loader.name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


props = load()
WANT = {"persist.waydroid.multi_windows": "true"}

CFG = """[waydroid]
arch = arm64
images_path = /var/lib/waydroid/images

[properties]

"""


class Cfg(unittest.TestCase):
    def test_an_empty_properties_section_gets_them(self):
        out = props.ensure_cfg(CFG, WANT)
        self.assertIn("[properties]\npersist.waydroid.multi_windows = true\n", out)
        self.assertIn("arch = arm64", out)

    def test_a_wrong_value_is_set_right_and_others_stay(self):
        text = "[waydroid]\narch = arm64\n\n[properties]\nro.foo = 1\npersist.waydroid.multi_windows = false\n"
        out = props.ensure_cfg(text, WANT)
        self.assertIn("persist.waydroid.multi_windows = true", out)
        self.assertNotIn("= false", out)
        self.assertIn("ro.foo = 1", out)

    def test_no_section_one_is_added(self):
        out = props.ensure_cfg("[waydroid]\narch = arm64\n", WANT)
        self.assertTrue(out.endswith("[properties]\npersist.waydroid.multi_windows = true\n"))

    def test_already_right_is_unchanged(self):
        text = props.ensure_cfg(CFG, WANT)
        self.assertEqual(props.ensure_cfg(text, WANT), text)


class BaseProp(unittest.TestCase):
    def test_appended_or_replaced(self):
        self.assertEqual(
            props.ensure_prop("ro.a=1\n", WANT), "ro.a=1\npersist.waydroid.multi_windows=true\n"
        )
        self.assertEqual(
            props.ensure_prop("persist.waydroid.multi_windows=false\nro.a=1\n", WANT),
            "persist.waydroid.multi_windows=true\nro.a=1\n",
        )
        text = "ro.a=1\npersist.waydroid.multi_windows=true\n"
        self.assertEqual(props.ensure_prop(text, WANT), text)


class Files(unittest.TestCase):
    def test_both_files_written_only_when_needed(self):
        with tempfile.TemporaryDirectory() as d:
            cfg = os.path.join(d, "waydroid.cfg")
            base = os.path.join(d, "waydroid_base.prop")
            with open(cfg, "w") as f:
                f.write(CFG)
            with open(base, "w") as f:
                f.write("ro.a=1\n")
            self.assertEqual(props.apply(d), ["waydroid.cfg", "waydroid_base.prop"])
            self.assertEqual(props.apply(d), [])
            with open(base) as f:
                self.assertIn("persist.waydroid.multi_windows=true", f.read())

    def test_a_file_it_cannot_read_never_stops_android(self):
        # under the prestart's set -eu an exception would keep the container from starting
        with tempfile.TemporaryDirectory() as d:
            os.mkdir(os.path.join(d, "waydroid.cfg"))
            with open(os.path.join(d, "waydroid_base.prop"), "w") as f:
                f.write("ro.a=1\n")
            self.assertEqual(props.apply(d), ["waydroid_base.prop"])
            self.assertEqual(props.main(["duo2-waydroid-props", d]), 0)

    def test_waydroid_not_initialised_nothing_to_do(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(props.apply(d), [])


if __name__ == "__main__":
    unittest.main()
