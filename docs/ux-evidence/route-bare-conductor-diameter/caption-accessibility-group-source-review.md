# Selected-wire caption: final source review

Fresh independent review of the explicit Group role found no source blockers. Routed conductor selection adds the role and full description to the concise caption; the caption remains nonfocusable. TestPlatform locates that exact node and verifies its Group role, accessible name, and description, while the existing two-size checks cover visible bounds, Tab neutrality, and unchanged design and simulation state.

The reviewer recommended asserting nonfocusability directly in TestPlatform. A follow-up assertion now checks `focusable: false` on the exact caption node; the focused and full test suites pass. The [final native Wayland retest](caption-accessibility-group-wayland.md) confirms the role maps to a nonfocusable Panel in AT-SPI at both sizes.
