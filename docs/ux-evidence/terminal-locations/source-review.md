# V5 terminal-location source review

**Result:** No blocking correctness issues found.

A fresh reviewer inspected the project schema and migrations, typed location
validation and ID remapping, Workbench Open/dirty-state/route-edit/Save flow,
shared f64 viewport transform and Fit behavior, marker bounds and size,
geometry-free V1 suppression/picking, and simulation/energy invariance tests.

The review confirmed that V1–V4 readers remain strict, V5 requires both
metadata lists, route attachments and locations remain independent, and
terminal coordinates remain authoritative f64 SI project data. The reviewer
also found one stale sentence in `docs/project-format.md`; it was corrected to
describe the completed Workbench integration.

Validation was reviewed from the implementation run: 33 project tests, full
workspace tests, 377 prototype TestPlatform tests, strict Clippy, formatting,
checks, and the prototype build passed. The source reviewer did not rerun
those commands.
