# Round 37 — AT-SPI action delivery and simulation states

Date: 2026-11-30

## Scope and setup

This was a programmatic AT-SPI check, not a screen-reader test. The prototype
ran under Xvfb on a private D-Bus session with accessibility enabled and a
private registry. The session used the current prototype binary and did not
use or modify the user's Hyprland workspaces or persistent accessibility
settings. `org.a11y.atspi.Action.GetActions` returned one `click` action for
Run 1 hour; introspection confirmed `DoAction(i) -> b`.

## Observed actions and states

- `DoAction(0)` on Run 1 hour returned `true`. During the active run, Pause and
  Cancel reported AT-SPI state `0x43000900` (`Enabled` and `Sensitive` set).
- `DoAction(0)` on Pause returned `true`. The paused state showed Pause as
  unavailable (`0x42000000`) and Resume and Cancel enabled (`0x43000900`).
- `DoAction(0)` on Resume returned `true`; Pause became enabled again.
- `DoAction(0)` on Cancel returned `true` from both active and paused sessions.
  After the asynchronous worker/state update, the corresponding controls were
  named unavailable and reported `0x42000000`. The active-cancel state settled
  within 100 ms; paused-cancel settled within 60 ms.

The first active-cancel sample was taken after only 20 ms and still showed the
pre-update enabled state. A bounded follow-up observed the unavailable state;
the early sample is not treated as a failed action or as the final state.

## Limits and cleanup

This confirms AT-SPI `click` delivery and dynamic state mapping through the
private X11 accessibility bridge. It does not test Orca speech, focus
announcements, keyboard navigation, Wayland's live accessibility bridge, or
user-perceived announcement timing. Orca and Accerciser are not installed, and
no system package or persistent setting was changed. The app, private registry,
Xvfb server, D-Bus session, and temporary runtime directories were cleaned up.
