# Audio

## Hardware

- Speakers: three Qualcomm WSA883x smart amplifiers on the WSA macro's
  SoundWire bus: `SpkrLeft` and `SpkrRight` (the stereo pair) and `Receiver`
  (the earpiece, on the left channel, instead of `SpkrLeft`). There is no I2C
  amplifier and no IRQ line.
- Microphones: digital microphones (DMIC) straight on the LPASS DMIC pins. The
  stock system uses two (DMIC3 is the main one, DMIC1 the second). There is no
  WCD codec and no 3.5 mm jack.
- The ADSP firmware speaks the old q6 APR / AVS protocol, not AudioReach: the
  mainline `sm8350.dtsi` APR node is right, no topology file is needed and the
  machine driver is the `sm8250.c` family.
- Stock speaker protection (ADSP module + calibration) is not available; the
  kernel caps the speakers' gains instead (`sm8250.c`: digital -3 dB, amplifier
  0 dB, as for the other WSA883x boards without it), and the speaker profile
  before them never sends more than full scale. The stock mixer paths have 0 dB
  digital and the amplifier's full gain, about 20 dB more, with voltage and
  current sensing on for the protection.
- Kernel patch `0155` lets the two loudspeakers' amplifiers go to 6 dB (the
  owner's decision, 2026-12-14); the earpiece keeps 0 dB. Nothing measures what
  long loud playing does to the coils. Tried on one phone: 6 dB more at 50 % and
  at 100 %, a tone in 2 dB steps even up to full scale, the level steady over a
  minute of music at 100 %. Not tried: longer, and a call.
