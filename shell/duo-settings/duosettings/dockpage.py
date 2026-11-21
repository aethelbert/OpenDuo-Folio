"""Settings > Dock & apps: Folio's app drawer (duo-wc's own: its grid in each posture, the
icons' size, names and shape) and which apps it shows (hidden ones are still found by search).
The pinned apps are set on the dock itself (hold an icon). Everything goes into the file duo-wc
reads when the dock next comes up (dockprefs)."""

from gi.repository import Adw, Gio

from . import dockprefs
from .main import Page, _, combo_row, select_quietly, set_quietly, switch_row


def _spin(title, low, high, on_change):
    row = Adw.SpinRow.new_with_range(low, high, 1)
    row.set_title(title)
    row._quiet = False

    def changed(r, _pspec):
        if not r._quiet:
            on_change(int(r.get_value()))

    row.connect("notify::value", changed)
    return row


def _spin_quietly(row, value):
    row._quiet = True
    row.set_value(value)
    row._quiet = False


def installed_apps():
    """(desktop ID, name) of the apps the drawer can show, A to Z."""
    apps = [
        (a.get_id(), a.get_display_name())
        for a in Gio.AppInfo.get_all()
        if a.should_show() and a.get_id()
    ]
    return sorted(apps, key=lambda a: (a[1] or "").lower())


class DockPage(Page):
    icon = "view-app-grid-symbolic"
    title = _("Dock & apps")

    def build(self):
        g = self.group(_("Dock"), _("A swipe in from the bottom edge brings it on that screen."))
        self.always = switch_row(
            _("Always show the dock"),
            _("Over the apps, on each screen"),
            on_toggle=lambda on: dockprefs.update(always=on),
        )
        g.add(self.always)
        self.grid_rows = {}
        for name, title, subtitle in (
            (
                "stacked",
                _("App drawer, stacked"),
                _("Screens one above the other: rows are what fits"),
            ),
            ("side", _("App drawer, side by side"), _("Screens side by side, or one screen")),
        ):
            g = self.group(title, subtitle)
            columns = _spin(
                _("Icons across"),
                dockprefs.MIN_COLUMNS,
                dockprefs.MAX_COLUMNS,
                lambda v, n=name: self.set_grid(n, columns=v),
            )
            rows = _spin(
                _("Rows"),
                dockprefs.MIN_ROWS,
                dockprefs.MAX_ROWS,
                lambda v, n=name: self.set_grid(n, rows=v),
            )
            g.add(columns)
            g.add(rows)
            self.grid_rows[name] = (columns, rows)

        g = self.group(_("Icons"))
        self.size = combo_row(
            _("Size"),
            [_(n) for _v, n in dockprefs.SIZES],
            on_select=lambda i: dockprefs.update(icon_size=dockprefs.SIZES[i][0]),
        )
        self.labels = switch_row(
            _("Names under the icons"), on_toggle=lambda on: dockprefs.update(labels=on)
        )
        self.shape = combo_row(
            _("Shape"),
            [_(n) for _v, n in dockprefs.SHAPES],
            on_select=lambda i: dockprefs.update(shape=dockprefs.SHAPES[i][0]),
        )
        for row in (self.size, self.labels, self.shape):
            g.add(row)

        self.apps_group = self.group(
            _("Apps in the drawer"),
            _("An app switched off here is left out of the drawer; search still finds it."),
        )
        self.app_rows = {}
        for app_id, name in installed_apps():
            row = switch_row(name, on_toggle=lambda on, a=app_id: self.set_shown(a, on))
            self.apps_group.add(row)
            self.app_rows[app_id] = row
        self.refresh()

    def shown(self):
        self.refresh()

    def set_grid(self, name, columns=None, rows=None):
        current = dockprefs.load()[name]
        value = (
            columns if columns is not None else current[0],
            rows if rows is not None else current[1],
        )
        dockprefs.update(**{name: value})

    def set_shown(self, app_id, on):
        hidden = [h for h in dockprefs.load()["hidden"] if h != app_id]
        if not on:
            hidden.append(app_id)
        dockprefs.update(hidden=hidden)

    def refresh(self):
        p = dockprefs.load()
        set_quietly(self.always, p["always"])
        for name, (columns, rows) in self.grid_rows.items():
            _spin_quietly(columns, p[name][0])
            _spin_quietly(rows, p[name][1])
        sizes = [v for v, _n in dockprefs.SIZES]
        shapes = [v for v, _n in dockprefs.SHAPES]
        select_quietly(self.size, sizes.index(p["icon_size"]))
        set_quietly(self.labels, p["labels"])
        select_quietly(self.shape, shapes.index(p["shape"]))
        for app_id, row in self.app_rows.items():
            set_quietly(row, app_id not in p["hidden"])
