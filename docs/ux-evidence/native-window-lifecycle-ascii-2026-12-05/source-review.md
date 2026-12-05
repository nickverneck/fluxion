# Independent source review

**Date:** 2026-12-05
**Result:** Passed with no blocking issue.

A fresh reviewer confirmed the ASCII title helper trims the project name, falls back to `ElectroCAD` for blank input, and emits `ElectroCAD - <name>`. Both Workbench construction paths initialize the title cache; rendering invokes `set_window_title` only when the project-derived string changes. The stable app ID is set once in `WindowOptions`.

The TestPlatform case covers blank and trimmed names, the initial title, a repeated render, and a changed project name. The source guard establishes idempotence, though the test does not instrument setter-call count. P2 #29's pinned role heading, compact scroll-caption rule, accessible arrow names, and two-size layout checks remain intact.

GPUI 1.25.203 writes ASCII title bytes to both X11 `WM_NAME/STRING` and `_NET_WM_NAME/UTF8_STRING`, and forwards the same title to Wayland. ASCII project names render correctly in both X11 properties. Non-ASCII project-name text may still be garbled in legacy `WM_NAME/STRING`; `_NET_WM_NAME` and Wayland support UTF-8.
