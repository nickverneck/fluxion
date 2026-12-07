#!/usr/bin/env python3
import hashlib
from pathlib import Path

root = Path(__file__).resolve().parent
manifest = root / "SHA256SUMS.txt"
paths = sorted(
    path
    for path in root.rglob("*")
    if path.is_file() and path != manifest
)
lines = []
for path in paths:
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    lines.append(f"{digest}  {path.relative_to(root).as_posix()}")
manifest.write_text("\n".join(lines) + "\n")
print(f"Wrote {len(lines)} SHA-256 entries to {manifest.name}")
