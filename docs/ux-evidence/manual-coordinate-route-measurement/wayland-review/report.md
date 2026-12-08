# Manual XYZ route measurement: native Wayland review

**Result:** The manual XYZ route target works through the native Wayland UI at 1000×700 and 1256×756. Typed `(3, 4, 12) m` from saved Outbound P1 at the origin produced a 13 m straight-line separation. Invalid `1e309` shows an inline finite-SI-metre error and clears the previous result. Typed `(0, 0, 0) m` produces 0 m; the accessibility description and wide native view state that zero separation does not imply contact or electrical connectivity.

## Runtime and fixture

- Hyprland 0.57.2; `WAYLAND_DISPLAY=wayland-1`; the workbench reported `xwayland=false` at both window sizes.
- Fresh prototype process, PID 692077. It was run on workspace 3 at client sizes 1000×700 and 1256×756.
- Opened the existing fixture directly: [`70-point-outbound-route.json`](../../selected-point-context-wayland-2026-12-01/70-point-outbound-route.json).
- Runtime and compositor details are in [`environment.txt`](environment.txt); the initial desktop state is in [`desktop-baseline.txt`](desktop-baseline.txt).

## Interaction results

- Selected the routed Outbound conductor and measured P1→P70 in **Same route** mode. The compact inspector showed a 17.2638 m chord and 17.934 m centerline path; the accessible description retained full-precision SI values. See [same-route capture](same-route-70-1000.png) and [tree snapshot](same-route-70.json).
- Changed to **Other route**. The previous result cleared. P1→P1 on Return produced 0 m straight-line separation and the zero-contact/connectivity caveat; no centerline value appeared. See [mode capture](other-route-mode-1000.png) and [measured capture](other-route-measured-1000.png).
- Changed to **XYZ coordinate**. The previous cross-route result cleared, and the first X input received focus. The visible fields are named X (m), Y (m), and Z (m).
- Native compositor keyboard input confirmed Tab focus order X → Y → Z → Measure. Return activated the focused Measure button. Pointer and AT-SPI button activation also worked. Focus snapshots are [`xyz-focus-x.json`](xyz-focus-x.json), [`xyz-focus-y.json`](xyz-focus-y.json), [`xyz-focus-z.json`](xyz-focus-z.json), and [`xyz-focus-measure.json`](xyz-focus-measure.json).
- Typed `(3, 4, 12)` in the three coordinate fields. The result says only “3D straight-line separation: 13 m”; it reports no centerline path. See [1000×700 result](xyz-result-13m-1000.png) and [1256×756 result with full caveat](xyz-13m-1256.png). The full-precision accessible result is in [`xyz-measure-after-return.json`](xyz-measure-after-return.json).
- Replaced X with `1e309`. The previous result disappeared as soon as the draft changed. Measuring displayed “The X coordinate must be finite SI metres” beside the controls. See [cleared-result capture](invalid-draft-cleared-result-1000.png) and [error capture](invalid-coordinate-error-1000.png).
- Typed `(0, 0, 0)`. The result is 0 m. The complete caveat was visible at 1256×756 in [this capture](xyz-zero-1256-result-visible.png); the accessible result description includes the same warning in [`xyz-zero-distance.json`](xyz-zero-distance.json).

## State, layout, and UX finding

The fixture stayed saved, the route/component values remained unchanged, and no simulation run or report sample was created. The visible run status remained “Project opened · next run starts at t = 0 s”; simulation result metrics and energy values stayed unavailable placeholders. The fixture hash matches `HEAD`. See [`state-comparison.json`](state-comparison.json).

At 1000×700, the initial zero-distance result view shows `0 m` while the remainder of the result card, including the contact/connectivity caveat, extends below the inspector's visible area. The AT-SPI description includes the caveat; at 1256×756 the complete warning is visible after repositioning the inspector. This is a verified compact-layout discoverability issue, recorded as a P2 follow-up in [`docs/backlog.md`](../../../backlog.md).

No other actionable issue was observed. In particular, route modes still work, switching modes clears prior results, coordinate edits clear stale results, and the manual target remains view-only.

## Accessibility and review limits

AT-SPI exposed the field names, roles, descriptions, focus states, and activation actions after temporarily enabling `org.a11y.Status.IsEnabled`. The application was not tested with spoken screen-reader output; Orca was unavailable in the session. Hyprland compositor keyboard injection successfully delivered digits, Tab, and Return. The test used the existing TestPlatform evidence described in the [implementation report](../implementation.md) only as context; this report records native UI behavior.

## Restoration

Closed the workbench without saving, restored the original active workspace and cursor position, and returned both accessibility flags to their original disabled values. The post-review workspace, clients, cursor, accessibility flags, and process check are in [`restoration-checks.txt`](restoration-checks.txt). No commit or push was made.
