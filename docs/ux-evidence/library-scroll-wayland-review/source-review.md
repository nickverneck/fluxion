# Library wheel routing: independent source review

Date: 2026-12-08

Review scope: read-only source and test inspection for backlog P2 #8 and its Library subtask.

## Findings

- Design and Library use separate scroll handles. The active tab selects the handle tracked by the sidebar panel, which uses vertical overflow and stops wheel propagation: [`main.rs`](../../../prototypes/workbench-ui/src/main.rs#L12339), [`main.rs`](../../../prototypes/workbench-ui/src/main.rs#L12358).
- The viewport applies zoom only in its `SurfaceEvent::Scroll` handler: [`main.rs`](../../../prototypes/workbench-ui/src/main.rs#L24559). The pinned GPUI 1.25.203 event implementation hit-tests scroll callbacks and overflow handlers; overflow is processed before the sidebar's propagation stop.
- The TestPlatform regression sends a synthetic −64 px wheel event at the Library center and verifies that Library offset changes within bounds while Design and Properties offsets, camera, selected role, project/model, results, and viewport listener count stay unchanged: [`main.rs`](../../../prototypes/workbench-ui/src/main.rs#L47118). It runs at 1000×700 and 1256×756: [`main.rs`](../../../prototypes/workbench-ui/src/main.rs#L47320). These are GPUI test events, not physical input.
- The regression asserts more than 1 px overflow and bounded scrolling, rather than exact expected scroll extents. Prior layout measurements record 1572 px at 1000×700 and 1146.5 px at 1256×756 in the [Library scroll follow-up](../library-scroll-wayland-2026-12-04/report.md).
- The native Wayland review in [`report.md`](report.md) reached lower Aluminum fields/actions using a transient UInput device. This confirms compositor-delivered injected scroll events at both sizes but does not establish input delivery from a physical wheel or trackpad.

## Conclusion

No source blocker was found. The existing source and TestPlatform coverage support the intended routing and side-effect behavior. Keep P2 #8 and its Library hardware subtask open until physical wheel/trackpad input is observed at both target sizes. Do not treat GPUI TestPlatform events or UInput-generated events as physical-device evidence.
