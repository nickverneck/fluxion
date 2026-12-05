# Project-aware CLI source review

## Review scope

Independent review of the new `electrocad-cli` workspace package, its project
runner, tests, dependency graph, and usage documentation. The review included
the same-file hard-link guard added after the first review pass. No production
source was changed during this review.

## Findings

- **Project and model boundary:** The runner reads one saved document through
  `Project::from_json`, so strict V1/V2/V3 decoding and `SimulationModel`
  validation remain owned by the project/simulation crates. It starts from
  `project.model().initial_state()` and calls the existing `run_until` and
  `write_csv` APIs; it does not introduce a parallel physics path or geometry
  dependency. Dependency direction is `cli → project → simulation`, so there
  is no cycle.
- **Input validation and output safety:** The project is parsed and the run is
  completed before the CSV output file is opened. Invalid project/time inputs
  leave an existing output untouched. The runner rejects canonical path,
  symlink, and same-file aliases to the input project. Unix device/inode
  metadata and Windows volume/file-index metadata cover hard links on those
  platforms; the hard-link regression test passes on this Linux host.
- **Determinism and streams:** A non-default V3 project fixture is compared
  byte-for-byte with CSV produced directly by `run_until` plus `write_csv`.
  Repeated runs produce identical bytes. The process integration test verifies
  CSV alone on stdout and the final time/energy residual summary on stderr.
- **Model scope:** Help and `docs/cli.md` correctly state that this runner
  simulates the saved lumped resistive-discharge model, not routed geometry,
  electromagnetic fields, or spatial thermal distributions. It does not
  overstate the model fidelity.
- **Platform limit:** This review and runtime hard-link test ran on Linux. The
  Windows standard-library metadata branch and Windows hard-link test were
  source-reviewed but not executed here. The fallback for targets other than
  Unix/Windows only compares canonical paths and does not detect hard links.

I found no remaining source or documentation blocker for the supported Linux,
macOS, and Windows desktop targets.

## Validation

- `cargo test -p electrocad-cli` — 7 unit tests and 3 process integration
  tests passed, including hard-link source preservation.
- `cargo clippy -p electrocad-cli --all-targets -- -D warnings` — passed.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

