"""What the power button pressed twice does (pure; tests/test_buttons.py): the choices Settings >
Buttons offers, and the words duo-wc takes for them (compositor/duo-wc/src/powerkeys.rs, `Twice`):
`power_twice_open` and `power_twice_shut` in duo-wc.conf, `power_twice` in its state."""

import re

APP = "app"  # the choice "An app": the word is app:NAME.desktop

# (duo-wc's word, the title), in the order the rows list them
OPEN = (
    ("camera", "Camera"),
    ("torch", "Flashlight"),
    ("screenshot", "Screenshot"),
    ("dnd", "Do not disturb"),
    ("play", "Play or pause"),
    ("tasks", "Multitasking"),
    ("apps", "All apps"),
    (APP, "An app"),
    ("off", "Nothing"),
)
# Shut, there is no screen to show anything on.
SHUT = (
    ("torch", "Flashlight"),
    ("dnd", "Do not disturb"),
    ("play", "Play or pause"),
    ("off", "Nothing"),
)
DEFAULTS = {"open": "camera", "shut": "torch"}
KEYS = {"open": "power_twice_open", "shut": "power_twice_shut"}

# The camera apps duo-wc looks for, its order.
CAMERAS = (
    "org.gnome.Snapshot.desktop",
    "org.gnome.Cheese.desktop",
    "org.postmarketos.Megapixels.desktop",
    "me.gapixels.Megapixels.desktop",
)

APP_ID = re.compile(r"[A-Za-z0-9_+@-][A-Za-z0-9._+@-]*\.desktop")


def app_word(desktop_id):
    """The word for an app, or None for an ID duo-wc would not take."""
    if len(desktop_id) > 200 or APP_ID.fullmatch(desktop_id) is None:
        return None
    return "app:" + desktop_id


def app_of(word):
    """The app in a word, or None."""
    return word[4:] if isinstance(word, str) and word.startswith("app:") else None


def current(state, conf):
    """{"open": word, "shut": word}: as duo-wc has them now, else its config file, else the
    defaults (a duo-wc that does not run, or an older one)."""
    live = state.get("power_twice") if isinstance(state, dict) else None
    out = {}
    for which, choices in (("open", OPEN), ("shut", SHUT)):
        for word in (
            live.get(which) if isinstance(live, dict) else None,
            (conf or {}).get(KEYS[which]),
        ):
            if index(choices, word) is not None:
                out[which] = word
                break
        else:
            out[which] = DEFAULTS[which]
    return out


def index(choices, word):
    """Where a word is in the list, or None."""
    if not isinstance(word, str):
        return None
    kind = APP if app_of(word) else word
    for i, (w, _title) in enumerate(choices):
        if w == kind and word != APP:
            return i
    return None
