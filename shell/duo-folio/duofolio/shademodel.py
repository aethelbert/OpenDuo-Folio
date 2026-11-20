"""The shade's contents (pure): the row of quick icons on the first pull and every setting on the
second (mockup board 9), from what the shell reads (`Readings`)."""

from dataclasses import dataclass, field

TECH = {"lte": "LTE", "5gnr": "5G", "umts": "3G", "hspa": "3G", "gsm": "2G", "edge": "2G"}


@dataclass(frozen=True)
class Readings:
    """What the shell knows; None: the phone has no such thing (or it cannot be read)."""

    wifi: bool | None = None
    wifi_name: str = ""
    bluetooth: bool = False
    dnd: bool = False
    airplane: bool = False
    torch: bool | None = None
    rotate_auto: bool | None = None
    finger_writes: bool = False
    mobile: dict = field(default_factory=dict)  # duoshell's Shell.state["mobile"]


@dataclass(frozen=True)
class Tile:
    """A round icon of the first pull."""

    key: str
    icon: str
    label: str  # the accessible name
    on: bool
    available: bool = True
    accent: bool = False  # amber when on (the pen), else tide


@dataclass(frozen=True)
class SettingTile:
    """A tile of the second pull: a title and what it is set to."""

    key: str
    title: str
    subtitle: str
    on: bool
    available: bool = True
    accent: bool = False


def _on_off(on: bool) -> str:
    return "On" if on else "Off"


def quick_icons(r: Readings) -> list[Tile]:
    return [
        Tile("wifi", "network-wireless-symbolic", "Wi-Fi", bool(r.wifi), r.wifi is not None),
        Tile("bluetooth", "bluetooth-active-symbolic", "Bluetooth", r.bluetooth),
        Tile("dnd", "notifications-disabled-symbolic", "Do not disturb", r.dnd),
        Tile(
            "torch", "display-brightness-symbolic", "Flashlight", bool(r.torch), r.torch is not None
        ),
        Tile(
            "rotate",
            "rotation-allowed-symbolic",
            "Rotation",
            bool(r.rotate_auto),
            r.rotate_auto is not None,
        ),
        Tile("pen", "document-edit-symbolic", "Finger writes", r.finger_writes, accent=True),
    ]


def _data(mobile: dict) -> tuple[str, bool, bool]:
    """(subtitle, on, available) of mobile data."""
    if not mobile.get("present"):
        return "No SIM", False, False
    if mobile.get("state") == "locked":
        return "SIM locked", False, True
    on = mobile.get("data") == "on"
    if not on:
        return "Off", False, True
    return TECH.get((mobile.get("tech") or "").lower(), "On"), True, True


def setting_tiles(r: Readings) -> list[SettingTile]:
    wifi_sub = (r.wifi_name or "On") if r.wifi else ("Off" if r.wifi is not None else "Not here")
    data_sub, data_on, data_ok = _data(r.mobile or {})
    rotate_sub = {True: "Automatic", False: "Locked", None: "Not here"}[r.rotate_auto]
    return [
        SettingTile("wifi", "Wi-Fi", wifi_sub, bool(r.wifi), r.wifi is not None),
        SettingTile("bluetooth", "Bluetooth", _on_off(r.bluetooth), r.bluetooth),
        SettingTile("data", "Mobile data", data_sub, data_on, data_ok),
        SettingTile("airplane", "Airplane mode", _on_off(r.airplane), r.airplane),
        SettingTile("dnd", "Do not disturb", _on_off(r.dnd), r.dnd),
        SettingTile(
            "torch",
            "Flashlight",
            _on_off(bool(r.torch)) if r.torch is not None else "Not here",
            bool(r.torch),
            r.torch is not None,
        ),
        SettingTile(
            "rotate", "Rotation", rotate_sub, bool(r.rotate_auto), r.rotate_auto is not None
        ),
        SettingTile(
            "pen",
            "Pen",
            "Ink anywhere" if r.finger_writes else "Pen only",
            r.finger_writes,
            accent=True,
        ),
    ]


def shade_face(panel: str, panels: tuple, stacked: bool) -> str:
    """Which face the shade shows on `panel` when it comes down over the lit `panels` (the
    layout's roles: side by side left then right, stacked upper then lower). Side by side: the
    notes on the first panel, every setting on the second. Stacked: the controls on the upper
    panel, where the shade starts, and the notifications below them (as the Surface Duo's
    Android did). One panel: the notes; a second pull shows every setting."""
    if len(panels) < 2:
        return "notes"
    settings_on = panels[0] if stacked else panels[-1]
    return "settings" if panel == settings_on else "notes"


def tile_columns(width: int, height: int) -> int:
    """How many setting tiles go across a panel `width` x `height` (logical px): four on a wide
    one (a panel of stacked ones, or one on its side), where two across ran off its bottom; two
    on an upright one."""
    return 4 if width > height > 0 else 2
