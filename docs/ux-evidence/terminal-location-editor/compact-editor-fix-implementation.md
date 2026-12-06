# Terminal-location compact editor follow-up — P1 #43

## Change

At 1000×700, an invalid Apply could place the Cancel action below the Properties viewport. The error handler also created a new scroll target with no prepainted bounds, so its reveal request did nothing. The editor now uses the target attached to the live action row and requests its reveal during that row's next prepaint. Apply, Remove, and Cancel share one action row. Reducing the editor's vertical child gap from 4 px to 1 px saves 9 px while preserving the complete error message and its accessible status name.

Saved coordinates display one axis per line, keeping each signed value together across the available Properties width. Draft fields remove their inner horizontal padding and set no-wrap text so compact coordinate inputs keep values such as `-123.456` on one line. This changes presentation only; saved SI `f64` values, parsed inputs, serialization, and project or simulation state are unchanged.

## Regression coverage

TestPlatform checks both 1000×700 and 1256×756:

- Blank Apply retains the draft and reports the finite-X validation error.
- Apply remains focused after an invalid click; Tab focuses Cancel and Shift+Tab returns to Apply, with both action bounds inside Properties.
- Saved negative coordinate rows remain single-line text elements.
- Long negative draft values remain exact and their coordinate controls retain single-line bounds.

The TestPlatform backend does not provide a complete native AccessKit tree. The test therefore pairs painted bounds and focus handles with the shared accessible status/name source checks. The previous native Wayland failure is recorded in [the initial critic report](../terminal-locations/editor-wayland-critic.md). A fresh independent source review found no blocker, and the native retest passed both sizes; see the [source review](compact-editor-fix-source-review.md) and [Wayland review](compact-editor-fix-wayland-review.md).

## Validation

Using Rust 1.97.1 and `prototypes/workbench-ui/Cargo.toml`:

| Command | Result |
|---|---|
| `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support terminal_location` | 18 passed, 0 failed |
| `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` | 392 passed, 0 failed |
| `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` | Passed |
| `cargo +1.97.1 check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support` | Passed |
| `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml` | Passed |
| `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` | Passed |
| `git diff --check` | Passed |

No dependencies, schema, or simulation calculations changed. Native Wayland at 1000×700 and 1256×756 confirmed the complete validation status and action row remain visible, Tab/Shift+Tab show complete focus rings, and saved/draft `-123.456` values remain readable. The disposable V5 save diff changed only the terminal-location list; model and route metadata remained unchanged. The one initial Set action required a Properties scroll at 1000×700, as documented in the [Wayland report](compact-editor-fix-wayland-review.md).
