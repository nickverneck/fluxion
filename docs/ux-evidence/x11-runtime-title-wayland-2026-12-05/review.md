# Independent X11 runtime-title evidence review

**Date:** 2026-12-05
**Result:** Passed.

A fresh reviewer verified all 23 original manifest entries and the release binary digest. The screenshots show the Project Name input at client coordinates x≈25–225, y≈119–155; the XTest helper clicked `(100,137)`, checked focus on window `0x200001`, and typed `X11 Lifecycle` into that field.

The X11 properties show `WM_CLASS` remains `com.electrocad.workbench` and both `WM_NAME` and `_NET_WM_NAME` update from the default title to `ElectroCAD - X11 Lifecycle`. The recorded Xvfb package version is 21.1.26-1, and cleanup confirms the app/server PIDs and Xvfb socket/lock are gone.

This verifies the in-memory X11 title update. It does not test saving/reopening, simulation behavior, Wayland, or accelerated rendering; the report records the Xvfb DRI3 warning.
