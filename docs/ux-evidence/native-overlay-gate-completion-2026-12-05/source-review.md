# Independent source and evidence review

Fresh review completed 2026-12-05 by an agent that did not run the UI or edit source.

## Banner evidence

- Confirmed the click point was inside the visible banner using pixel `(950,300) = (53,36,31)` in both 3840×2160 frames.
- Independently compared the banner crop `(330,235)`–`(1060,330)`, viewport crop `(435,155)`–`(1160,632)`, and Battery-selection crop `(100,430)`–`(435,540)`: each had zero changed pixels.
- Verified that recorded screenshot hashes match the files.
- Confirmed the after-click screenshot is 0.600 s after the before-click screenshot and the recovery screenshot is 9.356 s after the after-click screenshot. The app log is untimestamped; it cannot support a more exact recovery interval.

## Gesture source review

- `prototypes/workbench-ui/src/main.rs` around lines 17067–17075 places the top camera toolbar at `top(12).right(12)` and marks the wrapper `.occlude()`. The children begin flush with the wrapper, so blank scene one pixel above the wrapper can receive pointer down and a 3 px release can land on Reset.
- The six-button View gizmo is a separate `.occlude()` panel. `prototypes/workbench-ui/src/viewport.rs` around lines 224–239 defines it as 150×196 px with snap buttons at least 12 px inside the panel; that geometry cannot support a sub-4 px blank-canvas release to a snap button.
- The TestPlatform overlay regression in `main.rs` around lines 25279–25295 covers a 3 px canvas-started release over an occluding overlay, confirms captured pointer-up delivery, and asserts no overlay action and no canvas pick. It uses a simulated pick counter, not a native scene mesh.

## Review outcome

The native banner and Reset gesture observations are supported by the archived captures and input logs. The correct native gesture target is Reset, not a snap-grid button. The report preserves the limitation that native selection stability alone does not prove pick suppression at that point.
