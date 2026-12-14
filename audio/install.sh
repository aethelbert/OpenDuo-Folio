#!/bin/bash
# Install the speaker profile on the phone over the network (scripts/lib/remote.sh):
# install-files.sh there, then the user's sound services start again (what
# plays stops for a moment). Build first: ./build-aarch64.sh.
#
# Not while a call is on: the call's sound would go with them.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../scripts/lib/remote.sh"
[ -f "$here/out/duo2_speakers.so" ] || {
    echo "no out/duo2_speakers.so: run ./build-aarch64.sh first" >&2
    exit 1
}
if duo2_user 'pactl list cards' | grep -q 'Active Profile: .*Voice'; then
    echo "a call is on: not now" >&2
    exit 1
fi
stage=$(duo2_stage audio)
duo2_ssh "rm -rf $stage && mkdir -p $stage"
duo2_scp "$here/out/duo2_speakers.so" "$here/dist/50-duo2-speakers.conf" "$here/install-files.sh" \
    "$here/../rootfs/overlay/usr/share/alsa/ucm2/Qualcomm/sm8350/SurfaceDuo2-HiFi.conf" "$DUO2_HOST:$stage/"
duo2_ssh "set -eu
sudo sh $stage/install-files.sh
rm -rf $stage"
duo2_user 'systemctl --user restart wireplumber.service filter-chain.service'
