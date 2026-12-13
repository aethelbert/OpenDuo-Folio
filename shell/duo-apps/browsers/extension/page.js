// In a page that is to be the phone's, before its own scripts: they are shown the phone the server
// was (background.js). layout.js ran just before this, in the page too: nothing of it stays.
(() => {
  const agent = duoLayout.phone(navigator.userAgent);
  delete globalThis.duoLayout;
  const show = (of, name, value) => {
    if (of && name in of.prototype) {
      Object.defineProperty(of.prototype, name, { get: () => value, configurable: true, enumerable: true });
    }
  };
  show(globalThis.Navigator, "userAgent", agent);
  show(globalThis.Navigator, "appVersion", agent.replace(/^Mozilla\//, ""));
  const hints = globalThis.NavigatorUAData;
  if (hints) {
    const asked = hints.prototype.getHighEntropyValues;
    show(hints, "mobile", true);
    show(hints, "platform", "Android");
    hints.prototype.getHighEntropyValues = function getHighEntropyValues(names) {
      return asked.call(this, names).then((all) => ({ ...all, mobile: true, platform: "Android" }));
    };
  }
})();
