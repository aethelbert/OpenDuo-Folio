// Which layout a page gets: the phone's on one panel, the desktop's spanned (the owner, 2026-12-13).
// Only decisions here, no browser: background.js carries them out, page.js uses phone().
//
// "sites" is what the toolbar button switched: site -> true (desktop) or false (phone).
globalThis.duoLayout = {
  // A desktop page is laid out at least this wide (CSS px): what most sites call a desktop.
  DESKTOP: 1024,
  // A window larger than one panel (757 logical px at its longest) spans, for want of duo-wc's word.
  PANEL: 800,

  // This browser's name for itself (its User-Agent) as it has it on a phone.
  phone(agent) {
    const firefox = agent.match(/rv:([\d.]+)\).* Firefox\/([\d.]+)/);
    if (firefox) {
      const [, rv, version] = firefox;
      return `Mozilla/5.0 (Android 15; Mobile; rv:${rv}) Gecko/${rv} Firefox/${version}`;
    }
    return agent
      .replace(/\([^)]*\)/, "(Linux; Android 10; K)")
      .replace(/ (Chrome\/[\d.]+) Safari/, " $1 Mobile Safari");
  },

  // Whether the window `win`, showing a page titled `title`, has room for a desktop page. duo-wc's
  // `report` knows (compositor/duo-wc/src/webhost.rs: stacked, the keyboard holds a spanning window
  // on one panel while one types); a window's title starts with its page's.
  isWide(win, title, report) {
    const known = report?.windows ?? [];
    if (known.length) {
      const own = title && known.find((w) => w.title.startsWith(title));
      return (own || known[0]).wide;
    }
    return Math.max(win.width, win.height) > this.PANEL;
  },

  // The zoom at which a desktop page fits a window `width` wide.
  zoom(width, wide) {
    if (!wide || width >= this.DESKTOP) {
      return 1;
    }
    return Math.max(0.5, Math.floor((width / this.DESKTOP) * 100) / 100);
  },

  // What to zoom a page to that is at `is`, where `given` was set here before, `want` is wanted
  // and `usual` is the browser's own; null: leave it (it is right, or the user's own).
  rezoom(is, given, want, usual) {
    const same = (a, b) => Math.abs(a - b) < 0.005;
    const to = want === 1 ? usual : want;
    const ours = same(is, usual) || (given !== undefined && same(is, given));
    return ours && !same(is, to) ? to : null;
  },

  // Whether to load a page again that is to be the desktop's (`want`): `page` is what it says
  // (shown as a phone's, something typed there), `last` what it was loaded again for before.
  stale(page, want, last) {
    return page !== undefined && page.phone === want && !page.typed && last !== want;
  },

  // The site of an address, as the button switches it (its phone address, m.x, is the same site:
  // either sends one to the other); null where there is none.
  site(url) {
    const at = /^https?:\/\/(?:(?:www|m|mobile)\.)?([^/:?#]+)/.exec(url ?? "");
    return at && at[1].toLowerCase();
  },

  // Whether `url` is to be the desktop's.
  wants(sites, url, wide) {
    for (let site = this.site(url); site; site = site.includes(".") && site.replace(/^[^.]*\./, "")) {
      if (Object.hasOwn(sites, site)) {
        return sites[site];
      }
    }
    return wide;
  },

  // `sites` after the button: `site` as it is not now; automatic again where that is the same.
  switched(sites, site, wide) {
    const next = !this.wants(sites, `https://${site}/`, wide);
    const { [site]: _, ...rest } = sites;
    return next === wide ? rest : { ...rest, [site]: next };
  },

  // The sites switched to the desktop (true) or the phone (false).
  chosen(sites, desktop) {
    return Object.keys(sites)
      .filter((site) => sites[site] === desktop)
      .sort();
  },

  // The request rules (declarativeNetRequest) that show servers a phone, `agent`.
  rules(wide, agent, sites, hints) {
    const phones = this.chosen(sites, false);
    const desktops = this.chosen(sites, true);
    if (wide && !phones.length) {
      return [];
    }
    const set = (header, value) => ({ header, operation: "set", value });
    const requestHeaders = [set("user-agent", agent)];
    if (hints) {
      requestHeaders.push(set("sec-ch-ua-mobile", "?1"), set("sec-ch-ua-platform", '"Android"'));
    }
    const condition = { resourceTypes: ["main_frame", "sub_frame", "xmlhttprequest", "script", "other"] };
    if (wide) {
      condition.requestDomains = phones;
    } else if (desktops.length) {
      condition.excludedRequestDomains = desktops;
    }
    return [{ id: 1, priority: 1, action: { type: "modifyHeaders", requestHeaders }, condition }];
  },

  // Where page.js runs, which shows the pages' own scripts the same; null: nowhere.
  scripts(wide, sites) {
    const patterns = (list) => list.map((site) => `*://*.${site}/*`);
    const phones = this.chosen(sites, false);
    const desktops = this.chosen(sites, true);
    if (wide) {
      return phones.length ? { matches: patterns(phones) } : null;
    }
    const all = { matches: ["<all_urls>"] };
    return desktops.length ? { ...all, excludeMatches: patterns(desktops) } : all;
  },
};
