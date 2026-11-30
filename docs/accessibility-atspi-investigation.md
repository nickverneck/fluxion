# AT-SPI investigation — 2026-11-30

## Findings

- The current Hyprland session has a D-Bus accessibility bus and a running
  `at-spi2-registryd` (package `at-spi2-core 2.62.2-1`). Querying
  `org.a11y.Status.IsEnabled` returns `false`.
- `orca`, `accerciser`, and the Python `pyatspi`/`atspi` modules are not
  installed. The registry is present, but no screen reader is currently
  enabling accessibility on the session bus.
- The pinned GPUI/Bite dependency graph includes `accesskit_unix` through
  `bite-gp-linux`. Its Linux backend creates an AccessKit adapter, and the
  adapter's event loop activates/deactivates its tree in response to the
  AT-SPI bus `IsEnabled` property. Thus GPUI has an AT-SPI bridge; the previous
  `IsEnabled=false` result describes the current assistive-technology state,
  not proof that ElectroCAD lacks an adapter.
- `gdbus` and `busctl` are installed and can inspect D-Bus interfaces. `Xvfb`,
  `xvfb-run`, and `dbus-run-session` are also installed, so an isolated X11
  session is available for a reversible programmatic tree inspection without
  changing the user's Hyprland workspace or persistent settings.

The live property and installed-package checks above are verified facts. The
reason `IsEnabled` is false is inferred from the absence of a screen reader and
from AccessKit's event loop: it follows the status property and only publishes
an active tree while the bus reports accessibility enabled. This initial
investigation did not verify an ElectroCAD tree or screen-reader speech; a later
private-session tree inspection is recorded in the
[round-33 AT-SPI report](ux-review-workbench-round33-atspi-tree.md).

## Follow-up status

The private Xvfb/D-Bus tree inspection is complete. It confirmed the Run and
unavailable action names and Button roles, exposed a disabled-state mapping
bug, and verified the prototype-local adapter backport. It changed no persistent
settings. The report documents the command and before/after state masks.

Real Orca announcements remain unverified because no screen reader is
installed; do not treat programmatic tree inspection as a screen-reader
usability pass. Round 37 has now verified programmatic AT-SPI action delivery
and Run/Pause/Resume/Cancel state changes during active, paused, and canceled
simulation sessions; see the [round-37 action report](ux-review-workbench-round37-atspi-actions.md).


## Round-33 follow-up

The proposed private-session check was completed in
[the round-33 tree report](ux-review-workbench-round33-atspi-tree.md). It
confirmed the old adapter exposed AccessKit-disabled Buttons as Enabled and
Sensitive, then verified the prototype-local backport removes both bits.
Spoken announcements remain unverified because no screen reader is installed.
The active-run and action transitions were subsequently checked in a private
session; see [round 37](ux-review-workbench-round37-atspi-actions.md).
