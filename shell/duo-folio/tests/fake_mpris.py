"""A fake media player on the session bus, for tests/mpris_integration.sh.

Owns org.mpris.MediaPlayer2.fake with a playing track ("Night Drive") and
`PlayPause`; ends on SIGTERM.
"""

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

XML = """<node><interface name="org.mpris.MediaPlayer2.Player">
  <method name="PlayPause"/>
  <property name="PlaybackStatus" type="s" access="read"/>
  <property name="Metadata" type="a{sv}" access="read"/>
  <property name="Position" type="x" access="read"/>
</interface></node>"""

state = {"status": "Playing"}


def get_property(_conn, _sender, _path, _iface, name):
    if name == "PlaybackStatus":
        return GLib.Variant("s", state["status"])
    if name == "Metadata":
        return GLib.Variant(
            "a{sv}",
            {
                "xesam:title": GLib.Variant("s", "Night Drive"),
                "xesam:artist": GLib.Variant("as", ["Test"]),
                "mpris:length": GLib.Variant("x", 278_000_000),
            },
        )
    if name == "Position":
        return GLib.Variant("x", 161_000_000)
    return None


def method_call(_conn, _sender, _path, _iface, method, _params, invocation):
    if method == "PlayPause":
        state["status"] = "Paused" if state["status"] == "Playing" else "Playing"
        invocation.return_value(None)


def bus_acquired(conn, _name):
    node = Gio.DBusNodeInfo.new_for_xml(XML)
    conn.register_object(
        "/org/mpris/MediaPlayer2", node.interfaces[0], method_call, get_property, None
    )


loop = GLib.MainLoop()
Gio.bus_own_name(
    Gio.BusType.SESSION,
    "org.mpris.MediaPlayer2.fake",
    Gio.BusNameOwnerFlags.NONE,
    bus_acquired,
    None,
    None,
)
try:  # GLib 2.78+
    gi.require_version("GLibUnix", "2.0")
    from gi.repository import GLibUnix

    GLibUnix.signal_add(GLib.PRIORITY_DEFAULT, 15, loop.quit)
except (ValueError, ImportError):
    GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, 15, loop.quit)
loop.run()
