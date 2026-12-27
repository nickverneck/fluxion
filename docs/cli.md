# Headless project CLI

The `electrocad` binary runs a saved V1–V7 project with the existing
lumped resistive-discharge model and writes its time history as CSV.

```sh
cargo run -p electrocad-cli -- \
  --project design.json \
  --duration-seconds 3600 \
  --step-seconds 1 \
  --output results.csv
```

Use `--output -` to send CSV to standard output. The final time, cutoff event,
and energy residual are written to standard error, so the CSV can be piped or
redirected without mixing in the summary:

```sh
cargo run -p electrocad-cli -- --project design.json --output - > results.csv
```

The command validates the project and completes the requested simulation
before creating or truncating a CSV output file. Its physical scope is the
saved battery-equivalent circuit, two lumped conductor thermal states, and
resistive load. Routed lengths determine resistance and thermal mass.
Optional field exports are one-way filament calculations. See the
[experiments](experiments.md) for V7, thermal inputs and field-grid commands.

V7 supplies the empty and full voltages for linear OCV(SOC). The standalone
`electrocad-sim` command accepts `--empty-voltage-v` for the same model.
The `interval_` columns cover the last accepted duration. Other energy columns
are cumulative. Instantaneous circuit values use endpoint temperature.
Thermal runs additionally export the outer battery-inclusive balance as
`system_*` and `interval_system_*`. Wire Joule heat is an internal transfer.

A repeatable `--field-grid x,y,z,dx,dy,dz,nx,ny,nz` expands an origin and
positive spacings in meters into sample points with X varying fastest.

The battery may enable one Thevenin polarization branch in V6. Standard error
reports whether the branch is disabled or prints its `Rp` and `Cp` values. The
simulation CSV includes endpoint polarization voltage and branch parameters,
separate branch heat and stored-energy ledger terms, and explicit columns for
endpoint observables versus interval energy integrals. The branch assumes flat
nominal OCV and supports discharge only; it does not model charging or
electrochemical cell state. Wire Joule heating uses the exact interval
mean-square current as constant average power in the existing lumped thermal
step, with wire resistance sampled at average wire temperature.

For routed V2–V7 projects, the CLI can additionally export quasistatic
magnetic-field samples along the simulation reports. Supply one or more probe
points in SI meters and explicitly state how each route's positive current
maps to its stored vertex order:

```sh
cargo run -p electrocad-cli -- \
  --project routed-design.json \
  --duration-seconds 2 \
  --step-seconds 0.001 \
  --output simulation.csv \
  --magnetic-field-output magnetic-field.csv \
  --field-probe 0,0,0 \
  --field-probe 0,0.01,0 \
  --outbound-current-direction along \
  --return-current-direction against
```

`along` means conventional current follows the route's stored points;
`against` reverses that direction. Directions are explicit because the project
does not assert terminal-to-route endpoint connectivity. The sampler evaluates
the reported discharge current as steady at each report endpoint and uses the
ideal zero-radius filament-path model in vacuum. It does not model conductor
radii, current redistribution, induction, retardation, radiation, magnetic
energy, or transient Maxwell fields. Field rows retain their probe coordinates
and contain a stable error code if a probe lies on a route; the row is not
silently omitted or replaced by a zero field. Both CSV destinations are checked
against the project path and against each other before output files are opened.

When both CSVs target files, the CLI writes and flushes both in staging
directories beside their destinations before changing either existing file.
On Unix these directories and their staged files are created with mode 0700
and 0600, so CSV contents stay inaccessible to other users while staging. New
output files remain owner-only (0600); when replacing an existing output, its
permission bits are copied while the staged file remains inside the restricted
directory. On Windows, the staging directory and files inherit the destination
parent's ACL; anyone allowed by that ACL to list and read entries in the parent
may access staged data. Use an appropriately restricted output directory when
that matters.
It then moves existing files into backups, publishes both staged files, and
removes the backups after success. A staging failure leaves both destinations
untouched. A publication failure triggers rollback: new files are removed and
the previous files are restored. If rollback itself fails, the CLI reports the
staging directory paths and retains their backup files for recovery. If cleanup
alone fails after both outputs were published, the CLI reports the remaining
cleanup directory; both CSVs are complete and the previous file may remain
there. Existing permission bits are copied to the replacement where the
platform exposes them; file ownership, ACLs, and timestamps are not preserved.
Replacing an output path that is one of several hard links replaces only that
path; other hard links continue to refer to the previous file contents.
Concurrent CLI processes writing to the same output path are not coordinated.
Path checks and publication are separate filesystem operations, so a process
that creates or changes a destination during publication may be overwritten on
Unix or cause publication to fail on Windows.
The two paths cannot be made atomically visible as one operation, and a process
or machine failure during publication can leave a mixed pair or recovery
directory. When `--output -` sends the simulation CSV to stdout, that stream
cannot be rolled back; the magnetic-field file is staged and published
separately before the simulation CSV is written to stdout.
