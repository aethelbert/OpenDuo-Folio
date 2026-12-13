#!/bin/sh
# The extension that asks sites for their phone pages on one screen and their desktop pages across
# both, for Debian's Firefox ESR and Chromium, as root (../install-files.sh runs it; README.md,
# "Browsers"). Each browser takes it from a folder of the system's, for every profile:
#
#   /usr/share/chromium/extensions/duo-web/              (Debian's /etc/chromium.d/extensions)
#   /usr/share/mozilla/extensions/{Firefox}/@duo2-web.xpi
#   /etc/firefox-esr/duo2-web.js                         (so that a profile from before takes it)
#   /usr/local/lib/duo-apps/web-host and each browser's native messaging manifest for it
#
#   install-files.sh [--remove]
set -eu
cd "$(dirname "$0")"
chromium=/usr/share/chromium/extensions/duo-web # its path is its id (host/chromium.json)
firefox='/usr/share/mozilla/extensions/{ec8030f7-c20a-464f-9b0e-13a3a9e97384}/@duo2-web.xpi'
hosts="/etc/chromium/native-messaging-hosts/org.duo2os.web.json
/usr/lib/mozilla/native-messaging-hosts/org.duo2os.web.json"

if [ "${1:-}" = --remove ]; then
    rm -rf "$chromium"
    # shellcheck disable=SC2086 # a list
    rm -f "$firefox" $hosts /etc/firefox-esr/duo2-web.js /usr/local/lib/duo-apps/web-host
    exit 0
fi
install -D -m 0755 host/web-host /usr/local/lib/duo-apps/web-host
install -D -m 0644 host/chromium.json /etc/chromium/native-messaging-hosts/org.duo2os.web.json
install -D -m 0644 host/firefox.json /usr/lib/mozilla/native-messaging-hosts/org.duo2os.web.json
install -D -m 0644 host/firefox-prefs.js /etc/firefox-esr/duo2-web.js

install -d -m 0755 "$chromium"
for f in layout.js page.js background.js; do
    install -m 0644 "extension/$f" "$chromium/$f"
done
install -m 0644 extension/manifest.chromium.json "$chromium/manifest.json"

# an .xpi is a zip; the same files make the same one
install -d -m 0755 "$(dirname "$firefox")"
python3 -I - "$firefox.new" <<'PY'
import sys
import zipfile

names = {"manifest.json": "manifest.firefox.json"}
with zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED) as xpi:
    for name in ("manifest.json", "layout.js", "page.js", "background.js"):
        with open("extension/" + names.get(name, name), "rb") as f:
            xpi.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), f.read())
PY
chmod 0644 "$firefox.new"
mv "$firefox.new" "$firefox"
