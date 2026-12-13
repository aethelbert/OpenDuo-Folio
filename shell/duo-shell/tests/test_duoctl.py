"""compositor/duo-wc/dist/duoctl, the parts other programs lean on: run by root and inside the
session with duo-wc's trust, it must load nothing of the user's, and `redeem` is how a root
helper in shell asks whether a request is the shell's."""

import json
import os
import socket
import subprocess
import tempfile
import threading
import unittest

DUOCTL = os.path.join(
    os.path.dirname(__file__), "..", "..", "..", "compositor", "duo-wc", "dist", "duoctl"
)


def argv(*args):
    """duoctl as its first line has it run (it is made executable when installed)."""
    with open(DUOCTL) as f:
        return [*f.readline().removeprefix("#!").split(), DUOCTL, *args]


class Duoctl(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def test_it_loads_no_module_of_the_user_s(self):
        planted = os.path.join(self.tmp.name, "json.py")
        with open(planted, "w") as f:
            f.write("print('planted')\n")
        env = dict(os.environ, PYTHONPATH=self.tmp.name, HOME=self.tmp.name)
        done = subprocess.run(argv("--help"), env=env, capture_output=True, text=True)
        self.assertIn("duoctl get_state", done.stdout)
        self.assertNotIn("planted", done.stdout)

    def redeem(self, reply):
        """`duoctl redeem events 1 2` with a token, against a socket that answers `reply`:
        (exit status, the request it sent)."""
        path = os.path.join(self.tmp.name, "wc.sock")
        got = []
        with socket.socket(socket.AF_UNIX) as server:
            server.bind(path)
            server.listen(1)

            def answer():
                conn, _addr = server.accept()
                with conn:
                    got.append(json.loads(conn.recv(65536)))
                    conn.sendall((json.dumps(reply) + "\n").encode())

            thread = threading.Thread(target=answer, daemon=True)
            thread.start()
            env = dict(os.environ, DUO_WC_SOCKET=path, DUO_WC_ADMIN_SOCKET=path)
            env.pop("DUO_WC_TRUST_FD", None)
            done = subprocess.run(
                argv("redeem", "events 1 2"), env=env, input="abc\n", text=True, timeout=20
            )
            thread.join(5)
        os.unlink(path)
        return done.returncode, got[0]

    def test_redeem_says_whether_the_grant_holds(self):
        code, sent = self.redeem({"id": 1, "ok": {"redeemed": True}})
        self.assertEqual(code, 0)
        self.assertEqual(
            (sent["request"], sent["action"], sent["token"]), ("redeem", "events 1 2", "abc")
        )
        self.assertEqual(self.redeem({"id": 1, "ok": {"redeemed": False}})[0], 1)
        self.assertEqual(self.redeem({"id": 1, "error": "not allowed"})[0], 1)


if __name__ == "__main__":
    unittest.main()
