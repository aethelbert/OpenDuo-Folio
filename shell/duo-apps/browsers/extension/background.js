// The phone's pages on one panel, the desktop's spanned: what layout.js decides, carried out.
//
// - duo-wc says which of this browser's windows are spanned (the native helper, webhost.rs).
// - One layout is in force at a time, the front window's: servers are asked for it by a request
//   rule, pages are shown it by page.js. Both are kept by the browser, so the first page after a
//   start has them too.
// - A desktop page in a window narrower than one (stacked) is zoomed out until it fits.
// - When the layout changes, the page in front is loaded again for it, unless something was typed
//   there, it plays, or it answers a form; then at its next load.
"use strict";
if (typeof importScripts === "function") {
  importScripts("layout.js");
}
const api = globalThis.browser ?? globalThis.chrome;
const button = api.action ?? api.browserAction;
const duo = globalThis.duoLayout;
const phone = duo.phone(navigator.userAgent);

let report = null; // duo-wc's last word
let sites = null; // what the button switched
let wide = null; // the layout in force
let zooms = null; // site -> the zoom given here
const renewed = new Map(); // tab -> what its page was last loaded again for
const posted = new Set(); // tabs whose page answers a form: not loaded again

// -- one thing after the other: every cause ends in a look at how things are --
let again = null;
let work = Promise.resolve();
function look(wait = 0) {
  clearTimeout(again);
  again = setTimeout(() => {
    work = work.then(settle).catch((e) => console.warn("duo:", e));
  }, wait);
}

async function settle() {
  if (!sites) {
    const kept = await api.storage.local.get(["sites", "zooms"]);
    sites = kept.sites ?? {};
    zooms = kept.zooms ?? {};
  }
  const all = await api.windows.getAll({ populate: true, windowTypes: ["normal"] });
  const last = await api.windows.getLastFocused().catch(() => null);
  const win = all.find((w) => w.id === last?.id) ?? all[0];
  const tab = win?.tabs.find((t) => t.active);
  if (!tab) {
    return;
  }
  const now = duo.isWide(win, tab.title, report);
  if (now !== wide) {
    wide = now;
    await ask();
  }
  await fit(win, tab);
  await renew(tab);
  await name(tab);
}

// What servers and pages are shown from now on.
async function ask() {
  await api.declarativeNetRequest.updateDynamicRules({
    removeRuleIds: [1],
    addRules: duo.rules(wide, phone, sites, !phone.includes("Firefox/")),
  });
  if ((await api.scripting.getRegisteredContentScripts({ ids: ["phone"] })).length) {
    await api.scripting.unregisterContentScripts({ ids: ["phone"] });
  }
  const where = duo.scripts(wide, sites);
  if (where) {
    await api.scripting.registerContentScripts([
      {
        id: "phone",
        js: ["layout.js", "page.js"],
        runAt: "document_start",
        allFrames: true,
        world: "MAIN",
        ...where,
      },
    ]);
  }
}

// The zoom belongs to the site (Firefox knows no other): kept, to be taken back on one panel.
async function fit(win, tab) {
  const site = duo.site(tab.url);
  if (!site) {
    return;
  }
  const want = duo.zoom(win.width, duo.wants(sites, tab.url, wide));
  const usual = (await api.tabs.getZoomSettings(tab.id)).defaultZoomFactor ?? 1;
  const to = duo.rezoom(await api.tabs.getZoom(tab.id), zooms[site], want, usual);
  if (to === null) {
    return;
  }
  if (want === 1) {
    delete zooms[site];
  } else {
    zooms[site] = to;
  }
  await api.storage.local.set({ zooms });
  await api.tabs.setZoom(tab.id, to);
}

// In the page: whether it was shown a phone, and whether something is typed there.
function lookAtPage() {
  const fields = [...document.querySelectorAll("input, textarea")];
  const text = (f) => !["hidden", "submit", "button", "reset", "image"].includes(f.type);
  return {
    phone: /Android/.test(navigator.userAgent),
    typed:
      document.activeElement?.isContentEditable === true ||
      fields.some((f) => text(f) && (f.value !== f.defaultValue || f.checked !== f.defaultChecked)),
  };
}

async function renew(tab) {
  if (!duo.site(tab.url) || tab.audible || posted.has(tab.id) || tab.status === "loading") {
    return;
  }
  const want = duo.wants(sites, tab.url, wide);
  const [page] = await api.scripting
    .executeScript({ target: { tabId: tab.id }, world: "MAIN", func: lookAtPage })
    .catch(() => []); // a page no extension may look at (the browser's own store)
  if (duo.stale(page?.result ?? undefined, want, renewed.get(tab.id))) {
    renewed.set(tab.id, want);
    await api.tabs.reload(tab.id);
  } else if (page?.result && page.result.phone !== want) {
    renewed.delete(tab.id); // as it is to be: a later change counts again
  }
}

// The phone's two panels, the ones the page is for filled in.
function icon(desktop) {
  const size = 48;
  const draw = new OffscreenCanvas(size, size).getContext("2d");
  draw.lineWidth = 4;
  draw.strokeStyle = draw.fillStyle = "#3B8EEA"; // seen on a light bar and a dark one
  for (const [x, filled] of [[4, true], [27, desktop]]) {
    draw.beginPath();
    draw.roundRect(x, 8, 17, 32, 3);
    draw.stroke();
    if (filled) {
      draw.fill();
    }
  }
  return draw.getImageData(0, 0, size, size);
}

async function name(tab) {
  const desktop = duo.wants(sites, tab.url, wide);
  await button.setIcon({ imageData: icon(desktop) });
  await button.setTitle({ title: desktop ? "Desktop site: tap for the phone's" : "Phone site: tap for the desktop's" });
}

button.onClicked.addListener((tab) => {
  const site = duo.site(tab.url);
  if (!site || wide === null) {
    return;
  }
  sites = duo.switched(sites, site, wide);
  work = work
    .then(() => api.storage.local.set({ sites }))
    .then(ask)
    .then(() => api.tabs.reload(tab.id))
    .catch((e) => console.warn("duo:", e));
});

// -- duo-wc --
let tries = 0;
function connect() {
  const port = api.runtime.connectNative("org.duo2os.web");
  port.onMessage.addListener((m) => {
    tries = 0;
    report = m;
    look(300); // the window has its new size by then, and a drag has settled
  });
  port.onDisconnect.addListener(() => {
    void (port.error ?? api.runtime.lastError);
    report = null;
    if (++tries < 5) {
      setTimeout(connect, 3000 * tries);
    }
  });
}

// -- what else changes it --
api.webRequest.onBeforeRequest.addListener(
  (r) => {
    posted[r.method === "GET" ? "delete" : "add"](r.tabId);
  },
  { urls: ["http://*/*", "https://*/*"], types: ["main_frame"] },
);
api.tabs.onUpdated.addListener((_, change) => {
  if (change.status) {
    look();
  }
});
api.tabs.onActivated.addListener(() => look());
api.tabs.onRemoved.addListener((id) => {
  renewed.delete(id);
  posted.delete(id);
});
api.windows.onFocusChanged.addListener(() => look(100));
api.windows.onBoundsChanged?.addListener(() => look(300));
api.runtime.onStartup.addListener(() => {}); // what starts this with the browser
connect();
look(1000); // duo-wc's first word comes sooner, and settles it
