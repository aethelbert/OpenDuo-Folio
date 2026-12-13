#!/bin/bash
# Install Folio (shell/duo-folio), OpenDuo's shell, on the phone over the network
# (scripts/lib/remote.sh).
#
#   ./install.sh            copy Folio, the packages it needs, and put its files in place with
#                           install-files.sh (the image's and the package's list); the
#                           session's duo-shell becomes Folio from its next start
#   ./install.sh enable     the Folio look for every app now (Folio applies it by itself at its
#                           first start in a home) and the running shell restarted
#   ./install.sh status     what is installed, Folio's recent starts
#   ./install.sh keep       keep this build through OpenDuo's automatic night updates (while the
#                           packages from main do not carry Folio yet): folio-keep puts it back
#                           after an update replaced it (and restarts the session); the other
#                           components' installers then refresh its snapshot
#
# On the phone: /usr/local/lib/duo-folio/{duo-folio,duofolio/}, /usr/local/bin/duo-folio.
# The session starts `duo-shell`, which becomes duo-folio whenever it is installed
# (duoshell/shellpick.py); three starts within three minutes and the shell's services run alone
# for ten minutes before Folio is tried again. Folio runs on duo-shell's modules: install
# shell/duo-shell first (or at the same time).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=../../scripts/lib/remote.sh
. "$here/../../scripts/lib/remote.sh"

packages="fonts-manrope fonts-inter fonts-ebgaramond fonts-open-sans fonts-liberation
fonts-jetbrains-mono fonts-dejavu-extra python3-gi python3-gi-cairo python3-cairo gir1.2-gtk-4.0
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
        "$here/org.duo2os.Journal.desktop" "$here/install-files.sh" "$DUO2_HOST:$stage/"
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
sudo sh $stage/install-files.sh \$(id -un)
rm -rf $stage
echo 'installed: /usr/local/lib/duo-folio (the next shell start is Folio)'"
    ;;
enable)
    duo2_ssh 'test -x /usr/local/bin/duo-folio || { echo "duo-folio is not installed: ./install.sh first" >&2; exit 1; }
sudo sh -c "rm -f /run/duo-wc/folio-starts /run/user/*/folio-starts"'
    # The Folio look for every app, as the GUI user (duofolio/theme.py).
    duo2_user "duo-folio-theme apply"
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
    duo2_ssh 'ls -l /usr/local/bin/duo-folio 2>&1 | sed "s/ [^ ]* [^ ]* / /" ; cat /run/user/*/folio-starts 2>/dev/null || true'
    ;;
*)
    echo "usage: $0 [install|enable|status|keep]" >&2
    exit 2
    ;;
esac
