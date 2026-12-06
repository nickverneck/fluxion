# Magnetic-field CLI — Windows portability follow-up review

## Result

The Windows compile blocker is resolved. The CLI no longer calls unstable
`std::os::windows::fs::MetadataExt` methods. Windows output identity checks
use the existing `same-file` library; Unix continues to use standard-library
device/inode metadata. I found no blocker in the revised path-identity flow or
the magnetic-field export.

## Dependency assessment

- The CLI declares exact version `same-file = 1.0.6` under
  `[target.'cfg(windows)'.dependencies]`; Linux and macOS do not compile or
  link it.
- Version 1.0.6 is already present in the workspace lockfile, so this change
  adds no new package version. The Windows-target dependency graph resolves
  `same-file` through the CLI.
- The crate is dual licensed `Unlicense/MIT`. Its cached README states an MSRV
  of Rust 1.34.0; its packaged Cargo manifest does not declare `rust-version`,
  so Cargo metadata reports that field as unknown. Either is below the
  workspace's Rust 1.97.1 toolchain.
- The published crate describes itself as a safe cross-platform file identity
  helper. Its Windows implementation uses `winapi-util` to keep file handles
  open while reading file identity, avoiding project-owned unsafe FFI and the
  unstable standard-library methods. The dependency is appropriate for the
  narrow Windows hard-link check. It is an older stable release; broader
  Windows runtime/filesystem testing remains open.

## Path validation review

Existing destinations are canonicalized, then same-path and file-identity
checks cover symlinks and hard links. Nonexistent destinations resolve their
existing parent and retain the requested filename. Dangling output symlinks
are rejected because following them during `File::create` could alias the
other output. Parse, routed-geometry, simulation, and alias validation all
complete before the output files are opened.

The CLI still does not publish two CSV files transactionally. If the first
write succeeds and a later filesystem operation for the second file fails, the
first destination can already be changed; this limit is documented in
`docs/cli.md` and backlog P3 #8. Targets outside Unix and Windows use canonical
path comparison only, so separate hard-link names are not detected there.
Windows compilation was checked, but Windows runtime and filesystem behavior
were not exercised.

## Validation

- `cargo test -p electrocad-cli --quiet` — 18 unit tests and 3 integration
  tests passed.
- `cargo clippy -p electrocad-cli --all-targets -- -D warnings` — passed.
- `cargo fmt --all -- --check` and `git diff --check` — passed.
- `cargo check -p electrocad-cli --all-targets --target x86_64-pc-windows-gnu`
  — passed, including Windows-specific tests and file identity code.
- Cargo reports `same-file 1.0.6` as Unlicense/MIT; the packaged README gives
  its MSRV as 1.34.0, while the manifest omits a `rust-version` field.

The field implementation remains the existing ideal zero-radius filament,
vacuum, steady-current sampler. This review does not validate Windows runtime
behavior or extend the model to induction, magnetic energy, or full Maxwell
fields.
