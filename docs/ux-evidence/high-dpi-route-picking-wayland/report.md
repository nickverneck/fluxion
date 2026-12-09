# High-DPI V2 route-picking check — incomplete

## Outcome

The requested V2 saved-route and terminal picking checks could not be completed. The current-head Workbench rendered a native Wayland V1 default scene at 1.25×, but the V5 fixture was not loaded, so no Outbound/Return route pick, authored terminal pick, blank-canvas miss, camera-control miss, Results invariant, or 1256×756 V2 check is claimed.

## Build and environment

- Repository revision: `d1717d3a8800f56c2d97d705f29d5d6e991906cd` (clean committed source at start).
- Source file SHA-256: `b5adbfe6bdf12571574ccb200b1c73b441fb944b88c9c696a19810118ff3e7db`.
- Built release binary with `cargo +1.97.1 build --release --manifest-path prototypes/workbench-ui/Cargo.toml`; build completed successfully. Source, binary, and fixture hashes are in [source-fixture-sha256.txt](source-fixture-sha256.txt).
- Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160. Baseline scale was 1. The test used temporary compositor scale 1.25 on workspace 4.
- Input was synthetic via Hyprland compositor pointer injection. No physical pointer interaction or spoken screen-reader output was tested.

## Evidence and limitation

At logical client size 1000×700 and output scale 1.25, Hyprland reported a native Workbench client at `(100,100)`, and `grim` captured a 1250×875 pixel client crop ([initial capture](initial-1000x700.png), [client snapshot](clients-1000x700.json)). This establishes compositor crop dimensions and visible V1 rendering; it does not expose the internal wgpu backing-buffer dimensions. The screenshot is the built-in example, not the V5 fixture.

A synthetic click at local logical `(88,170)` activated Open; the resulting capture shows the file chooser over the client area ([open-dialog capture](open-dialog-1000x700.png), [input events](input-log.jsonl)). Three launches were attempted before the coordinator stopped retries. The first PID 1117524 briefly mapped then disappeared before input; the managed PID 1117687 ended with status 143 (SIGTERM) after the Open/portal interaction, with empty stdout/stderr; a second detached PID 1119339 was absent before test input. The timing of PID 1117687 correlates with opening the chooser, but neither the SIGTERM sender nor its cause was established. Process evidence is in [process metadata](process-exit-metadata.txt) and [stdout](workbench.stdout.log). AT-SPI could not find the Workbench PID in its desktop tree; the failed query is recorded in [AT-SPI query error](atspi-query-error.txt).

The session did not reach a reliable project-loaded state. Following the coordinator's instruction, no further app launches were attempted.

## Restoration

The live monitor scale was restored to 1 with no persistent monitor configuration changes. Final monitor is HDMI-A-1 3840×2160 at scale 1; workspace 4 is active as at baseline; original Ghostty and Chrome clients remain; Workbench and dialog windows are absent; cursor is restored to `(3839,1078)`. Toolkit accessibility and screen-reader settings are both `false`, matching baseline. See `monitors-before.json` / `monitors-after.json`, workspace/client snapshots, cursor files, and the `*-after.txt` accessibility files.

No application source was edited and no commit was made. This artifact is a partial feasibility capture, not a pass for V2 picking.
