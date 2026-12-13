"""Settings > Buttons: what the power button pressed twice does, while the phone is open and while
it is shut (two settings), and what the buttons do besides. The keys are duo-wc's
(compositor/duo-wc/src/powerkeys.rs): the choices go into duo-wc.conf through `duo-settings-helper
wc-conf`, which applies them at once, and are read back from duo-wc's state (buttons.current)."""

from gi.repository import Adw

from . import buttons, system
from .dockpage import installed_apps
from .main import Page, _, combo_row, run_async, select_quietly


class ButtonsPage(Page):
    icon = "system-shutdown-symbolic"
    title = _("Buttons")

    def build(self):
        self.words = dict(buttons.DEFAULTS)
        self.apps = installed_apps()
        g = self.group(
            _("Power button pressed twice"),
            _(
                "Two quick presses. The second setting is for the phone folded shut, screens inside."
            ),
        )
        self.open_row = combo_row(
            _("While the phone is open"),
            [_(title) for _w, title in buttons.OPEN],
            on_select=self.pick_open,
        )
        g.add(self.open_row)
        self.app_row = combo_row(
            _("App"),
            [_("Choose an app")] + [name or app_id for app_id, name in self.apps],
            on_select=self.pick_app,
        )
        g.add(self.app_row)
        self.shut_row = combo_row(
            _("While the phone is shut"),
            [_(title) for _w, title in buttons.SHUT],
            on_select=lambda i: self.save("shut", buttons.SHUT[i][0]),
        )
        g.add(self.shut_row)

        g = self.group(_("Other presses"))
        for keys, what in (
            (
                _("Power and volume down"),
                _("Screenshot of what the screens show, with a card to write on it or delete it"),
            ),
            (_("Power, held"), _("Power menu: lock, screenshot, restart, power off")),
        ):
            g.add(Adw.ActionRow(use_markup=False, title=keys, subtitle=what))
        self.refresh()

    def shown(self):
        self.refresh()

    def refresh(self):
        self.show_words(buttons.current(system.wc_state(), system.wc_conf()))

    def show_words(self, words):
        self.words = words
        select_quietly(self.open_row, buttons.index(buttons.OPEN, words["open"]))
        select_quietly(self.shut_row, buttons.index(buttons.SHUT, words["shut"]))
        app = buttons.app_of(words["open"])
        ids = [app_id for app_id, _name in self.apps]
        select_quietly(self.app_row, ids.index(app) + 1 if app in ids else 0)
        self.app_row.set_visible(app is not None)
        missing = words["open"] == "camera" and not any(c in ids for c in buttons.CAMERAS)
        self.open_row.set_subtitle(_("No camera app is installed yet") if missing else "")

    def pick_open(self, i):
        word = buttons.OPEN[i][0]
        # "An app" is saved once the app is chosen, in the row that comes for it
        self.app_row.set_visible(word == buttons.APP)
        if word != buttons.APP:
            self.save("open", word)
        else:
            self.open_row.set_subtitle("")

    def pick_app(self, i):
        word = buttons.app_word(self.apps[i - 1][0]) if i > 0 else None
        if word is not None:
            self.save("open", word)
        elif i > 0:
            self.toast(_("This app cannot be started with the button"))
            self.refresh()

    def save(self, which, word):
        def done(ok, _o):
            if ok:
                self.show_words({**self.words, which: word})
            else:
                self.toast(_("Could not save the setting"))
                self.refresh()

        run_async(["sudo", "-n", system.HELPER, "wc-conf", buttons.KEYS[which], word], done)
