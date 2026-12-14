"""What Folio plays for duo-wc's haptic events: the compositor sends `{"event": "haptic",
"feel": ...}` to its trusted subscribers when multitasking opens (`overview`) and when an app is
closed there (`close`), a taskbar button (`tap`), a back swipe far enough (`back`); Folio plays the matching feedbackd event through the shell's haptics,
so the phone's sound and vibration mode decide (the theme for this phone,
microsoft,surface-duo2.json, has both as short vibrations). The keyboard's keys go the same way
(keyglue.py)."""

FEELS = {
    "overview": "button-pressed",
    "close": "window-close",
    "tap": "button-pressed",  # a taskbar button (duo-wc's taskbar)
    "back": "button-pressed",  # a back swipe far enough (duo-wc's backtab)
    "screenshot": "screen-capture",  # the shutter: felt and, where sounds are on, heard
}


def event_for(feel) -> str | None:
    """The feedbackd event for a feel, or None."""
    return FEELS.get(feel) if isinstance(feel, str) else None


def play(shell, message: dict) -> bool:
    """Play a haptic event; whether it was one (played or not: no haptics, unknown feel)."""
    if message.get("event") != "haptic":
        return False
    name = event_for(message.get("feel"))
    if name is None:
        return False
    haptics = getattr(shell, "haptics", None)
    if haptics is not None:
        haptics.trigger(name)
    return True
