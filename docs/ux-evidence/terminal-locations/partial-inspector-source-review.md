# P2 #39 partial terminal inspector source review

**Result:** No blocking correctness or state-management issues found.

A fresh reviewer inspected the fixed Battery positive/negative and Load A/B
slot enumeration, instance-and-terminal keyed lookup, exact f64 SI coordinate
presentation, absent-state copy, accessibility descriptions, and the existing
project lifecycle handling.

Saved slots expose the terminal identity, instance ID, and explicit point-symbol
semantics. Missing slots explicitly say that no project-space location is
saved and that no position or pose is inferred. Project validation guarantees
the allowed role pairs and rejects duplicate targets, so the inspector lookup
cannot encounter conflicting locations in a valid project. Open, route edits,
Save, and reopen continue to preserve locations independently from V4 route
attachments.

This review was source-only and did not rerun tests. The implementation report
records the validation run; the separate [native Wayland review](partial-inspector-wayland.md)
contains visual and AT-SPI evidence.
