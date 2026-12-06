# Headless project CLI

The `electrocad` binary runs a saved V1, V2, or V3 project with the existing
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
resistive load; it does not solve project geometry, electromagnetic fields, or
spatial thermal distributions. `electrocad-sim` remains the built-in demo and
parameter-override command.

For routed V2/V3 projects, the CLI can additionally export quasistatic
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
Validation and simulation failures leave existing outputs untouched. The pair
is not published transactionally: a filesystem error while writing the second
CSV can leave the first CSV updated.
