#!/bin/sh
# Put the speaker profile's files in place, as root (install.sh runs it on the
# phone, the image's and the package's builds run it too): the plugin, its
# filter chain, and the speakers' gains (ALSA's UCM profile). They take effect
# with the sound services' next start.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$here"
install -D -m 0644 duo2_speakers.so /usr/local/lib/ladspa/duo2_speakers.so
install -D -m 0644 50-duo2-speakers.conf /etc/pipewire/filter-chain.conf.d/50-duo2-speakers.conf
install -D -m 0644 SurfaceDuo2-HiFi.conf \
    /usr/share/alsa/ucm2/Qualcomm/sm8350/SurfaceDuo2-HiFi.conf
# Debian enables it with pipewire; a phone where it was turned off needs it now
systemctl --global enable filter-chain.service 2>/dev/null || true
