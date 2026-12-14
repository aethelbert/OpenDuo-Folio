# audio: the speakers' sound profile

Everything that plays on the Surface Duo 2's own two speakers goes through one
filter first. It is a LADSPA plugin (`duo2_speakers.so`, Rust, no dependencies)
in PipeWire's filter chain; the hardware's side is in
[docs/hardware/audio.md](../docs/hardware/audio.md).

## What it does

The speakers were measured on one phone with its own microphones (2026-12-14):
even from 800 Hz to 3 kHz, about 8 dB too much from 4 to 5 kHz, and hardly
anything below 800 Hz (11 dB less at 500 Hz, 21 dB at 315 Hz). In order:

1. **Bass by its overtones.** Bass from 45 to 220 Hz cannot be heard from these
   speakers; its second to fifth overtones can, and the ear hears the note they
   belong to.
2. **A steep high-pass at 210 Hz**: what the speakers cannot play only moves
   their membranes and uses up the room for the rest.
3. **Tone**: more around 460 Hz, less around 4.5 kHz, a little more air.
4. **Three bands, each compressed gently** (split at 650 Hz and 3.5 kHz): quiet
   things come up, one loud band does not push the others down.
5. **A limiter** that looks 4 ms ahead: nothing above -1 dBFS leaves it,
   whatever comes in.

With it go the amplifiers' gains, at the caps the kernel sets for speakers
without protection: 16 dB more than before. The caps themselves are untouched.

On the computer, through the measured curve, test music at -14 LUFS comes out
about 10 dB louder to the ear and speech about 4 dB, before those 16 dB.

## How it sits in the system

`dist/50-duo2-speakers.conf` makes it a *smart filter* of WirePlumber, aimed at
the speakers' sink by name. That sink stays the default output with the volume
it had; the volume comes after the filter, so the profile always works at full
level. Bluetooth, USB outputs and a call's earpiece and speaker (another UCM
verb) do not pass it. It runs in `filter-chain.service`, a process of its own:
without it the sound goes to the speakers directly.

Two numbers in that file can be changed (`Drive`, `Bass`); then, as the phone's
user, `systemctl --user restart filter-chain`.

## Build, test, install

```sh
audio/build-aarch64.sh          # out/duo2_speakers.so, out/speaker-measure
audio/build-aarch64.sh test
audio/build-aarch64.sh check    # rustfmt, clippy
audio/install.sh                # onto the phone; the sound services start again
```

## Measuring

`speaker-measure` (a developer's tool, not installed) plays a sweep on either
speaker and compares what the microphones pick up with what was played, so
other sounds in the room hardly count. It prints levels only; the recording is
not kept. On the phone, as its user:

```sh
(sleep 0.3; speaker-measure sweep -10 | aplay -q -D pipewire -t raw -f S16_LE -r 48000 -c 2 -) &
arecord -q -D pipewire -t raw -f S16_LE -r 48000 -c 2 -d 8 - | speaker-measure response
```

Levels marked `?` are not sure. The microphones sit in the same body, nearer to
the right speaker, and their own response is in the numbers: good for comparing
before and after, not an absolute measurement.

**Never read the amplifiers' temperature** (`temp1_input` of the `wsa883x`
hwmon devices) while a sound starts or plays: see docs/hardware/audio.md.

## Status

Tried on one Surface Duo 2 (2026-12-14): the routing, both speakers, the
response, the volume unchanged, the sink asleep again afterwards. Not tried:
how warm the speakers get over long loud playing, Bluetooth and USB outputs
beside it, a call after it, the image and the package built with it.
