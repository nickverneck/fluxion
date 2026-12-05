# Independent source review

**Date:** 2026-12-05
**Result:** Passed with no blocking source issues.

A fresh reviewer confirmed that `WindowOptions.app_id` sets `com.electrocad.workbench` before the window is mapped. The render path updates the native title only when it differs from `ElectroCAD — <trimmed project name>`, with `ElectroCAD` as the blank-name fallback. The title setter does not affect simulation state.

The GPUI test verifies formatting, the built-in project's initial title, and a runtime name change. It changes the project-name field directly, so it does not replace native testing of actual New/Open paths. GPUI 1.25.203 exposes the initial app ID and runtime title APIs; Linux Wayland maps them to `xdg_toplevel`, while X11 maps them to `WM_CLASS` and title properties. No additional dependency or GPUI fork is needed.
