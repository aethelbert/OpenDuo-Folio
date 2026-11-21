"""The charger plugged in: a closed phone's spine lights by itself (duo-wc's ambient
"glance-closed"), as the Duo's Android glance bar did.

The kernel's uevents (power_supply changes), read off a netlink socket in the main loop, are
the only thing that wakes this: no polling, and the bars' battery timer stops while the screen
is dark. External power is any USB, mains or wireless input of the phone online (the rule of
power/duo2-pen-charger, which runs as root and is not importable from here). Without the
socket nothing lights; the bars still read the battery when the screen comes on.

Pure apart from the socket and the reads; tests/test_chargerwatch.py.
"""

import os
import socket

from gi.repository import GLib

POWER_SUPPLY = "/sys/class/power_supply"
NETLINK_KOBJECT_UEVENT = 15
EXTERNAL_TYPES = ("USB", "Mains", "Wireless")


def _read(path):
    try:
        with open(path) as f:
            return f.read().strip()
    except OSError:
        return None


def external_power(root=POWER_SUPPLY):
    """Whether a charger (USB, mains or wireless) powers the phone: one of its inputs online,
    not a device's own supply (a Bluetooth pen's)."""
    try:
        names = sorted(os.listdir(root))
    except OSError:
        return False
    for name in names:
        d = os.path.join(root, name)
        if (
            _read(os.path.join(d, "type")) in EXTERNAL_TYPES
            and _read(os.path.join(d, "scope")) != "Device"
            and _read(os.path.join(d, "online")) == "1"
        ):
            return True
    return False


def parse_uevent(data):
    """A kernel uevent datagram ("ACTION@devpath\\0KEY=VALUE\\0...") as a dict."""
    event = {}
    for field in data.split(b"\0")[1:]:
        key, sep, value = field.partition(b"=")
        if sep:
            event[key.decode(errors="replace")] = value.decode(errors="replace")
    return event


def matters(event):
    """A uevent after which external power is read again."""
    return event.get("SUBSYSTEM") == "power_supply"


def plugged_in(before, now):
    """The moment a charger starts powering the phone (not every change while it does)."""
    return now and not before


class ChargerWatch:
    """Calls `on_plugged()` when a charger is plugged in."""

    def __init__(self, on_plugged, log, root=POWER_SUPPLY):
        self.on_plugged, self.log, self.root = on_plugged, log, root
        self.powered = external_power(root)
        self.sock = None
        try:
            self.sock = socket.socket(socket.AF_NETLINK, socket.SOCK_DGRAM, NETLINK_KOBJECT_UEVENT)
            self.sock.bind((0, 1))
            self.sock.setblocking(False)
        except OSError as e:
            log("charger: no uevents (%s): plugging it in will not light the spine" % e)
            self.sock = None
            return
        GLib.unix_fd_add_full(
            GLib.PRIORITY_DEFAULT, self.sock.fileno(), GLib.IOCondition.IN, self._readable
        )

    def _readable(self, _fd, _condition):
        hit = False
        while True:
            try:
                data = self.sock.recv(65536)
            except (BlockingIOError, InterruptedError):
                break
            except OSError:
                break
            hit = hit or matters(parse_uevent(data))
        if hit:
            now = external_power(self.root)
            if plugged_in(self.powered, now):
                self.log("charger plugged in")
                self.on_plugged()
            self.powered = now
        return True
