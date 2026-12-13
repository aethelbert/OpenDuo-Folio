# App starts: what they wait for

The owner (2026-12-13): "App load times from cold are always slow." Measured on the phone that
evening, from the tap to the app's first picture, its files dropped from memory before each start
(milliseconds; the mean of three runs, Firefox of two, Android of one):

| | as it was | memory speed follows the CPUs | and the cores held at their maximum | and duo-wc's full speed while starting |
|---|---|---|---|---|
| Calculator | 1005 | 949 | 617 | 693 |
| Files | 1512 | 1499 | 817 | 862 |
| Settings | 1473 | 1587 | 1157 | 1241 |
| Firefox | 3461 | 3084 | 2484 | 2787 (one run) |
| An Android app, Android not running | 4255 | 3731 | 2331 | 2967 |

The kernels: `7.3.4-duo2-g98ab3693e`, then `ga18b1aa0d` with `kernel/drafts/memory`. Runs differ by
up to a third. duo-wc's full speed has not been measured without the memory patches.

## Measuring one

duo-wc writes a line for every app it starts (the taskbar, the drawer, `duoctl expect_window`):

    started: first picture id=7 app_id="org.gnome.Nautilus" window_ms=668 picture_ms=676

`window_ms` is from the tap to the app's window, `picture_ms` to the first picture it drew.
`journalctl -u duo-wc | grep "first picture"` lists them. "Cold" means the app's files are not in
memory: after a restart, or after `echo 1 | sudo tee /proc/sys/vm/drop_caches`.

## The processor speeds up too late (fixed: duo-wc's `boost.rs`)

A start is one busy thread after another, each on a core that was idle a moment ago, and
`schedutil` raises a core's speed only after it has been busy for a while. During a cold start of
Files the cores ran at 1.1, 1.2 and 1.3 GHz on average, of 1.8, 2.4 and 2.8. It waited for the
storage for 0.18 s of 1.7 (`/proc/pressure/io`), for memory not at all.

duo-wc now raises each cluster's `scaling_min_freq` to its maximum from the start of an app until
half a second after its first picture, 5 s at most. The files are root's; systemd opens them for
duo-wc alone (`OpenFile=` in duo-wc.service), and only duo-wc's own starts and the shell's
`expect_window` begin it, not an app's. A duo-wc that died meanwhile sets them back when it starts.
(`CONFIG_UCLAMP_TASK`, off in our kernel, would be the finer tool: a faster CPU for one app only.)

## The memory does not speed up for the CPUs (kernel draft, tried for one boot)

On this SoC the kernel has to ask for memory and cache (LLCC) speed. Linux's SM8350 device tree
asks for the display, the storage and the modem, and **not for the CPUs**: no interconnect path, no
bandwidth in an OPP table, no bandwidth monitor. SM8250 and SM8550 have all three. At boot every
interconnect runs at its maximum until `sync_state`; OpenDuo boots with
`fw_devlink.sync_state=timeout`, which ended that 16 s after the start, and from then on programs
read memory at what the display asked for.

`kernel/drafts/memory/` adds the two monitors (BWMON) as on SM8250: the same addresses and
interrupts, with the operating points of the vendor's tree (`llcc_bw_opp_table`,
`ddr_bw_opp_table`). It is a device-tree change only; the driver (`CONFIG_QCOM_ICC_BWMON=m`) is in
the kernel already. Copying 64 MB, in MB/s:

| | cpu0 | cpu4 | cpu7 |
|---|---|---|---|
| without | 2036 | 2900 | 2864 |
| with | 4132 | 12259 | 15139 |

It was taken for the main cause of the slow starts, and it is not: they hardly changed (above).
What moves much memory gains; that was not measured. At rest the monitors ask for the same lowest
speed as before (800000 kB/s peak in `interconnect_summary`); the battery's draw was not measured.
No new warning in the kernel's log. The try, one boot that falls back by itself:

    SRC=src/linux-pen O=out/linux-pen scripts/build-kernel.sh dtbs
    DUO2_KSRC=src/linux-pen DUO2_KOUT=out/linux-pen scripts/duo2-try

Not with `--same-kernel`: that boots duo2.conf's kernel, and its modules are gone from a phone on
which the updates purged that kernel's package (`duo2-boot obsolete` does not look at duo2.conf).

Still open: the L3 cache's speed (SM8250 and SM8550 raise it with the CPU's, through `epss_l3` and
per-CPU OPP tables). One frequency missing from such a table is one the CPU no longer uses; the
phone's are, in kHz, cpu0: 300000 403200 499200 595200 691200 806400 902400 998400 1094400 1209600
1305600 1401600 1497600 1612800 1708800 1804800; cpu4: 710400 844800 960000 1075200 1209600 1324800
1440000 1555200 1670400 1766400 1881600 1996800 2112000 2227200 2342400 2419200; cpu7: 844800 960000
1075200 1190400 1305600 1420800 1555200 1670400 1785600 1900800 2035200 2150400 2265600 2380800
2496000 2592000 2688000 2764800 2841600.

## Our own Python programs were compiled at every start (fixed)

Settings, the Journal, the shell and the lock are Python. Their directories belong to root and the
installers left no compiled files there, so every start compiled the source again: 75 ms for
Settings' 54 files on the desktop, 3 ms when compiled (a phone's core is slower). The installers
compile them now (`compileall`).

## Android was started anew for nearly every app (fixed)

Waydroid's session stopped 5 minutes after the last Android window, and the next Android app waited
for all of Android: 4.3 s to the calculator's window on 2026-12-13 (about 14 s was measured
earlier), against 0.4 to 0.6 s while it is there ([android.md](android.md)). It
stays an hour now; Waydroid freezes it meanwhile (no CPU), and it goes after 5 minutes when less
than 1500 MB of memory is left. duo-wc also remembers the panel an Android app was started on for
40 s instead of 10.
