#!/usr/bin/env bash
# Run the CPU fixtures from any directory. Keep each run in its own directory.
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 1 )) || [[ ${1:-} != "" && $1 != --references ]]; then
    echo "usage: bash experiments/run.sh [--references]" >&2
    exit 2
fi
out=$(mktemp -d "${TMPDIR:-/tmp}/electrocad.XXXXXXXX")
echo "Writing time series to $out"
cargo test --locked --workspace --quiet
cargo build --locked --release -p electrocad-cli -p electrocad-simulation --bins
cargo build --locked --release -p electrocad-circuit -p electrocad-electromagnetics \
    -p electrocad-simulation -p electrocad-cli --example winding_project \
    --example switched --example coupled_loops --example transformer --example drive --example sheet
bin=target/release
examples=$bin/examples
"$bin/electrocad" --project experiments/discharge.json --duration-seconds 20 --step-seconds 0.125 \
    --output "$out/discharge.csv"
"$bin/electrocad-sim" --capacity-ah 250 --load-ohm 2 --wire-length-m 0.5 \
    --wire-conductivity-w-m-k 400 --wire-emissivity 0.6 \
    --battery-heat-capacity-j-k 1000 --battery-conductance-w-k 2 \
    --duration-seconds 3600 --step-seconds 1 --output "$out/thermal.csv"
"$examples/winding_project" 64 >"$out/winding.json"
"$bin/electrocad" --project "$out/winding.json" --duration-seconds 2 --step-seconds 0.5 \
    --output "$out/winding.csv" --field-grid -0.02,-0.02,0.03,0.01,0.01,0.01,5,5,5 \
    --outbound-current-direction along --return-current-direction along \
    --magnetic-field-output "$out/grid.csv"
"$examples/switched" 1e-6 >"$out/switched.csv"
"$examples/coupled_loops" 4000 512 0.001 >"$out/coupled.csv"
"$examples/transformer" 1024 50 8 >"$out/transformer.csv"
"$examples/drive" 0.002 0.001 >"$out/motor.csv"
"$examples/drive" 0 0.001 2 >"$out/chain.csv"
"$examples/drive" 0 0.001 10 >"$out/light.csv"
"$examples/sheet" 64 planar >"$out/planar.csv"
"$examples/sheet" 64 coaxial >"$out/coaxial.csv"
if [[ ${1:-} == --references ]]; then
    for study in discharge electrothermal switched coupled transformer drive sheet; do
        python3 "docs/benchmarks/${study}_reference.py" | tee "$out/${study}_reference.txt"
    done
fi
echo "Completed experiments in $out"
