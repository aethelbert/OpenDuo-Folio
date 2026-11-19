"""The shade's quick tiles (pure): what they show, from the classic shell's state."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Tile:
    key: str  # wifi, bluetooth, dnd, airplane
    label: str
    icon: str
    on: bool
    available: bool = True


def tiles(state: dict, wifi_on: bool | None) -> list[Tile]:
    """`state` is duoshell's Shell.state; `wifi_on` the WiFi radio (None: no rfkill switch)."""
    return [
        Tile(
            "wifi",
            "Wi-Fi",
            "network-wireless-symbolic",
            bool(wifi_on),
            wifi_on is not None,
        ),
        Tile("bluetooth", "Bluetooth", "bluetooth-active-symbolic", bool(state.get("bluetooth"))),
        Tile("dnd", "Do not disturb", "notifications-disabled-symbolic", bool(state.get("dnd"))),
        Tile("airplane", "Airplane mode", "airplane-mode-symbolic", bool(state.get("airplane"))),
    ]
