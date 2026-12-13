"""duo-settings-helper android-id: Android's own number (the one Google's registration page asks
for), read from a made-up Android data directory."""

import importlib.machinery
import importlib.util
import os
import sqlite3
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load():
    loader = importlib.machinery.SourceFileLoader(
        "helper_android_id", os.path.join(HERE, "..", "duo-settings-helper")
    )
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


helper = load()
NUMBER = "1234567890123456789"  # made up


def database(data, value, under="data/com.google.android.gsf", wal=False):
    path = os.path.join(data, under, "databases", "gservices.db")
    os.makedirs(os.path.dirname(path))
    db = sqlite3.connect(path)
    if wal:
        db.execute("pragma journal_mode=wal")
        db.execute("pragma wal_autocheckpoint=0")
    db.execute("create table main (name text primary key, value text)")
    db.execute("insert into main values ('digest', 'x')")
    if value is not None:
        db.execute("insert into main values ('android_id', ?)", (value,))
    db.commit()
    return path, db


class AndroidId(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        self.home = home.name
        self.data = os.path.join(self.home, helper.ANDROID_DATA)
        os.makedirs(self.data)

    def test_the_number(self):
        _path, db = database(self.data, NUMBER)
        db.close()
        self.assertEqual(helper.read_android_id(self.home), NUMBER)

    def test_written_a_moment_ago_by_a_running_android(self):
        path, db = database(self.data, NUMBER, under="user/0/com.google.android.gsf", wal=True)
        before = sorted(os.listdir(os.path.dirname(path)))
        self.assertEqual(helper.read_android_id(self.home), NUMBER)
        # nothing of root's is left in Android's own directory
        self.assertEqual(sorted(os.listdir(os.path.dirname(path))), before)
        db.close()

    def test_none_yet(self):
        self.assertIsNone(helper.read_android_id(self.home))
        _path, db = database(self.data, None)
        db.close()
        self.assertIsNone(helper.read_android_id(self.home))

    def test_only_a_number_comes_out(self):
        # the directory is the user's: whatever lies there, the helper tells nothing else
        _path, db = database(self.data, "root:x:0:0")
        db.close()
        self.assertIsNone(helper.read_android_id(self.home))

    def test_not_a_database_and_not_a_file(self):
        where = os.path.join(self.data, "data/com.google.android.gsf/databases")
        os.makedirs(where)
        path = os.path.join(where, "gservices.db")
        with open(path, "w") as f:
            f.write("no database")
        self.assertIsNone(helper.read_android_id(self.home))
        os.remove(path)
        os.mkfifo(path)  # must not wait for a writer
        self.assertIsNone(helper.read_android_id(self.home))
        os.remove(path)
        os.symlink("/etc/passwd", path)
        self.assertIsNone(helper.read_android_id(self.home))

    def test_no_link_on_the_way_is_followed(self):
        # every directory is the user's to replace: root must not be led elsewhere
        with tempfile.TemporaryDirectory() as elsewhere:
            _path, db = database(elsewhere, NUMBER)
            db.close()
            os.symlink(os.path.join(elsewhere, "data"), os.path.join(self.data, "data"))
            self.assertIsNone(helper.read_android_id(self.home))
            os.remove(os.path.join(self.data, "data"))
            os.rmdir(self.data)
            os.symlink(elsewhere, self.data)
            self.assertIsNone(helper.read_android_id(self.home))

    def test_a_view_in_the_tables_place(self):
        # one that never ends: not asked at all
        path, db = database(self.data, None)
        db.execute("drop table main")
        db.execute(
            "create view main as with recursive n(i) as (select 1 union all select i + 1 from n) "
            "select 'android_id' as name, i as value from n where i < 0"
        )
        db.commit()
        db.close()
        self.assertIsNone(helper.read_android_id(self.home))


class TheAnswer(unittest.TestCase):
    def test_the_page_takes_only_a_number(self):
        import sys

        sys.path.insert(0, os.path.join(HERE, ".."))
        from duosettings import android

        self.assertEqual(android.google_number('{"id": "%s"}\n' % NUMBER), NUMBER)
        for answer in ("", "{}", '{"id": null}', '{"id": "x"}', "[]", "no", None):
            self.assertIsNone(android.google_number(answer), answer)


if __name__ == "__main__":
    unittest.main()
