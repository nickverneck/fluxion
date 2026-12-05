# Independent evidence review

**Date:** 2026-12-05
**Result:** Passed for the claims in `report.md`.

A fresh reviewer verified all 55 archived manifest entries, the release binary/source/fixture digests, and the opened V1 fixture hash. The Wayland records and screenshots support native startup identity/title, a Project Name edit, and the Open → Replace title transition. X11 properties support both `WM_CLASS` values and matching ASCII `WM_NAME(STRING)` / `_NET_WM_NAME(UTF8_STRING)` at startup.

The report correctly leaves X11 runtime title change unverified because the XTest helper's `(145,158)` click target was guessed rather than confirmed to hit the Name field. The reviewer confirmed the prototype has no New-project action; the similarly worded values are project-state labels. Cleanup snapshots match the saved baseline, both process lists are empty, and no project was saved or simulation run.

GPUI's legacy `WM_NAME/STRING` encoding can still garble non-ASCII project names; the UTF-8 `_NET_WM_NAME` and Wayland title support UTF-8.
