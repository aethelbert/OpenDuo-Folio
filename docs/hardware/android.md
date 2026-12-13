# Android apps (Waydroid)

Android apps run in an LXC container (LineageOS 20 = Android 13, Waydroid's
image, with or without Google apps); each app is its own window in duo-wc.
Files: `android/` (installer `android/install.sh`; the image recipe adds it
through `rootfs/Dockerfile` and `rootfs/install-components.sh`).

## How it runs

- Install: `sudo waydroid init -s GAPPS` (or `-s VANILLA`) once as the
  administrator; the ~1.4 GB image is downloaded from Waydroid's OTA channel,
  checked by sha256, and is neither in git nor in the image. Every Android
  app is its own window: `duo2-waydroid-props` sets
  `persist.waydroid.multi_windows = true` before every container start, in
  `/var/lib/waydroid/waydroid.cfg` `[properties]` (what `init` and `upgrade`
  copy) and in `waydroid_base.prop` (what each start makes `waydroid.prop`
  from). Without it Waydroid shows its whole Android screen, Android's own
  launcher, in one window (a phone was found that way after an `init -f`).
- **On demand.** The root container manager (`waydroid-container.service`)
  is disabled at boot and D-Bus-activated when a session asks. The session is
  the GUI user's `duo2-waydroid-session.service`, activated by D-Bus when
  `waydroid app launch PKG` asks for the name `id.waydro.Session`. It reads
  duo-wc's `session.env` (Wayland socket, PipeWire socket) and uses
  `GRID_UNIT_PX=20`, i.e. 400 dpi, the stock Duo 2 density.
- **Stopping.** `duo2-waydroid-idle` looks at duo-wc's window list every 30 s
  and, after `IDLE_MIN` minutes (default 60, 5 until 2026-12-13; 5 when
  less than 1500 MB is left; `/etc/duo2/waydroid.conf`, a
  per-user override in `~/.config/duo2/waydroid.conf`) without an Android
  window, stops the session and with it the container, freeing all of
  Android's memory. `duo2-waydroid-reaper.timer` stops the root manager when
  no container has existed for that long. With no visible window Waydroid
  itself freezes the container (cgroup freezer): 0 % CPU.
