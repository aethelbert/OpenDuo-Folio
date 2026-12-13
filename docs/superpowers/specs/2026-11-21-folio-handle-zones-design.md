# Folio handle at the hardware bottom, Affluent drop zones (short design)

Approved by the owner on 2026-11-21 ("build it").

- The handle and the home swipe sit at the device's hardware bottom: the
  bottom edge when the phone is held side by side (both panels upright).
  Stacked as the owner holds it (panels turned 270) that is the right edge
  of both panels. One pill centred on that edge of the whole device, split
  across the hinge as on the Surface Duo's Android (the hinge's width taken
  out of the middle) when an app covers both panels; centred on one panel's
  edge for an app on that panel; none at home. Drawn by duo-wc
  (src/handle.rs); Folio's GTK handle is gone.
- Edge roles (src/gesture.rs `roles`): home from the hardware bottom (the
  carry, home, the overview, the app menu), the shade from the top, back
  from the other sides, nothing from a stacked panel's own bottom; an edge
  facing the hinge starts nothing.
- The keyboard stays at the bottom in the screen's orientation; its
  handle strip is on the handle's edge (a side: room down that side).
- Drop zones after Doors 11's snap zones: a quiet frosted panel (white
  wash, lighter hairline, 8 px corners), the accent with a glow when
  targeted, the landing preview accent-tinted with a white hairline on a
  soft shadow. No live blur under zones (it would re-blur every frame).
