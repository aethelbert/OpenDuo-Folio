"""The media player reader: what Today's "Now playing" slab shows (MPRIS over D-Bus).

`parse_player` and `choose_player` are pure. `MprisWatcher` follows the
`org.mpris.MediaPlayer2.*` names on the session bus (players come and go),
asks each for its `Player` properties and tells the owner what to show:
the playing player, else a paused one with a title, else nothing.
"""

import sys
from collections.abc import Callable
from dataclasses import dataclass

PLAYER_PREFIX = "org.mpris.MediaPlayer2."
PLAYER_PATH = "/org/mpris/MediaPlayer2"
PLAYER_IFACE = "org.mpris.MediaPlayer2.Player"
CALL_TIMEOUT_MS = 500


@dataclass(frozen=True)
class PlayerInfo:
    bus_name: str
    title: str
    artist: str
    playing: bool
    position_s: float
    length_s: float


def _seconds(microseconds) -> float:
    if isinstance(microseconds, bool) or not isinstance(microseconds, int | float):
        return 0.0
    return max(0.0, microseconds / 1e6)


def parse_player(bus_name: str, props: dict) -> PlayerInfo | None:
    """`props` holds the `Player` properties as plain Python values. `None` when there is
    nothing to show (no title and not playing)."""
    status = props.get("PlaybackStatus")
    meta = props.get("Metadata")
    meta = meta if isinstance(meta, dict) else {}
    title = meta.get("xesam:title")
    title = title if isinstance(title, str) else ""
    artist = meta.get("xesam:artist")
    if isinstance(artist, list | tuple):
        artist = ", ".join(str(a) for a in artist)
    artist = artist if isinstance(artist, str) else ""
    playing = status == "Playing"
    if not title and not playing:
        return None
    return PlayerInfo(
        bus_name,
        title,
        artist,
        playing,
        _seconds(props.get("Position")),
        _seconds(meta.get("mpris:length")),
    )


def choose_player(players: list[PlayerInfo]) -> PlayerInfo | None:
    """A playing player, else a paused one with a title; ties go by bus name."""
    titled = sorted((p for p in players if p.title), key=lambda p: p.bus_name)
    for p in titled:
        if p.playing:
            return p
    return titled[0] if titled else None


class MprisWatcher:
    """Calls `changed(PlayerInfo | None)` when what to show changes (position included
    while something plays: about once a second)."""

    def __init__(self, changed: Callable[[PlayerInfo | None], None]):
        self.changed = changed
        self.conn = None
        self.subs: list[int] = []
        self.timer = 0
        self.refresh_pending = False
        self.shown: PlayerInfo | None = None
        self.shown_set = False

    def start(self) -> None:
        from gi.repository import Gio

        try:
            self.conn = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        except Exception as e:  # no session bus: Now playing stays empty
            print("duo-folio: no media player reader (%s)" % e, file=sys.stderr, flush=True)
            return
        none = Gio.DBusSignalFlags.NONE
        self.subs = [
            self.conn.signal_subscribe(
                "org.freedesktop.DBus",
                "org.freedesktop.DBus",
                "NameOwnerChanged",
                "/org/freedesktop/DBus",
                None,
                none,
                lambda *_a: self._soon(),
            ),
            self.conn.signal_subscribe(
                None,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                PLAYER_PATH,
                PLAYER_IFACE,
                none,
                lambda *_a: self._soon(),
            ),
        ]
        self._soon()

    def stop(self) -> None:
        from gi.repository import GLib

        if self.conn is not None:
            for s in self.subs:
                self.conn.signal_unsubscribe(s)
        self.subs = []
        if self.timer:
            GLib.source_remove(self.timer)
            self.timer = 0

    def play_pause(self) -> None:
        from gi.repository import Gio

        if self.conn is None or self.shown is None:
            return
        self.conn.call(
            self.shown.bus_name,
            PLAYER_PATH,
            PLAYER_IFACE,
            "PlayPause",
            None,
            None,
            Gio.DBusCallFlags.NONE,
            CALL_TIMEOUT_MS,
            None,
            None,
        )

    # -- internals ----------------------------------------------------------------

    def _soon(self) -> None:
        from gi.repository import GLib

        if not self.refresh_pending:
            self.refresh_pending = True
            GLib.idle_add(self._refresh)

    def _tick(self) -> bool:
        self.timer = 0
        self._refresh()
        return False

    def _refresh(self) -> bool:
        from gi.repository import Gio, GLib

        self.refresh_pending = False
        if self.timer:
            GLib.source_remove(self.timer)
            self.timer = 0
        try:
            names = self.conn.call_sync(
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "ListNames",
                None,
                None,
                Gio.DBusCallFlags.NONE,
                CALL_TIMEOUT_MS,
                None,
            ).unpack()[0]
        except GLib.Error:
            names = []
        players = [n for n in names if n.startswith(PLAYER_PREFIX)]
        if not players:
            self._show(None)
            return False
        found: list[PlayerInfo] = []
        left = [len(players)]

        def done(conn, result, name):
            try:
                props = conn.call_finish(result).unpack()[0]
                parsed = parse_player(name, props)
                if parsed is not None:
                    found.append(parsed)
            except GLib.Error:
                pass  # a player that went away or hangs: skipped
            left[0] -= 1
            if left[0] == 0:
                self._show(choose_player(found))

        for name in players:
            self.conn.call(
                name,
                PLAYER_PATH,
                "org.freedesktop.DBus.Properties",
                "GetAll",
                GLib.Variant("(s)", (PLAYER_IFACE,)),
                None,
                Gio.DBusCallFlags.NONE,
                CALL_TIMEOUT_MS,
                None,
                done,
                name,
            )
        return False

    def _show(self, info: PlayerInfo | None) -> None:
        from gi.repository import GLib

        if info is not None and info.playing and not self.timer:
            self.timer = GLib.timeout_add_seconds(1, self._tick)
        if self.shown_set and info == self.shown:
            return
        self.shown, self.shown_set = info, True
        self.changed(info)
