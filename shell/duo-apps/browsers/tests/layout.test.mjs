// What the browsers ask for, without a browser: node --test shell/duo-apps/browsers/tests/
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const here = new URL("../extension/", import.meta.url);
const read = (name) => readFileSync(new URL(name, here), "utf8");
vm.runInThisContext(read("layout.js"));
const duo = globalThis.duoLayout;

const FIREFOX = "Mozilla/5.0 (X11; Linux aarch64; rv:153.0) Gecko/20100101 Firefox/153.0";
const CHROMIUM =
  "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/156.0.0.0 Safari/537.36";

test("a phone's name with this browser's own version", () => {
  assert.equal(
    duo.phone(FIREFOX),
    "Mozilla/5.0 (Android 15; Mobile; rv:153.0) Gecko/153.0 Firefox/153.0",
  );
  assert.equal(
    duo.phone(CHROMIUM),
    "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) " +
      "Chrome/156.0.0.0 Mobile Safari/537.36",
  );
});

test("duo-wc says which window is spanned, its size does not", () => {
  // stacked and typed in: one panel high for now, spanning all the same
  const typing = { width: 757, height: 538 };
  const report = { windows: [{ title: "News - Chromium", wide: true }] };
  assert.equal(duo.isWide(typing, "News", report), true);
  // two windows, told apart by the page's title
  const two = {
    windows: [
      { title: "News — Mozilla Firefox", wide: true },
      { title: "Kites — Mozilla Firefox", wide: false },
    ],
  };
  assert.equal(duo.isWide(typing, "Kites", two), false);
  // a title that changes just now: the front one's
  assert.equal(duo.isWide(typing, "Something else", two), true);
});

test("without duo-wc the window's size has to do", () => {
  for (const report of [null, { windows: [] }]) {
    assert.equal(duo.isWide({ width: 538, height: 693 }, "x", report), false);
    assert.equal(duo.isWide({ width: 757, height: 538 }, "x", report), false);
    assert.equal(duo.isWide({ width: 1102, height: 693 }, "x", report), true);
    assert.equal(duo.isWide({ width: 693, height: 1102 }, "x", report), true);
  }
});

test("a desktop page is laid out at least 1024 wide", () => {
  assert.equal(duo.zoom(1102, true), 1);
  const stacked = duo.zoom(693, true);
  assert.ok(stacked < 0.68 && 693 / stacked >= 1024, String(stacked));
  assert.equal(duo.zoom(100, true), 0.5);
  assert.equal(duo.zoom(538, false), 1);
});

test("the zoom follows the layout, but never the user's own", () => {
  // is, given here before, wanted, the browser's default
  assert.equal(duo.rezoom(1, undefined, 0.67, 1), 0.67);
  assert.equal(duo.rezoom(0.67, 0.67, 1, 1), 1, "back on one panel");
  assert.equal(duo.rezoom(0.67, 0.67, 0.67, 1), null, "as it is to be");
  assert.equal(duo.rezoom(1.2, undefined, 0.67, 1), null, "the user's own");
  assert.equal(duo.rezoom(0.9, 0.67, 1, 1), null, "the user's own since");
  assert.equal(duo.rezoom(1, undefined, 1, 1), null);
  assert.equal(duo.rezoom(0.67000002, 0.67, 1, 1), 1, "near enough: a float's");
  // a browser set to another zoom for all pages
  assert.equal(duo.rezoom(1.1, undefined, 1, 1.1), null);
  assert.equal(duo.rezoom(0.67, 0.67, 1, 1.1), 1.1);
});

test("a page that does not fit is loaded again, once, and never with work in it", () => {
  const page = { phone: false, typed: false };
  assert.equal(duo.stale(page, false, undefined), true, "a desktop page, to be the phone's");
  assert.equal(duo.stale(page, true, undefined), false);
  assert.equal(duo.stale({ phone: true, typed: false }, true, false), true);
  assert.equal(duo.stale({ phone: false, typed: true }, false, undefined), false, "typed in");
  assert.equal(duo.stale(page, false, false), false, "it was, and will not change");
  assert.equal(duo.stale(undefined, false, undefined), false, "no page of a site");
});

