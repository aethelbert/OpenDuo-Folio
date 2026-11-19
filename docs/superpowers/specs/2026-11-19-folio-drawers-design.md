# Folio drawers: fluid swipe-up app menu and swipe-down shade (design)

Status: approved in chat ("Proceed with your recommendation", approach A). Owner's words: "the
key thing needs to be gestures feel fluid and seamless without lag"; the menus are Folio's own,
built from scratch, not the classic app grid / quick menu.

## Why the swipes feel clunky today
duo-wc holds an edge touch, decides what it was, and only announces it (`edge_swipe`) when the
bottom swipe ends (top: when it is recognised); the shell then opens a window. Nothing follows
the finger.

## Approach (A, chosen): the compositor moves the drawers
Folio maps two full-panel layer surfaces per panel, kept ready: `duo-folio-apps` (the app menu)
and `duo-folio-shade` (the shade). duo-wc never draws or touches them while closed. A swipe up
from the bottom edge (down from the top edge) on a panel that has one becomes a **drag of that
drawer**: duo-wc draws it translated so its leading edge sits under the finger, every frame,
with no round trip to the shell. On the lift it settles open or closed on a spring (open past
35 % of the panel, or flung faster than 1.2 panel heights a second; flung back closes), and tells
the shell (`{"event":"drawer","name":"apps","output":..,"state":"opening|open|closed"}`).
While open the drawer takes touches like any surface; the shell closes it with
`set_drawer {output, name, open}` (animated too). A swipe up that stops and holds still opens
the task overview as before, and the drawer slides away. Back (side swipe) closes an open drawer.
Without Folio's surfaces nothing changes (the classic shell keeps its dock, grid and quick menu).

Rejected (B): the shell animates its own window from streamed progress events: every frame would
cross the socket and Python/GTK, a frame or two behind the finger.

## Folio's side
- **App menu** (Night, Folio type): every installed app (Gio, NoDisplay hidden) in a grid,
  sorted by name, large touch targets; a tap starts the app on that panel and closes the drawer.
- **Shade** (Night): the time and date on one panel only (the rightmost lit, as the lock), quick
  toggles from duo-shell's services (Wi-Fi, Bluetooth, Do not disturb, Airplane mode) and the
  notifications (tap: open; swipe/x: dismiss); a tap on empty space closes it.
- The classic dock is never shown on a swipe; swipe up + hold is still the overview.

## Non-goals
Search and typing in the app menu (keyboard focus in a drawer), widgets in the shade,
per-app pinning, drawer content across both panels (each panel has its own).

## Verified where
Unit tests (Rust: settle rule, translation, drag/release state; Python: app list model); the
simulator (mouse drags from the edges); the phone (duo-wc/tools/touch.py swipes and screenshots,
then the owner's fingers: only they can judge "fluid").
