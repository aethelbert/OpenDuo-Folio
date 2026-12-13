#!/bin/sh
# Put Folio's files in place, as root: in the image (rootfs/install-components.sh under qemu)
# and on the phone from its package (packaging/, docs/UPDATES.md): one list for both.
# install.sh (the network installer) does the same by hand, plus the packages and the restart
# of a running shell.
#
#   install-files.sh USER     (run from the staged directory:
#                             scripts/lib/stage-components.sh duo-folio)
#
#   /usr/local/lib/duo-folio/{duo-folio,duo-folio-theme,duo-folio-journal,duofolio/}
#   /usr/local/bin/{duo-folio,duo-folio-theme,duo-folio-journal}
#   /usr/share/applications/org.duo2os.Journal.desktop
#   /etc/duo-wc/duo-wc.conf: Folio's span band, once (the owner's edits stay)
#   /usr/local/share/sounds/freedesktop/: the screenshot's and the camera's shutter at 48 kHz
#
# The session's duo-shell becomes Folio whenever it is installed (duoshell/shellpick.py);
# Folio applies its look for the apps at its first start in a home (duofolio/theme.py).
# The directory is swapped whole (.new / .old): a running Folio keeps its open modules.
set -eu
: "${1:?usage: install-files.sh USER}"
here=$(cd "$(dirname "$0")" && pwd)
cd "$here"
L=/usr/local/lib/duo-folio
rm -rf "$L.new"
install -d "$L.new/duofolio"
install -m 0755 duo-folio duo-folio-theme duo-folio-journal "$L.new/"
install -m 0644 duofolio/*.py "$L.new/duofolio/"
# Compiled here, once: the programs run as the user, who cannot write in this directory, so
# without this every start compiled all of it again.
python3 -I -m compileall -q -s "$L.new" -p "$L" "$L.new" || echo "duo-folio: not compiled" >&2
rm -rf "$L.old"
[ -d "$L" ] && mv "$L" "$L.old"
mv "$L.new" "$L"
rm -rf "$L.old"
for tool in duo-folio duo-folio-theme duo-folio-journal; do
    ln -sf "$L/$tool" "/usr/local/bin/$tool"
done
install -D -m 0644 org.duo2os.Journal.desktop /usr/share/applications/org.duo2os.Journal.desktop
# Dragging a window into the central area spans it (the owner): Folio's span band in duo-wc's
# config, read when duo-wc starts.
conf=/etc/duo-wc/duo-wc.conf
if [ -f "$conf" ] && ! grep -q "^# Folio: span band" "$conf"; then
    printf '\n# Folio: span band (shell/duo-folio/install-files.sh)\nsnap_hinge_band = 56\nsnap_pad_from = 0.2\nsnap_pad_to = 0.8\n' >>"$conf"
fi
# feedbackd (libcanberra through PipeWire's ALSA plugin) stops the speaker for every sound after
# it when it plays one above 48 kHz: after a screenshot a call would ring in silence. Debian's
# two shutter sounds are at 96 kHz: copies at 48 kHz where sounds are looked for first, or,
# without ffmpeg, libcanberra's mark for "not this one" (no sound, still felt).
from=/usr/share/sounds/freedesktop
to=/usr/local/share/sounds/freedesktop
if [ -f "$from/index.theme" ]; then
    install -d -m 0755 "$to/stereo"
    install -m 0644 "$from/index.theme" "$to/index.theme"
    for sound in screen-capture camera-shutter; do
        [ -f "$from/stereo/$sound.oga" ] || continue
        if ffmpeg -nostdin -v error -y -i "$from/stereo/$sound.oga" -ar 48000 -c:a libvorbis \
            -f ogg "$to/stereo/$sound.new"; then
            chmod 0644 "$to/stereo/$sound.new"
            mv "$to/stereo/$sound.new" "$to/stereo/$sound.oga"
            rm -f "$to/stereo/$sound.disabled"
        else
            rm -f "$to/stereo/$sound.new" "$to/stereo/$sound.oga"
            : >"$to/stereo/$sound.disabled"
        fi
    done
fi
# The flag file of the time Folio was opt-in: this duo-shell does not ask for it, an older one
# (a package from before Folio was in the image) still does.
install -d -m 0755 /etc/duo2
touch /etc/duo2/folio