test("on one panel every site sees a phone but those switched to the desktop", () => {
  const rules = duo.rules(false, "PHONE", { "news.example": true, "kites.example": false }, true);
  assert.equal(rules.length, 1);
  const { condition, action } = rules[0];
  assert.deepEqual(condition.excludedRequestDomains, ["news.example"]);
  assert.equal(condition.requestDomains, undefined);
  assert.ok(condition.resourceTypes.includes("main_frame"));
  const asked = Object.fromEntries(action.requestHeaders.map((h) => [h.header, h.value]));
  assert.deepEqual(asked, {
    "user-agent": "PHONE",
    "sec-ch-ua-mobile": "?1",
    "sec-ch-ua-platform": '"Android"',
  });
  // Firefox sends no client hints
  assert.equal(duo.rules(false, "PHONE", {}, false)[0].action.requestHeaders.length, 1);
  assert.equal(duo.rules(false, "PHONE", {}, false)[0].condition.excludedRequestDomains, undefined);
});

test("spanned only the sites switched to the phone's do", () => {
  assert.deepEqual(duo.rules(true, "PHONE", { "news.example": true }, true), []);
  const rules = duo.rules(true, "PHONE", { "kites.example": false }, true);
  assert.deepEqual(rules[0].condition.requestDomains, ["kites.example"]);
});

test("the page is told the same as the server", () => {
  assert.deepEqual(duo.scripts(false, { "news.example": true }), {
    matches: ["<all_urls>"],
    excludeMatches: ["*://*.news.example/*"],
  });
  assert.deepEqual(duo.scripts(true, { "kites.example": false }), {
    matches: ["*://*.kites.example/*"],
  });
  assert.equal(duo.scripts(true, {}), null);
});

test("the button switches a site, and back to automatic", () => {
  assert.equal(duo.site("https://www.news.example/a?b"), "news.example");
  assert.equal(duo.site("about:config"), null);
  // a site's phone address is the same site: switched alone, the two would send one to and fro
  assert.equal(duo.site("https://m.news.example/a"), "news.example");
  assert.equal(duo.wants({ "news.example": true }, "https://m.news.example/", false), true);
  const once = duo.switched({}, "news.example", false);
  assert.deepEqual(once, { "news.example": true });
  assert.equal(duo.wants(once, "https://news.example/", false), true);
  assert.equal(duo.wants(once, "https://shop.news.example/", false), true);
  assert.equal(duo.wants(once, "https://oldnews.example/", false), false);
  assert.deepEqual(duo.switched(once, "news.example", false), {});
});

test("the script in the page shows a phone and leaves nothing behind", () => {
  class Navigator {
    get userAgent() {
      return CHROMIUM;
    }
    get appVersion() {
      return CHROMIUM.slice(8);
    }
  }
  class NavigatorUAData {
    get mobile() {
      return false;
    }
    get platform() {
      return "Linux";
    }
    getHighEntropyValues() {
      return Promise.resolve({ platform: "Linux", mobile: false, architecture: "arm" });
    }
  }
  const page = vm.createContext({ Navigator, NavigatorUAData, navigator: new Navigator() });
  vm.runInContext(read("layout.js"), page);
  vm.runInContext(read("page.js"), page);
  assert.match(page.navigator.userAgent, /Android 10; K.* Mobile Safari/);
  assert.match(page.navigator.appVersion, /^5\.0 \(Linux; Android/);
  const hints = new NavigatorUAData();
  assert.deepEqual([hints.mobile, hints.platform], [true, "Android"]);
  assert.equal(vm.runInContext("typeof duoLayout", page), "undefined");
  return hints.getHighEntropyValues([]).then((all) => {
    assert.deepEqual([all.platform, all.mobile], ["Android", true]);
  });
});

test("both browsers get the same extension", () => {
  const chromium = JSON.parse(read("manifest.chromium.json"));
  const firefox = JSON.parse(read("manifest.firefox.json"));
  assert.equal(chromium.version, firefox.version);
  assert.equal(chromium.name, firefox.name);
  const common = (m) => m.permissions.filter((p) => p !== "<all_urls>").sort();
  assert.deepEqual(common(chromium), common(firefox));
  assert.deepEqual(firefox.background.scripts, ["layout.js", "background.js"]);
});
