# duo-folio

Folio: a dual-screen shell for OpenDuo, inspired by an ink-first home: a
Journal you write on, a Today panel, and one status bar over both panels.
Designed in `docs/superpowers/specs/2026-11-19-folio-slice1-home-design.md`
(slice 1 of five). GTK 4 and gtk4-layer-shell, in Python, like duo-shell.

**Status:** under construction, simulator only. Not tested on a phone, and
not in the phone's image or session.

## Run

```sh
scripts/sim/duo-sim --shell folio     # the desktop simulator with this shell
scripts/sim/duo-sim --shell classic   # the default: duo-shell
```

## Layout

| Path | What |
|---|---|
| `duo-folio` | the entry script (trust, layer-shell preload) |
| `duofolio/` | the package |
| `tests/` | unit tests (`python3 -m unittest discover -s tests`) |

Checks, from this directory: `python3 -m unittest discover -s tests` and
`ruff format --check . && ruff check .` (ruff 0.17.5).
