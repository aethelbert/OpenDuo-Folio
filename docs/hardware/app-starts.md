# App starts: what they wait for

The owner (2026-12-13): "App load times from cold are always slow." This is what was found in the
code and the kernel that day. **Nothing here has been measured on the phone yet** (it could not be
reached); the numbers are from where each line says.

## Measuring one

duo-wc writes a line for every app it starts (the taskbar, the drawer, `duoctl expect_window`):

    started: first picture id=7 app_id="org.gnome.Nautilus" window_ms=668 picture_ms=676

`window_ms` is from the tap to the app's window, `picture_ms` to the first picture it drew.
`journalctl -u duo-wc | grep "first picture"` lists them. "Cold" means the app's files are not in
memory: after a restart, or after `echo 1 | sudo tee /proc/sys/vm/drop_caches`.

## The memory does not speed up for the CPUs (kernel, the likely main cause)

On this SoC the kernel has to ask for memory and cache (LLCC) speed. Linux's SM8350 device tree
asks for the display, the storage and the modem, and **not for the CPUs**: no interconnect path, no
bandwidth in an OPP table, no bandwidth monitor. SM8250 and SM8550 have all three. At boot every
interconnect runs at its maximum until `sync_state`; OpenDuo boots with
`fw_devlink.sync_state=timeout`, so that maximum is dropped soon after the boot, and from then on
programs read memory at what the other devices happen to ask for. Starting an app is mostly that:
reading and linking libraries, filling caches.

How much it can be: when SM8150 got this in Linux (Thara Gopinath, 2021), copying memory went from
3574 to 10448 MiB/s. Not a figure for this phone.

`kernel/drafts/memory/` adds the two monitors (BWMON) as on SM8250: the same addresses and
interrupts, with the operating points of the vendor's tree (`llcc_bw_opp_table`,
`ddr_bw_opp_table`). It is a device-tree change only; the driver (`CONFIG_QCOM_ICC_BWMON=m`) is in
the kernel already. It builds; **not tried on a phone**. The try, one boot that falls back by itself:

    SRC=src/linux-pen O=out/linux-pen scripts/build-kernel.sh dtbs
    DUO2_KOUT=out/linux-pen scripts/duo2-try --same-kernel --dtb sm8350-microsoft-surface-duo2-bringup-j.dtb

(the DTB's name: the one the known-good entry uses). Before and after: copying memory,
`/sys/kernel/debug/interconnect/interconnect_summary` (root, reading only), some cold starts, and
the battery's draw at rest.

Still open: the L3 cache's speed (SM8250 and SM8550 raise it with the CPU's, through `epss_l3` and
per-CPU OPP tables). It needs the phone's own list of CPU frequencies
(`scaling_available_frequencies`): one missing from the table is one the CPU no longer uses. And
`CONFIG_UCLAMP_TASK` is off, so nothing can ask for a faster CPU while an app starts (`schedutil`
finds out by itself).

## Our own Python programs were compiled at every start (fixed)

Settings, the Journal, the shell and the lock are Python. Their directories belong to root and the
installers left no compiled files there, so every start compiled the source again: 75 ms for
Settings' 54 files on the desktop, 3 ms when compiled (a phone's core is slower). The installers
compile them now (`compileall`).

## Android was started anew for nearly every app (fixed)

Waydroid's session stopped 5 minutes after the last Android window, and the next Android app waited
for all of Android: about 14 s, against under 1 s while it is there ([android.md](android.md)). It
stays an hour now; Waydroid freezes it meanwhile (no CPU), and it goes after 5 minutes when less
than 1500 MB of memory is left. duo-wc also remembers the panel an Android app was started on for
40 s instead of 10.
