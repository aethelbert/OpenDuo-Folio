"""Settings > Android apps: keep Android (Waydroid) running in the
background for the messengers' notifications, or let it pause and stop when
no Android window is open (android.py has the files and who reads them);
Google Play: this Android registered with the owner's Google account, the
steps Waydroid's documentation gives for a terminal as two buttons."""

from gi.repository import Adw, Gio, GLib, Gtk

from . import android, system
from .main import Page, _, inform, run_async, set_quietly, switch_row

CONTAINER = ("id.waydro.Container", "/ContainerManager", "id.waydro.ContainerManager")


class AndroidPage(Page):
    icon = "phone-symbolic"
    title = _("Android apps")

    def build(self):
        g = self.group(
            _("In the background"),
            _(
                "Off: a few minutes after you close the last Android window, Android is paused and "
                "uses no battery; its next app opens at once. After an hour (sooner when memory runs "
                "short) it is stopped, and the next app waits for it to start. Until you open one, "
                "its apps get no messages and show no notifications."
            ),
        )
        self.keep = switch_row(
            _("Keep Android apps running in the background"),
            _(
                "For notifications from messengers. Uses more battery: Android stays in memory and "
                "wakes the phone for its own timers, also while it sleeps"
            ),
            on_toggle=self.toggle,
        )
        g.add(self.keep)
        g = self.group(
            None, _("After a restart, Android starts with the first Android app you open.")
        )
        self.now = Adw.ActionRow(title=_("Android now"))
        g.add(self.now)
        g = self.group(
            _("Google Play"),
            _(
                "Google does not know this Android, so signing in or the Play Store may say that the "
                "device is not certified. Registering it with your Google account ends that."
            ),
        )
        self.register = self.step(
            g,
            _("1. Register with Google"),
            _(
                "Copies this Android's number and opens Google's page: sign in there, paste the "
                "number and confirm"
            ),
            _("Open"),
            self.register_clicked,
        )
        self.restart = self.step(
            g,
            _("2. Restart Android"),
            _("A few minutes later. Open Android apps are closed"),
            _("Restart"),
            self.restart_clicked,
        )
        g = self.group(
            None,
            _(
                "Apps that insist on a certified phone (Google Wallet, many banks, some games and work "
                "apps) go on refusing, registered or not: they ask for proof of a locked phone with its "
                "maker's Android, which this one is not."
            ),
        )

    def step(self, group, title, subtitle, label, clicked):
        row = Adw.ActionRow(use_markup=False, title=title, subtitle=subtitle)
        button = Gtk.Button(label=label, valign=Gtk.Align.CENTER)
        button.connect("clicked", lambda _b: clicked())
        row.add_suffix(button)
        row.set_activatable_widget(button)
        group.add(row)
        return button

    def register_clicked(self):
        self.register.set_sensitive(False)

        def done(_ok, out):
            self.register.set_sensitive(True)
            number = android.google_number(out)
            if number is None:
                inform(
                    self.window,
                    _("No number yet"),
                    _(
                        "Google gives this Android its number when the Play Store first runs. Open "
                        "the Play Store, wait a minute, then come back here. An Android without "
                        "Google's apps has none."
                    ),
                )
                return
            self.get_clipboard().set(number)
            self.toast(_("Number copied: paste it on Google's page"))
            self.open_page(android.REGISTER_URL)

        run_async(["sudo", "-n", system.HELPER, "android-id"], done)

    def open_page(self, url):
        try:
            Gio.AppInfo.launch_default_for_uri(url, None)
        except GLib.Error as e:
            self.toast(_("Could not open the browser: %s") % e.message)

    def restart_clicked(self):
        def done(ok, _out):
            self.toast(
                _("Android starts again with the next Android app you open")
                if ok
                else _("Android could not be stopped")
            )
            self.show_state()

        run_async(android.STOP_SESSION, done)

    def shown(self):
        set_quietly(self.keep, android.keep_running())
        self.every(5, self.show_state)

    def show_state(self):
        self.now.set_subtitle(
            {
                "stopped": _("Not running"),
                "paused": _("Paused: no notifications"),
                "running": _("Running"),
            }[android.state()]
        )

    def toggle(self, on):
        try:
            android.set_keep_running(on)
        except OSError as e:
            self.toast(_("Could not save: %s") % e)
            set_quietly(self.keep, android.keep_running())
            return
        if on and android.state() == "paused":
            self.unfreeze()

    def unfreeze(self):
        """Paused by Waydroid (its container manager runs, so nothing is
        activated by this): wake it now instead of at the next app."""
        try:
            bus = Gio.bus_get_sync(Gio.BusType.SYSTEM, None)
        except GLib.Error:
            return

        def done(b, res):
            try:
                b.call_finish(res)
            except GLib.Error:
                self.toast(_("Android wakes with the next Android app you open"))
            self.show_state()

        bus.call(*CONTAINER, "Unfreeze", None, None, Gio.DBusCallFlags.NONE, 10000, None, done)
