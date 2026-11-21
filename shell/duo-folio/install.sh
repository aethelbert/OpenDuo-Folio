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
#   ./install.sh keep       keep this build through OpenDuo's automatic night updates: folio-keep
#                           puts it back after an update replaced it (and restarts the session);
#                           the other components' installers then refresh its snapshot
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
    duo2_scp "$here/duo-folio" "$here/duo-folio-theme" "$here/duo-folio-journal" \
        "$here/org.duo2os.Journal.desktop" "$DUO2_HOST:$stage/"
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
sudo install -m 0755 duo-folio duo-folio-theme duo-folio-journal /usr/local/lib/duo-folio.new/
sudo install -m 0644 duofolio/*.py /usr/local/lib/duo-folio.new/duofolio/
sudo rm -rf /usr/local/lib/duo-folio.old
[ -d /usr/local/lib/duo-folio ] && sudo mv /usr/local/lib/duo-folio /usr/local/lib/duo-folio.old
sudo mv /usr/local/lib/duo-folio.new /usr/local/lib/duo-folio
sudo rm -rf /usr/local/lib/duo-folio.old
sudo ln -sf /usr/local/lib/duo-folio/duo-folio /usr/local/bin/duo-folio
sudo ln -sf /usr/local/lib/duo-folio/duo-folio-theme /usr/local/bin/duo-folio-theme
sudo ln -sf /usr/local/lib/duo-folio/duo-folio-journal /usr/local/bin/duo-folio-journal
sudo install -m 0644 org.duo2os.Journal.desktop /usr/share/applications/org.duo2os.Journal.desktop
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
    # Dragging a window into the central area spans it (the owner): Folio's span band, in
    # duo-wc's config (the classic shell keeps its own); duo-wc reads it when it starts.
    # shellcheck disable=SC2016 # expanded on the phone
    duo2_ssh 'conf=/etc/duo-wc/duo-wc.conf
if ! grep -q "^# Folio: span band" "$conf"; then
    printf "\n# Folio: span band (shell/duo-folio/install.sh; disable removes it)\nsnap_hinge_band = 56\nsnap_pad_from = 0.2\nsnap_pad_to = 0.8\n" | sudo tee -a "$conf" >/dev/null
    echo "duo-wc.conf: Folio span band added (used from the next duo-wc start)"
fi'
    # The Folio look for every app, as the GUI user (duofolio/theme.py).
    duo2_user "duo-folio-theme apply"
    restart_shell
    ;;
disable)
    duo2_ssh 'sudo rm -f /etc/duo2/folio
sudo sed -i "/^# Folio: span band/,/^snap_pad_to = 0.8\$/d" /etc/duo-wc/duo-wc.conf'
    duo2_user "duo-folio-theme remove"
    restart_shell
    ;;
keep)
    stage=$(duo2_stage duo-folio-keep)
    duo2_ssh "rm -rf $stage && mkdir -p $stage"
    duo2_scp "$here/folio-keep" "$here/folio-keep.conf" "$DUO2_HOST:$stage/"
    duo2_ssh "set -eu
sudo install -m 0755 $stage/folio-keep /usr/local/sbin/folio-keep
sudo install -D -m 0644 $stage/folio-keep.conf /etc/systemd/system/duo2-updates-auto.service.d/folio-keep.conf
sudo systemctl daemon-reload
sudo /usr/local/sbin/folio-keep save
rm -rf $stage
echo 'folio-keep: installed; the snapshot is what is installed now'"
    ;;
status)
    duo2_ssh 'ls -l /usr/local/bin/duo-folio /etc/duo2/folio 2>&1 | sed "s/ [^ ]* [^ ]* / /" ; cat /run/duo-wc/folio-starts 2>/dev/null || true'
    ;;
*)
    echo "usage: $0 [install|enable|disable|status|keep]" >&2
    exit 2
    ;;
esac
