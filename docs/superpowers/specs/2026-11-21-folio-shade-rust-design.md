# Folio's notification shade in Rust (short design)

Approved by the owner on 2026-11-21 ("yes, build it"), after they reported that the stacked
shade lags and asked for it to drag down as one unified screen.

## Why

The shade is Folio's last drawn surface still in Python/GTK. When a pull starts, Folio reads
the readings (rfkill, the torch, auto-rotate), rebuilds the cards and GTK repaints two
full-screen surfaces; the first frames come late, which is the lag the owner feels. Moving the
drawing and the touches into duo-wc (architecture A, like the keyboard and the dock) and
handing it its contents ahead of time removes the work from the pull.

## What it is (unchanged from today's shade, mockup board 9)

- First pull ("notes" face): the time and the date line; a row of round quick icons (Wi-Fi,
  Bluetooth, Do not disturb, Flashlight, Rotation, Pen); "NOTIFICATIONS" with "Clear all"; the
  cards (the app and who, one line of text, the time, up to three action buttons, a ×; a tap
  opens it); the media card (title, progress, play/pause); with one panel "pull again for every
  setting".
- Second pull ("settings" face): the gear; brightness (a slider and "auto"); every setting as a
  tile with what it is set to (2 across on an upright panel, 4 on a wide one).
- Faces: side by side notes left, settings right; stacked settings on the upper panel,
  notifications below; one panel notes, a second pull turns it to settings.
- Closing: a swipe up inside (the notes list at its top), a tap below the cards, back.

## What changes

- duo-wc draws it (crate::paint), moves it with the finger and settles it (the drawers' rules,
  `drawer::settles_open`); stacked it comes down over both panels as one sheet (the upper
  panel's stretch, then the lower's), side by side both panels together.
- The glass look of the dock, the drawer and multitasking.
- Folio (Python, the inherited services' side) sends duo-wc the shade's contents whenever they
  change and each minute (`set_shade`, trusted), so a pull does no Python work; the taps come
  back as events (`shade_action`, trusted subscribers only) and Folio does what it does today
  (helpers, notifications, MPRIS, brightness) and sends the new contents.
- Folio's GTK shade (ShadeView, the `duo-folio-shade` layer) goes.

## My calls (the owner may correct them)

- Notification icons from the icon theme, as the drawer's (symbolic quick icons tinted).
- One line of text per notification, as today; no grouping or reply fields.

## Approaches

1. duo-wc draws and drives; Folio supplies the contents and acts on taps (picked: the contents
   come from the services we keep in Python; nothing of them is on the pull's path).
2. Everything in Rust including the readings and the notification daemon (rejected: the
   notification daemon and the system readings are the inherited OpenDuo services the owner
   kept in Python).
3. Keep GTK and only prefill (rejected: GTK still repaints full-screen surfaces as the shade
   moves; the owner chose Rust).

## Revision: no Python (the owner, 2026-11-21: "In Rust. No python.")

- duo-wc reads the readings itself, on a thread of its own while a panel is lit (`shadeinfo.rs`):
  rfkill (Wi-Fi, Bluetooth, airplane = both blocked), the Wi-Fi name (wpa_supplicant's control
  socket), the torch LED, the backlight, `/etc/duo2/brightness.conf` (auto), duo-posed's
  `auto_rotate`, Do not disturb (`gsettings`), mobile data (`mmcli` JSON), what plays (MPRIS
  through `busctl --json` on the session bus from session.env). The switches go through the
  same root helper the shell uses (`sudo -n duo-shell-helper ...`), the torch's LED directly,
  Do not disturb through `gsettings set`, play/pause through `busctl call`.
- The notifications are OpenDuo's notification service's (duo-shell, the inherited service the
  owner kept): it sends duo-wc the list when it changes (`set_notifications`, trusted) and acts
  on `shade_action` open / dismiss / action / clear. Folio does nothing for the shade but turn
  its own "finger writes" setting on the Pen tile's event.