- **Keep running in the background** (Settings > Android apps, off by
  default, `KEEP_RUNNING = yes`): the session stays up without windows and
  the container does not freeze when Android asks to suspend
  (`duo2-waydroid-patch` patches Waydroid's `hardware_manager.py`), so
  messengers stay connected, at the price of battery.
- **Updates:** weekly through `duo2-waydroid-upgrade.timer` (WiFi only, only
  when Android is not running); the in-Android updater is disabled.
- The package comes from repo.waydro.id (pinned in
  `preferences.d/waydroid`, with its key in the image), the rest from Debian.
- The container's own network namespace has its own firewall
  (`android/firewall.nft`); inside it QRTR is unavailable (see
  [security.md](security.md)). Position comes from the bridge in
  [location.md](location.md).
- **Typing** is on Folio's keyboard (below).
- The container has no framebuffers and no V4L2 nodes of the host
  (`duo2-waydroid-patch` marks this in its LXC config).

## How the apps look (2026-11-21)

- Every Android app is its own window (above), started from the dock or the
  app drawer like any app; Waydroid's own whole-Android-screen entry
  (`Waydroid.desktop`, Android's launcher in one window) is not listed there.
- A new Android app opens filling its panel with Android's caption bar out
  of sight (duo-wc's Android full screen, `android_open_full`); one the user
  brought back to a window stays a window next time
  (compositor/duo-wc/README.md, "Full screen").
- Android's "Configure physical keyboard" notice (duo-wc's keyboard is a
  physical one to Android, at every Android start) is left out of the list
  (duo-shell's `notifystore.unwanted`).

## The keyboard (2026-12-13)

Waydroid does not tell Wayland that a text field wants typing, so Android
brought its own keyboard. Folio's now stands in for it
(compositor/duo-wc/README.md, "Folio's keyboard in Android apps"):
`duo2-android-task keyboard HEIGHT` gives Android's stock keyboard the height
of Folio's, so Android makes the room and scrolls the field into sight, and
duo-wc draws Folio's in its place.

- It needs nothing installed in Android: the height is a resource of the
  stock keyboard (`com.android.inputmethod.latin`) overlaid on the spot with
  Android's own `cmd overlay fabricate` (the overlays
  `com.android.shell:FolioKeyboard*`, kept over restarts). Below 120 px that
  keyboard crashes (its emoji page overflows a table), so for no room at all
  Android's switch "show the on-screen keyboard with a physical one" goes off
  instead: the keyboard's window still comes, empty.
- **Another keyboard** (Gee-board, ...) chosen in Android's settings is used as it
  is, for its emoji, swipe typing or dictation; choosing the stock one again
  gives Folio's back. Not tried yet.
- **Limits:** keys only, as from a plugged keyboard: no emoji, no suggestions
  (Android does not say which field is a password), and Android reads the keys
  with its own physical layout (US unless changed in its settings).
- By hand: `sudo duo2-android-task keyboard 792` (or `0`); exit 5 says that
  another keyboard is chosen.

## Outlook (2026-12-12)

For mail and the calendar in Outlook for Android, the rest of the phone
meets it half-way:

- Android's light or dark follows Settings > Appearance and the Dark button
  beside the brightness in the notifications (light by default), so Outlook
  looks like the interface round it.
- Mail links (`mailto:`) in Linux apps open a new message in Android's mail
  app: `duo2-android-mailto` (installed by `android/install-files.sh`, the
  system's handler in `/etc/xdg/mimeapps.list` unless one is named there; a
  user's own `~/.config/mimeapps.list` wins). With Android stopped it opens
  Outlook first and hands the link over once Android has booted (at most
  90 s). Android picks the app: Outlook, or the default mail app if the
  owner set another.
- Outlook is the first of duo-wc's default favourites when Android has it
  (only where no favourites were saved yet).
- Folio's Today shows the next calendar event under the date: "Design
  review at 14:00", "... until 15:00" while it is on, "... tomorrow at
  09:00"; all-day events are left out. Every 5 minutes Folio runs
  `sudo -n duo2-android-task events FROM TO` (today and tomorrow, epoch
  ms; with the shell's grant on standard input: no other app gets them),
  which reads Android's calendar provider as root inside Android
  (`content query` on `content://com.android.calendar/instances/when/FROM/TO`,
  visible calendars only) and prints one tab-separated line per event.
  So Today shows what Outlook syncs into Android's calendar: in Outlook,
  Settings > the account > **Sync calendars** must be on. When Android
  does not run (it stops an hour after its last window), the events read
  last stay and ended ones drop out; after Folio restarts, nothing shows
  until Android has run once.

The mail handler is tested with unit tests only
(`android/tests/test_android_mailto.py`, a fake `waydroid`); not yet tried
on the phone. The calendar read is tested with unit tests
(`android/tests/test_android_task.py`, `shell/duo-folio/tests/test_todaymodel.py`),
Today's GTK test, the helper's filter under the phone's mawk, and on the
phone (2026-12-12): as the GUI user through sudo it exits 3 with Android
stopped; with Android started the query ran and found nothing ("No result
found.": no calendar account there, Outlook is not installed). Not tried:
real events from a synced calendar, and Folio showing one on the phone.

## Work accounts in Android apps (2026-12-13)

From the vendors' documentation and the phone's own properties; no work
account was tried.

| What a work account may require | Here |
|---|---|
| A second factor only | should work; Microsoft's Authenticator refuses work accounts on rooted devices, so the second factor belongs on another device or a security key |
| App protection (MAM) | unlikely: its check for rooted devices blocks by default, Waydroid has been reported to be taken for rooted, and Play Integrity is not met |
| Enrolment (MDM), a work profile | no: it needs a Play Protect certified device and Android's own storage encryption |
| A compliant device for every sign-in | no, in Linux's browser neither: Intune for Linux is for x86-64 Ubuntu and RHEL |

What such a check sees (Waydroid's GAPPS image of 2026-09-26): Android 13, a
`userdebug` build signed with test keys, storage encryption "unsupported" (the
phone's home encryption is outside Android), no verified boot state. OpenDuo-Folio
does not try to get past these checks: no spoofed Play Integrity, no hidden
root. Webmail in Firefox or Chromium needs no Android at all.

A screenshot taken with the pen's menu takes whatever the panel shows: an
app's "no screenshots" rule is made for Android's own screenshots and may not
hold for the compositor's (not tried).

Sources (read on 2026-12-13): learn.microsoft.com/en-us/intune/app-management/protection/overview;
support.google.com/work/android/answer/14772109; docs.waydro.id/faq/google-play-certification;
github.com/waydroid/waydroid/issues/916 (Waydroid taken for rooted, 2023, open);
Microsoft 365 message MC1179154 (Authenticator on rooted devices).

## Why apps fail Google's check (2026-12-13)

Two different things, and only the first can be put right:

1. **"This device isn't Play Protect certified"** when signing in or in the Play Store. Google does
   not know this Android. Its owner can register it: Settings > Android apps > Google Play copies
   the number Google gave it (the Google Services Framework's `android_id`, read by
   `duo-settings-helper android-id` from a copy of `gservices.db`; it goes to the clipboard and
   nowhere else) and opens google.com/android/uncertified; the owner signs in and pastes it. A few
   minutes later Android is restarted (the second button). These are the steps of
   docs.waydro.id/faq/google-play-certification without the terminal.
2. **Play Integrity**, which an app asks about the phone (Google Wallet, many banks, some games,
   work apps). "Device integrity" needs, on Android 13 and later, hardware-backed proof that the
   bootloader is locked and the system is a certified maker's image. Here the bootloader is
   unlocked and Android is a test build in a container, so the honest answer is no, and the
   registration does not change it (developer.android.com/google/play/integrity/verdicts). Passing
   it would mean forging another phone's proof; OpenDuo does not do that.

Tested: the page in GTK 4 in a container with a stand-in for the helper, the reading on made-up
databases and on the phone (the number is found). Not tried with a Google account.

## Measured

The GPU is hardware (`GLES: freedreno, FD660, OpenGL ES 3.2 Mesa`, not
swiftshader/llvmpipe). Scrolling Settings (12 swipes, `dumpsys gfxinfo`):
611 frames, 0.33 % janky, frame time p50 7 ms / p90 10 ms / p99 14 ms.
First launch takes ~14 s (container + Android boot), a running container
under 1 s.
