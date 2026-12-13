"""A notification's banner under GTK 4 (tests/run-gtk.sh): however long its texts and its
buttons' names are, it asks for no more than a panel's width (538 px less the margins) and
shows its whole body there, up to three lines; and each banner is as tall as it needs, whatever
the one before it was. Exit code 0 when everything holds."""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Gtk4LayerShell", "1.0")
from gi.repository import GLib, Gtk  # noqa: E402

from duoshell import notifications  # noqa: E402
from duoshell.notifystore import Notification  # noqa: E402

ROOM = 538 - 2 * 8
LONG = (
    "The signed copy is attached, with the two changes we talked about last week, "
    "and the keys are ready on Friday from ten."
)


class NoLayerShell:
    """The container's display has no layer surfaces: the banner is a plain window here."""

    def __getattr__(self, _name):
        return self

    def __call__(self, *_args, **_kwargs):
        return None


class Panel:
    """A monitor as wide as a panel."""

    class Geometry:
        width, height = 538, 757

    def get_geometry(self):
        return self.Geometry


def spin(ms):
    loop = GLib.MainLoop()
    GLib.timeout_add(ms, loop.quit)
    loop.run()


def labels(widget):
    out = [widget] if isinstance(widget, Gtk.Label) else []
    child = widget.get_first_child()
    while child is not None:
        out += labels(child)
        child = child.get_next_sibling()
    return out


def main():
    Gtk.init()
    failures = []
    few = ["default", "", "reply", "Reply"]
    many = ["a", LONG[:40], "b", LONG[40:80], "c", LONG[80:]]
    for what, app, summary, body, actions in (
        ("a long body", "Mail", "Lease for the studio", LONG, few),
        ("a long title", "Mail", LONG, "", []),
        ("a long app's name", LONG, "Lease", "", []),
        ("long buttons", "Mail", "Lease", "Short", many),
    ):
        n = Notification(1, app, "", summary, body, actions, {}, -1, 0)
        card = notifications.card(n, None, None, None, up=True, css="banner-card")
        least, natural, *_ = card.measure(Gtk.Orientation.HORIZONTAL, -1)
        if natural > ROOM:
            failures.append(
                "%s: it asks for %d px of %d (at least %d)" % (what, natural, ROOM, least)
            )
        if what == "a long body":
            texts = {w.get_text(): w for w in labels(card)}
            for text in ("Mail", LONG):
                if not texts[text].get_hexpand():
                    failures.append("%r does not take the room there is" % text[:20])
    # one after another in the same window
    notifications.LayerShell = NoLayerShell()
    banner = notifications.Banner(None, None, Panel())
    heights = []
    for body, actions in (("", []), (LONG, few), ("", [])):
        n = Notification(2, "Mail", "", "Lease", body, actions, {"urgency": 2}, 0, 0)
        banner.show_notification(n)
        for _ in range(40):
            spin(100)
            if banner.get_height() > 0:
                break
        spin(300)
        heights.append(banner.get_height())
        if banner.get_width() != ROOM:
            failures.append("the banner is %d px wide, not %d" % (banner.get_width(), ROOM))
        banner.hide_banner()
        spin(100)
    if not heights[0] + 40 < heights[1] or heights[2] != heights[0]:
        failures.append("the heights of a short, a long and a short one: %s" % heights)
    for f in failures:
        print("FAIL", f)
    print("banner: %s" % ("ok" if not failures else "%d failures" % len(failures)))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
