# Folio on the phone (slice 1b): design

Status: approved by the owner in chat ("Proceed", full permission, lock screen with clock and
date, calls and SIM PIN handled, pen input a must). Builds on
`2026-11-19-folio-slice1-home-design.md` (the Journal, Today and the bar, simulator only).

## Why
Slice 1 runs only in the simulator and has no lock screen, calls, SIM PIN screen or pen path.
The owner will not run it on the phone without them: it is a phone first, and the pen is the point
(a modern Courier: ink first).

## Approach (chosen)
**Folio becomes `FolioShell(duoshell.main.Shell)`.** The classic shell is a set of services
(lock, calls, SIM PIN, notifications, volume, quick menu, pen button, mobile, keyboard, wc events)
plus windows (home, bars, grid, docks...). FolioShell inherits all of it and replaces only the two
window kinds slice 1 designed: the home (Journal left, Today right) and the status bars. The classic
app grid, quick menu (swipe down) and overview stay until slices 2-5 replace them.

Rejected: (a) Folio re-hosting each service itself (calls, SIM, lock need ~25 `shell` methods and
re-test of hardware-facing code); (b) running classic duo-shell beside Folio (two owners of
org.freedesktop.Notifications, two home surfaces).

## Parts
1. **FolioShell.** `sync_monitors` builds a Folio home and bar per panel behind two thin adapters
   with the methods the classic code calls (`bars[x]`: `monitor`, `update(state)`, `present`,
   `destroy`, `get_visible/set_visible`; `homes[x]`: `populate`, `update_widgets`, `set_wallpaper`,
   `set_caption`, `set_desk`, `set_editing`, `editing`, `wall`, `present`, `destroy`). The bar reads
   `shell.state` (clock, Wi-Fi, battery, **mobile signal**, DND, notifications) and `shell.wc_state`.
2. **Lock screen.** duo-lock keeps its mechanics (ext-session-lock, PIN or swipe, call card,
   emergency keypad). With `lock_style = folio` (env `DUO_LOCK_STYLE=folio`, set by FolioShell) it
   paints the Folio look: Night background, a large light clock, the long date, an ink-coloured
   accent line, "Swipe up to unlock" / PIN dots. Clock and date are the content.
3. **Calls and the SIM PIN screen** are the classic ones, inherited and unchanged: a ringing call
   lights the panels and shows the call card on the lock screen; the SIM PIN dialog appears when
   ModemManager says sim-pin / sim-puk. **Folio never sets, changes or generates a PIN on the
   SIM and never types one**: the owner enters it on the screen. (Changing a SIM's PIN can lock
   the SIM; out of scope and unsafe to do unasked.)
4. **Pen.** duo-wc gives the pen as a tablet tool only to windows in `pen_apps`; a layer surface has
   no app id (`tablet::app_of` returns None). Change: a layer surface's namespace counts as its app
   id, and `duo-folio-journal` joins the default `pen_apps`. The Journal canvas handles the eraser
   end (`Gdk.DeviceToolType.ERASER`), pressure and hover. Palm rejection stays duo2-touchd's.
5. **Install and switch.** `shell/duo-folio/install.sh` (over `scripts/lib/remote.sh`) copies Folio
   to `/usr/local/lib/duo-folio` and its packages; the session starts `duo-folio` instead of
   `duo-shell` only while the flag file `/etc/duo2/folio` exists and `duo-folio` is installed; if
   `duo-folio` fails to stay up (3 starts within 60 s) the session falls back to `duo-shell` by
   itself. Removing the flag file is the way back. The new duo-wc is built with
   `compositor/duo-wc/build-aarch64.sh` and installed with its own install.sh.

## Non-goals
Slices 2-5 (app menu, open apps, shade, handle, spanning by drop, keyboard, single-screen layouts,
postures, laptop mode); handwriting recognition; Folio-styled call or SIM PIN screens; external
displays.

## Safety (AGENTS.md applies in full)
No modem, partition, I2C, PMIC, GPIO or boot-entry writes. Identifiers masked. Memory caps on heavy
phone runs. The phone is left as found: every setting changed is read first and restored; the
compositor is replaced only after its previous binary is saved on the phone, and swapped back if
the new one does not come up.

## What is verified where
Simulator: windows, bar, lock look (duo-lock runs there), notifications. Unit/container tests:
models, adapters, the pen routing function (Rust), eraser handling. Only the phone can show: the
pen, calls, the SIM PIN screen with a real SIM, touch feel. Each is reported as tested or not.
