# Independent native identity evidence review

**Date:** 2026-12-05
**Result:** Passed for the claims in `report.md`, with the X11 legacy-property note below.

A fresh reviewer verified all 26 original manifest entries and the release-binary digest. On native Wayland, the initial and renamed client records belong to the same client with `xwayland: false`, app ID/class `com.electrocad.workbench`, and title `ElectroCAD — 48 V discharge bench` changing to `ElectroCAD — wayland test`. The screenshots match the visible project-name edit. In Xvfb, both `WM_CLASS` values match the app ID and UTF-8 `_NET_WM_NAME` contains the expected initial title.

The X11 output also shows the em-dash title as mojibake in legacy `WM_NAME(STRING)`. GPUI 1.25.203 writes the same UTF-8 bytes to that legacy STRING property and to `_NET_WM_NAME(UTF8_STRING)`. The report does not claim the legacy property is correctly encoded. A follow-up changes the separator to ASCII and will verify both title properties.

Live New/Open transitions and X11 runtime title updates were not exercised. Cleanup records match the restored Ghostty-only desktop baseline.
