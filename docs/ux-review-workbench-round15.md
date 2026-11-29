# Workbench UX review: round 15

## Scope and setup

Reviewed the current shared ambient and per-conductor initial-temperature editor build. Built and launched `prototypes/workbench-ui/run.sh` with Rust 1.97.1 under managed i3 on Xvfb `:109`. Mesa reported that DRI3 was unavailable, so this was a UI interaction check using the software rendering path, not a performance review.

The app was captured directly from its X11 client window at **1000×700**. I also captured the app at its initial larger size, but did not obtain a verified 1256×756 client capture in this round. An earlier root-window capture went black while the app process remained alive; restarting i3 and the app restored stable direct-window captures. I stopped the interaction attempt after that bounded retry.

## Results

**Pass at 1000×700: wire selection and visible summary.** Clicking Outbound selected the corresponding hierarchy row and highlighted the matching conductor in the illustrative viewport. The inspector identified `Outbound wire`, showed its 0–200 °C profile range, and displayed `Convection 10 W/(m²·K)`. The selection summary says that initial temperature and shared ambient are editable, while derived values and convection are read-only. This confirms the convection value remains visibly presented as a parameter and is explicitly described as read-only.

**Temperature editing paths remain unverified.** At the minimum client size, the inspector opened at its top and the temperature controls were below the visible portion. Four wheel notches over the inspector and a Page Down attempt did not change the captured scroll position. Tab navigation moved visible focus through hierarchy/viewport controls and eventually showed focus on `Run 1 hour`; it did not bring a temperature input into view. Because Xvfb input and one root capture were unreliable in this session, these attempts do not establish an application scrolling or focus-order defect.

I could not exercise a valid initial-temperature edit, shared ambient edit, keyboard Apply, switching between wires to compare drafts/model values, or an invalid aluminum temperature. Consequently this round does not establish ambient persistence across selections, per-conductor initial-temperature isolation, invalid-range feedback, active-run locking, or model mutation/reset behavior.

The visible selection summary calls the ambient value “shared,” which signals that it is not conductor-specific. The actual field label and its explanation of which conductors share it were below the captured viewport, so I could not assess whether that scope is clear in the editor itself. Units were visible for the profile range (°C) and convection (W/(m²·K)); temperature input units and focus order were not verified.

## Screenshots

Temporary evidence under `/tmp`:

- `/tmp/electrocad-ux15-1000fresh.png` — direct 1000×700 client capture before selecting a wire.
- `/tmp/electrocad-ux15-select-outbound.png` — direct 1000×700 client capture after selecting Outbound; shows the profile range and read-only convection row.
- `/tmp/electrocad-ux15-ambient-focus.png` — direct 1000×700 client capture after keyboard navigation; the editor remains below the visible inspector area and focus is on `Run 1 hour`.

The first Xvfb session produced a black root capture during keyboard navigation, although the X server and app process remained alive. A fresh i3/app session restored screenshots. The black capture is not used as visual evidence.

## Limits and follow-up

No temperature editor workflow was validated live, and no 1256×756 capture was completed. Native Wayland, high-DPI scaling, a screen reader, active-run disabled-state announcements, and GPU pacing were not tested. No new backlog item is recorded from this pass because the observed scroll/navigation limitation could not be separated from Xvfb input behavior. Keep P1 #6 open until the shared and per-conductor temperature flows receive a complete hands-on check; keep native Wayland/high-DPI/accessibility checks under P1 #11.
