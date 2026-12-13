# Folio keyboard: edges, Linux row, themes, blur (short design)

Approved by the owner on 2026-11-21 ("Do it"). The keyboard is duo-wc's own
(compositor/duo-wc/src/fk*.rs, Rust), since f440b74.

## Why

The owner could see the app behind the keyboard under its space bar (their
saved 37 px lift moved the whole keyboard up), wants to set how far the keys
sit from the screen's sides, uses the phone as a Linux computer (Ctrl, Alt,
Super, Esc, function keys), and wants the keyboard themable with an optional
Affluent-like blur in Folio's design language. Performance matters: everything
stays in duo-wc, in Rust, on the GPU.

## Approaches

The architecture was chosen for all Folio work (option A): what the owner
touches and watches is drawn by duo-wc in Rust on the GPU; GTK stays only for
the Settings app and the inherited OpenDuo services. Rejected: rewriting
Folio with gtk4-rs (same GTK drawing cost, measured as the real latency), and
keeping Python with hot paths moved one at a time.

## Design

1. **Edges.** A docked keyboard's background always fills to the screen's
   bottom and both sides. The bottom, left and right adjustments move the
   keys inside it (a lift, two side indents); the background never shrinks,
   so the app behind never shows. The handle's strip stays at the screen's
   bottom edge under the lift. Float is unchanged.
2. **Indents.** Resize's left and right handles set each side's indent on
   its own; Move drags the keys sideways and up; Split's blocks follow.
3. **Linux row** under the space row, about 0.7 of a key row high. Split:
   Esc, Ctrl, Super, Alt on the left block; Alt, Ctrl, Fn on the right. Full:
   the seven across. Ctrl, Alt and Super work as Shift does: tapped, the next
   key only; tapped twice, locked; held with another finger, a chord. Fn
   turns the number row into F1-F12 (shown even when the number row is off).
   On by default; a menu chip turns it off.
4. **Themes.** Presets Night (today's), Paper (light, the Journal's paper)
   and Glass (see-through); key colour, accent colour and key opacity can be
   set. **Blur**: on or off, strength, tint; off by default (battery). duo-wc
   renders what is behind the keyboard into a small offscreen texture, blurs
   it with a shader, and re-renders only when what is behind changed.
5. **Where it is set.** The ⋯ menu gets Ctrl row, Theme (cycles the presets)
   and Blur chips; the Settings app gets a Keyboard page with everything. Both
   write `~/.config/duo-folio/keyboard.json`; duo-wc reads it again when the
   file changed, each time the keyboard comes up.

## Left to the builder

Exact colours of the Paper and Glass presets (from Folio's tokens), the
blur's kernel and resolution, the menu's wrapping when its chips do not fit
one row.
