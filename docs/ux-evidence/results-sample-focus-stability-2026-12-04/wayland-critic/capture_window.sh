#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 4 ]]; then
  echo "usage: $0 LABEL WIDTH HEIGHT PID" >&2
  exit 2
fi

label=$1
width=$2
height=$3
pid=$4
base="$(dirname "$0")"
full="/tmp/fluxion-live-${pid}.png"

/usr/bin/python3 "$base/capture_tree.py" "$pid" "$base/$label.json" \
  2>"$base/$label.capture.log"
grim -o HDMI-A-1 "$full"
/usr/bin/python3 - "$full" "$base/$label.png" "$width" "$height" <<'PY'
from PIL import Image
import sys

source, destination, width, height = sys.argv[1:]
width, height = int(width), int(height)
image = Image.open(source)
image.crop((100, 100, 100 + width, 100 + height)).save(destination)
PY
