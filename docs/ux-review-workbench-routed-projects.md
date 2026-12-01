# Routed project workbench UX review

## Scope and setup

Two fresh critics reviewed V2 routed-project Open/Save on native Wayland at a
1000×700 client size. The project contained two SI conductor routes. The first
critic opened it, selected Outbound, changed AWG from 12 to 10, saved, and
reopened the file. A follow-up critic retested the UI fixes on the latest build.
Both used workspace 3; Ghostty on workspace 1 and Chrome on workspace 2 were
left untouched.

## Results

- V2 Open displayed the project as saved and selected the Battery role. The
  Outbound inspector showed a route-derived 5 m length and two segments, said
  route editing is unavailable, and stated that the viewport remains
  illustrative.
- Save and reopen preserved both route point arrays, the edited AWG value, and
  the derived 5 m length. The saved JSON remained schema V2 and had no scalar
  `length_m` field.
- Tab from Outbound AWG Apply went directly to Initial temperature, skipping
  the read-only length input and Apply controls. The first pass found the
  Initial temperature field visible but its label clipped above the Inspector.
  The follow-up retest confirmed both label and field remain visible.
- The first pass found the routed-length Apply button looked active although
  it did nothing. The follow-up confirmed its dim disabled appearance; clicking
  it left model/run status unchanged.
- Compact Save/Open notices and path-bearing errors previously wrapped full
  paths and pushed the hierarchy down. The follow-up confirmed one-line
  filename summaries for successful Open and missing-file error feedback. The
  full path and error remain available as the feedback's accessible name.

## Evidence

The first three screenshots show initial V2 behavior and findings. The
`after-fix` screenshots show the follow-up Wayland retest.

- [Tab skips routed length](ux-evidence/workbench-routed-projects-wayland/tab-skips-route-length.png)
- [Read-only Apply before its visual fix](ux-evidence/workbench-routed-projects-wayland/read-only-length-before-fix.png)
- [V2 project reopened after Save](ux-evidence/workbench-routed-projects-wayland/v2-reopened.png)
- [Read-only Apply after its visual fix](ux-evidence/workbench-routed-projects-wayland/read-only-length-after-fix.png)
- [Tab focus keeps the label visible](ux-evidence/workbench-routed-projects-wayland/tab-label-visible-after-fix.png)
- [Compact Open feedback](ux-evidence/workbench-routed-projects-wayland/compact-open-feedback-after-fix.png)
- [Compact missing-file feedback](ux-evidence/workbench-routed-projects-wayland/compact-open-error-after-fix.png)

## Limits and follow-up

Both reviews covered only 1000×700. AT-SPI inspection was not possible:
Orca, Accerciser, and pyatspi were unavailable, and a separate connection to
the reported AT-SPI bus address was refused. Screen-reader speech, larger or
high-DPI windows, and physical route rendering remain unverified. The viewport
continued to show its fixed illustrative scene and `NOT TO SCALE` label; it
did not depict the saved coordinates. Route point editing remains unavailable.
Cross-size and accessibility validation are tracked in
[`backlog.md`](backlog.md).
