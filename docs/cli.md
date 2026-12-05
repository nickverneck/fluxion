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
