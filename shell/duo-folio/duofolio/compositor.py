"""Folio's link to duo-wc: the state and event stream, and one-off requests.

`window_request` (pure) turns a pill action into the compositor request that does it.
`WcLink` wraps duo-shell's `wc` module (trusted connection from the session's factory,
else the user's socket) and never raises: a compositor that is down is logged once
and the shell carries on.
"""

import sys
from collections.abc import Callable

from .barmodel import WindowInfo


def log(*args):
    print("duo-folio:", *args, file=sys.stderr, flush=True)


def window_request(action: str, window: WindowInfo, outputs: list[str]) -> tuple[str, dict] | None:
    """The request (name, arguments) a pill action sends for a window, or `None`."""
    if action == "move":
        if window.output is None or window.output not in outputs:
            return None
        others = [o for o in outputs if o != window.output]
        return ("move_window", {"window": window.id, "target": others[0]}) if others else None
    if action in ("span", "fit"):
        return ("toggle_span", {"window": window.id})
    if action == "close":
        return ("close_window", {"window": window.id})
    return None


def drawer_request(
    output: str, drawer: str, open: bool | None = None, closable: bool | None = None
) -> tuple[str, dict]:
    """duo-wc's set_drawer (crate::drawer) as (request, args) for WcLink.request. The drawer is
    sent as "drawer": "name" is the request's own name in wc.request."""
    args = {"output": output, "drawer": drawer}
    if open is not None:
        args["open"] = open
    if closable is not None:
        args["closable"] = closable
    return "set_drawer", args


class WcLink:
    def __init__(
        self,
        on_state: Callable[[dict], None],
        on_event: Callable[[dict], None] | None = None,
    ):
        self.on_state = on_state
        self.on_event = on_event
        self.state: dict | None = None
        self._sub = None
        self._warned = False

    def start(self) -> None:
        from duoshell import wc

        self._sub = wc.Subscription(self._message)
        self._sub.start()

    def stop(self) -> None:
        if self._sub is not None:
            self._sub.stop()
            self._sub = None

    def _message(self, message: dict) -> None:
        ok = message.get("ok")
        if isinstance(ok, dict) and isinstance(ok.get("state"), dict):
            self.state = ok["state"]
            self.on_state(self.state)
            if self.on_event is not None:
                self.on_event(message)
            return
        event = message.get("event")
        if event == "state" and isinstance(message.get("state"), dict):
            self.state = message["state"]
            self.on_state(self.state)
        elif event and self.on_event is not None:
            self.on_event(message)

    def request(self, name: str, **args):
        """One request; the reply's `ok` value, or `None` when the compositor cannot be reached
        or refuses (logged once for the first failure)."""
        from duoshell import wc

        try:
            return wc.request(name, **args)
        except (OSError, RuntimeError) as e:
            if not self._warned:
                self._warned = True
                log("the compositor did not answer (%s); carrying on" % e)
            return None
