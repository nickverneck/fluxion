# GPUI callback-family diagnostic port to current Workbench

Date: 2026-12-07

Current ElectroCAD base: `58e1150d9ac2466d7d55eda1bb521100135556ed` (`Improve compact overflow discoverability`)

Scope: isolated temporary source port and validation only. No native desktop capture was performed.

## Result

The reviewed `combined-temporary-source.patch`, originally authored against `a5195b0`, applies cleanly to a fresh worktree at `58e1150`. `patch --dry-run -p1` accepted all eight patch targets without rejects; applying it changed five copied GPUI authoring files and the Workbench manifest, lockfile, and `src/main.rs`.

The current compact Properties UI remained present after the patch: `ScrollContentCue`, `inspector_title_display`, the short visual conductor titles, and their TestPlatform checks are still in the patched Workbench source. The diagnostic changes are confined to the temporary worktree and its copied dependency source; the main checkout and product source were not modified.

The dependency source was copied from the locally cached pristine `bite-gp-authoring-1.25.203` registry package into `target/gpui-prepaint-temp/bite-gp-authoring-1.25.203`; the temporary worktree's `bite-gp-authoring` symlink points to that copy. The Cargo registry source was not edited. The app Cargo patch points at this worktree-local copy.

## Validation

All commands ran in `/tmp/electrocad-gpui-callback-family-current`. Build artifacts used `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/electrocad-gpui-callback-family-current`.

- `patch --dry-run -p1 < docs/ux-evidence/gpui-measure-callback-family-scout/combined-temporary-source.patch` — passed for all eight files.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler` — 357 passed, 0 failed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler,gpui-test-support` — 416 passed, 0 failed. This includes the current compact cue regressions and the callback summary closure/bounded-sample tests.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler,gpui-test-support --all-targets -- -D warnings` — passed.
- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml` — passed. The only warning is the pre-existing pinned GPUI `RunnableMeta` unused import.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler` — passed; produced the debug binary at `/home/nick/dev/fluxion/target/electrocad-gpui-callback-family-current/debug/electrocad-workbench-prototype`.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check` and `git diff --check` — passed.

The temporary GPUI source contains the nested mixed-family accounting test from the reviewed patch. The app test command does not compile dependency unit tests; the earlier scout report documents that the normalized GPUI crate test target cannot be built because upstream test-support APIs/assets are missing. That limitation remains.

## Reproduction details

Base commit: `58e1150d9ac2466d7d55eda1bb521100135556ed`
Diagnostic patch SHA-256: `bd7808d405e7f5a5552d23b64502bb361aafcf09a0d826ca4366693543862ab5`

Debug binary SHA-256: `303ab235e6d1ec3bae75ab1c565ea350e164af176bb14454070a094659878ea5`

The exact source artifact is [the reviewed combined temporary source patch](../gpui-measure-callback-family-scout/combined-temporary-source.patch). It includes the opt-in root-prepaint attribution needed by the app, plus family classification and closure reporting. It remains temporary; this port does not approve the profiler-only `DrawPhases` payload fields as a public GPUI API change.

No desktop or Wayland state was touched. The current-source native captures remain a separate next step after independent review of this port.
