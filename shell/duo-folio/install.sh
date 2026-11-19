#!/bin/bash
# Install Folio (shell/duo-folio) on the phone over the network (scripts/lib/remote.sh).
#
#   ./install.sh            copy Folio and the packages it needs; does NOT switch to it
#   ./install.sh enable     the next shell start is Folio (creates /etc/duo2/folio), the
#                           Folio look for every app (duo-folio-theme apply, the GUI user's),
#                           and the running shell is restarted
#   ./install.sh disable    back to duo-shell (removes the flag file, duo-folio-theme remove),
#                           shell restarted
#   ./install.sh status     what is installed and enabled
#
# On the phone: /usr/local/lib/duo-folio/{duo-folio,duofolio/}, /usr/local/bin/duo-folio.
# The session is not touched: it starts `duo-shell`, which becomes duo-folio while the flag
# file exists (duoshell/shellpick.py); three starts within three minutes and it stays
# duo-shell until the next boot. Folio runs on duo-shell's modules: install shell/duo-shell
# first (or at the same time: ./install.sh needs its newer files, see shell/duo-shell/install.sh).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=../../scripts/lib/remote.sh
. "$here/../../scripts/lib/remote.sh"

packages="fonts-manrope python3-gi python3-gi-cairo python3-cairo gir1.2-gtk-4.0
gir1.2-gtk4layershell-1.0 libgtk4-layer-shell0 gir1.2-gdkpixbuf-2.0 gir1.2-pango-1.0"

restart_shell() {
    # shellcheck disable=SC2016 # expanded on the phone
    duo2_ssh 'pid=$(cat /run/duo-wc/duo-shell.pid 2>/dev/null || true)
if [ -n "$pid" ] && sudo kill -0 "$pid" 2>/dev/null; then
    sudo kill "$pid" && echo "restarted the running shell (pid $pid)"
fi'
}

case ${1:-install} in
install)
    stage=$(duo2_stage duo-folio)
    duo2_ssh "rm -rf $stage && mkdir -p $stage/duofolio"
    duo2_scp "$here/duo-folio" "$here/duo-folio-theme" "$DUO2_HOST:$stage/"
    duo2_scp "$here"/duofolio/*.py "$DUO2_HOST:$stage/duofolio/"
    # shellcheck disable=SC2086 # the splitting is the point
    plist=$(printf '%s ' $packages)
    duo2_ssh "set -eu
missing=
for p in $plist; do
    dpkg -s \$p >/dev/null 2>&1 || missing=\"\$missing \$p\"
done
if [ -n \"\$missing\" ]; then
    sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends \$missing
fi
cd $stage
sudo rm -rf /usr/local/lib/duo-folio.new
sudo install -d /usr/local/lib/duo-folio.new/duofolio
sudo install -m 0755 duo-folio duo-folio-theme /usr/local/lib/duo-folio.new/
sudo install -m 0644 duofolio/*.py /usr/local/lib/duo-folio.new/duofolio/
sudo rm -rf /usr/local/lib/duo-folio.old
[ -d /usr/local/lib/duo-folio ] && sudo mv /usr/local/lib/duo-folio /usr/local/lib/duo-folio.old
sudo mv /usr/local/lib/duo-folio.new /usr/local/lib/duo-folio
sudo rm -rf /usr/local/lib/duo-folio.old
sudo ln -sf /usr/local/lib/duo-folio/duo-folio /usr/local/bin/duo-folio
sudo ln -sf /usr/local/lib/duo-folio/duo-folio-theme /usr/local/bin/duo-folio-theme
rm -rf $stage
if [ -e /etc/duo2/folio ]; then
    echo 'installed: /usr/local/lib/duo-folio (enabled: the next shell start is Folio)'
else
    echo 'installed: /usr/local/lib/duo-folio (not enabled: ./install.sh enable)'
fi"
    ;;
enable)
    duo2_ssh 'test -x /usr/local/bin/duo-folio || { echo "duo-folio is not installed: ./install.sh first" >&2; exit 1; }
sudo install -d -m 0755 /etc/duo2 && sudo touch /etc/duo2/folio
sudo sh -c "rm -f /run/duo-wc/folio-starts /run/user/*/folio-starts"'
    # The Folio look for every app, as the GUI user (duofolio/theme.py).
    duo2_user "duo-folio-theme apply"
    restart_shell
    ;;
disable)
    duo2_ssh 'sudo rm -f /etc/duo2/folio'
    duo2_user "duo-folio-theme remove"
    restart_shell
    ;;
status)
    duo2_ssh 'ls -l /usr/local/bin/duo-folio /etc/duo2/folio 2>&1 | sed "s/ [^ ]* [^ ]* / /" ; cat /run/duo-wc/folio-starts 2>/dev/null || true'
    ;;
*)
    echo "usage: $0 [install|enable|disable|status]" >&2
    exit 2
    ;;
esac