- A gain limit was shared by all the amplifiers: `snd_soc_limit_volume()` wrote
  it into the one structure the driver's controls point at, and the last call
  (the earpiece's) won. `0154` gives each control its own.
- Bluetooth audio is host-side BlueZ + PipeWire (A2DP, and HFP over HCI). The
  stock SLIMbus offload is not used.

## Software

- UCM profiles in `rootfs/overlay/usr/share/alsa/ucm2/Qualcomm/sm8350/`:
  `HiFi` (speaker + microphones) and `VoiceCall` (phone calls). PipeWire and
  WirePlumber run as the GUI user's systemd user units (with lingering); the
  default sink is the speaker, starting at 30 %. Hardware gains are fixed by
  the UCM profile, at the kernel's caps since 2026-12-14 (16 dB lower before:
  at 100 % the phone's own microphones could not hear the speakers). It asks for
  `0155`'s 6 dB in a way that a kernel without it may refuse.
- The speakers' sound profile ([audio/](../../audio/README.md)): a filter of
  our own in PipeWire's filter chain, before the speakers' sink only.
- The ADSP sleeps while PipeWire is idle (runtime PM votes are released).

- The volume keys and Settings give the speakers a curve of their own (50 % is
  -6 dB, pactl's is -18 dB); pactl and wpctl show PipeWire's own per cent.

### Bluetooth

Nothing is done to the sound of a Bluetooth device: the speakers' profile and
their volume curve are not in its way. Codecs for music (PipeWire 1.4.2 of Debian
with the project's patches; the plugins load, only what a headset offers is
used): SBC, SBC-XQ, aptX, aptX HD, aptX LL, LDAC, FastStream, Opus. Not there: AAC
(Debian does not build it) and LE Audio / LC3 and ASHA (the kernel is built
without `CONFIG_BT_LE`). Which of them works with a real headset was not
tested one by one.

## Quirks the code relies on

- **The compander must stay off for the speakers** (`WSA_COMP1/2 Switch` and the
  amplifiers' `COMP Switch`). Its digital half lifts quiet sound by about 12 dB
  and takes that back when it gets loud, for an amplifier whose gain goes the
  other way; `wsa883x.c` keeps that gain fixed. Measured with a tone in 2 dB
  steps: a fall of 12 dB at about -9 dBFS, and no way back while it grew
  further. Off, every step is 2 dB. The ThinkPad X13s' UCM has the macro's half
  off too. The Voice Call verb still has it on (not looked at).

- **24-bit PCM is MSB-aligned.** The DSP wants 24-bit samples in the upper 24
  bits of a 32-bit word; ALSA's `S24_LE` is the lower 24 bits. With `S24_LE`
  playback is 48 dB too quiet and capture 48 dB too loud. The kernel fix
  (`q6asm-dai` offers `S32_LE` for 24-bit PCM) is in `kernel/patches/`.
  `duo2-tone` (`--format s32`) is the audible check.
- **Stereo:** the direct path and the PipeWire paths put left on the left
  speaker and right on the right one; `duo2-tone --equal left|right VOL`
  plays one channel with both volumes equal, which is the test that would
  expose a channel duplicate.
- After `duo2-tone` has run, it takes the path down (WSA muxes to ZERO); the
  PipeWire sink stays silent until `systemctl --user restart wireplumber`
  re-runs the UCM.
- **No sound above 48 kHz through feedbackd.** libcanberra (feedbackd) playing
  a 96 kHz file through PipeWire's ALSA plugin stops the speaker after about
  0.2 s: `hw_ptr` stands still while the state says `RUNNING`, every later
  sound waits too (a ringing one included), until the streams are gone or
  PipeWire restarts. `aplay` and `paplay` play the same file well, and
  feedbackd plays 44.1 and 48 kHz files well; why libcanberra's way stalls is
  not known. Debian's `screen-capture` and `camera-shutter` are the two such
  sounds: `shell/duo-folio/install-files.sh` puts 48 kHz copies into
  `/usr/local/share/sounds/freedesktop`, which is searched first.
- **Do not read the amplifiers' temperature** (`temp1_input` of the `wsa883x`
  hwmon devices) on a kernel without patch `0153`: it can hang the whole phone.
  It did on 2026-12-14, when a loop read it just as a recording and a sound
  started; the hung-task panic restarted the phone after two minutes.
  - Why: the read wakes a sleeping amplifier, and the SoundWire bus with it.
    Preparing the bus clock takes the clock framework's `prepare_lock`, one
    lock for the whole system, and under it the WSA macro resumes, whose
    `fsgen` clock comes from the VA macro (the microphones). If the VA macro is
    just resuming for a recording, its own resume waits for `prepare_lock`
    while the read waits for the VA macro. `sp_lock` in the driver has no part
    in it.
  - How sure: the same hang comes at the first try in QEMU with the phone's own
    kernel and modules (mock DSP clocks and bus), and the hung tasks' stacks
    show this cycle. That the phone hung in it is very likely, not proven: it
    kept no stack trace. What fits: the recording was silent from its first
    sample, the load rose to 16, and the journal stops as the test starts.
  - `0153` reads only an amplifier that is awake and otherwise reports the last
    value, or no data (`ENODATA`) if there is none since the start. In QEMU:
    400 rounds without a hang. On a phone (2026-12-14): 1160 reads of the three
    amplifiers while 30 recordings started, no hang, every recording with sound.
  - **Still open, with `0153` too:** a sound and a recording that start at the
    same moment from two threads can meet in the same cycle without any read
    (seen in QEMU, not on a phone). The phone's `fw_devlink=permissive` boot
    option opens the door: the kernel's default (`rpm`) links the devices, so
    that the macros resume before the lock is taken, and neither case hung in
    QEMU with it.
- `pw-play --raw` exits early here; use a WAV, `pw-cat` or `paplay`.
- The speaker bring-up scripts (`scripts/duo2-spk-silence`,
  `scripts/duo2-mic-levels`) play digital silence or only record, and do not
  read SoundWire debugfs dumps.

## Call audio

- Stock path: `voicemmode1-call`. The earpiece uses the `Receiver` amplifier
  in Receiver mode; the microphone is DMIC3 alone (the stock HAL does not use
  the two-microphone "fluence" device in calls). On speaker both loudspeakers
  play.
- Our path: the modem hands the call audio to the ADSP voice services (APR:
  MVM is the session, CVP the vocproc). The vocproc reads the microphone
  directly from the `VA_CODEC_DMA_TX_0` AFE port and plays the far end into
  `WSA_CODEC_DMA_RX_0`: no audio data crosses Linux. The kernel side is the
  postmarketOS `q6voice` series plus fixes (`kernel/patches/`,
  `CONFIG_SND_SOC_QDSP6_Q6VOICE=m`).
- With the V3 vocproc setup the downlink works and the uplink does not (the
  back end is fixed at two channels while the single-microphone topology
  expects one), so the V2 setup is the default; V3 runs only when the device
  tree asks for it. A passive CVS session does not exist on this modem and is
  not used. Measured on real calls: earpiece, speaker, mute, volume and DTMF
  work in both directions.
- `telephony/duo2-callaudio` opens the UCM voice path when a call connects.
  `TX_TOPOLOGY` in `telephony/callaudio.conf` is `none`; the `ecns` topology
  (single-microphone echo and noise suppression) is tried with
  `scripts/duo2-call-echo-test` during a speakerphone call.
- Not working: Bluetooth headsets in calls (the stock path uses SLIMbus
  offload, which mainline lacks), wired/USB-C headsets (no jack, no codec),
  call tuning (no ACDB calibration). A second-subscription call (VoiceMMode2)
  is wired but not tested.

## Debugging

```sh
wpctl status
wpctl get-volume @DEFAULT_AUDIO_SINK@
pactl list sinks short                    # SUSPENDED / IDLE / RUNNING
cat /proc/asound/card0/pcm0p/sub0/status  # closed when PipeWire suspended it
sudo alsaucm -c hw:0 dump text            # the UCM as alsa-lib sees it
journalctl --user -u wireplumber
speaker-test -D default -c 2 -t wav -l 1  # Front Left, then Front Right
```
