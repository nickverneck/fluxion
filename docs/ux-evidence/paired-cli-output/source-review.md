# Paired CLI output source review

Review date: 2026-12-05
Scope: independent review of the uncommitted paired simulation/field CSV
publication implementation in `crates/cli`. No production source was changed
during this review.

## Findings

### Blocking: staging data can be readable before replacement permissions are applied

`create_unique_transaction_dir` calls ordinary `create_dir` and `stage_output`
uses ordinary `OpenOptions::create_new` (`output_transaction.rs:271–307`). On a
typical Unix `umask 022`, that yields a traversable `0755` transaction directory
and a readable `0644` staged CSV. The CSV is written and flushed before the
existing destination permissions are read and applied (`output_transaction.rs:170–215`).

When replacing an existing `0600` output in a shared, traversable parent (for
example `/tmp`), another local user who can enumerate the predictable
PID/sequence directory name can read the complete staged CSV during this
window. This differs from the previous direct-open behavior, which kept the
existing file's restrictive mode while truncating/writing it. The module
describes these as private staging directories, but the current Unix mode does
not make them private. Use owner-only staging permissions before writing and
add a regression that observes permissions during the write callback. Define
the Windows ACL behavior explicitly; only cross-compilation was verified here.

### Non-blocking compatibility limitation: hard-link relationships change

Publication replaces the named path by rename. If a single output destination
has another hard link, the requested path points to the new CSV afterward while
the other hard link continues to reference the previous file contents. The
other link is not corrupted or deleted, and two requested outputs that resolve
to the same inode are rejected, but this differs from the earlier in-place
`File::create` behavior, where writing through either link changed the shared
inode. Document this explicitly or choose to reject multiply-linked
destinations on supported platforms.

## Verified behavior

- Both files are completely staged before destination changes. Existing files
  are moved to same-filesystem backups; publish errors remove installed files
  and restore moved backups. A failed rollback keeps and names recovery
  directories. Backup cleanup failure leaves the old copy and reports its path.
- Staging create/write failures are tested with both old output pairs and
  absent destinations. Backup rename, second publish rename, rollback rename,
  and backup cleanup failures have injected tests. The tests cover rollback
  restoration and preserving discoverable recovery data.
- Output alias validation canonicalizes non-dangling symlinks before the
  transaction. I ran the built CLI with `--output` pointing to a symlink to a
  regular file: the symlink remained intact, the target was replaced with the
  generated CSV, and the CLI completed successfully. Existing validation also
  rejects dangling output symlinks, non-regular destinations, project aliases,
  and aliases between the two outputs.
- Per-output rename steps are on the destination filesystem, but the pair is
  not atomically visible together and process/machine crashes can leave mixed
  generations. The implementation documentation states this. `--output -`
  also cannot be rolled back; the field file is published before the simulation
  CSV is written to stdout, as documented.
- Existing permission bits are copied, but ownership, ACLs, and timestamps are
  not preserved. Windows runtime behavior was not tested.

## Validation run independently

| Command | Result |
|---|---|
| `cargo test -p electrocad-cli --quiet` | Passed: 26 unit + 3 integration tests |
| `cargo test --workspace --quiet` | Passed: 189 tests across workspace crates |
| `cargo clippy -p electrocad-cli --all-targets -- -D warnings` | Passed |
| `cargo fmt --all -- --check` | Passed |
| `git diff --check` | Passed |
| `cargo check -p electrocad-cli --all-targets --target x86_64-pc-windows-gnu` | Passed; compile-only, no Windows runtime verification |

## Review conclusion

The rollback algorithm and its tested filesystem-failure paths have no
identified data-restoration blocker. Do not accept this source snapshot until
staging permissions prevent the temporary disclosure described above. The
hard-link behavior is a separate compatibility limitation and should be
documented. The pair is rollback-aware, not crash-atomic.
