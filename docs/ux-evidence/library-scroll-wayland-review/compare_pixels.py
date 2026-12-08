#!/usr/bin/env python3
"""Compare the viewport and design-state regions across Library scroll captures."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

from PIL import Image, ImageChops


ROOT = Path(__file__).resolve().parent


def region_image(path: str, box: tuple[int, int, int, int]) -> Image.Image:
    with Image.open(ROOT / path) as source:
        return source.convert("RGBA").crop(box)


def compare(label: str, first: str, second: str, box: tuple[int, int, int, int]) -> dict[str, object]:
    a, b = region_image(first, box), region_image(second, box)
    if a.size != b.size:
        raise ValueError(f"{label}: region size differs {a.size} vs {b.size}")
    difference = ImageChops.difference(a, b)
    channels = list(difference.getdata())
    different_pixels = sum(any(channel) for channel in channels)
    rgba_a = a.tobytes()
    rgba_b = b.tobytes()
    return {
        "region": label,
        "box_xyxy": box,
        "size": a.size,
        "pixel_count": a.width * a.height,
        "different_pixels": different_pixels,
        "identical": different_pixels == 0,
        "rgba_sha256_first": hashlib.sha256(rgba_a).hexdigest(),
        "rgba_sha256_second": hashlib.sha256(rgba_b).hexdigest(),
    }


def main() -> None:
    all_rows = []
    for size, top, lower, returned, boxes in [
        ("1256x756", "1256-library-top-pointer.png", "1256-library-lower-aluminum.png",
         "1256-library-returned-top-pointer.png", {
             "library_panel": (10, 234, 235, 533),
             "viewport": (236, 56, 956, 533),
             "selected_role": (965, 56, 1246, 175),
             "project_header": (0, 0, 430, 54),
             "simulation_energy": (0, 543, 1256, 756),
         }),
        ("1000x700", "1000-library-top-pointer.png", "1000-library-lower-aluminum.png",
         "1000-library-returned-top-pointer.png", {
             "library_panel": (10, 234, 170, 481),
             "viewport": (176, 56, 778, 481),
             "selected_role": (784, 56, 994, 194),
             "project_header": (0, 0, 350, 54),
             "simulation_energy": (0, 487, 1000, 700),
         }),
    ]:
        for pair_name, first, second in [
            ("top_vs_lower", top, lower),
            ("lower_vs_returned_top", lower, returned),
            ("top_vs_returned_top", top, returned),
        ]:
            for region, box in boxes.items():
                row = compare(f"{size}:{pair_name}:{region}", first, second, box)
                row.update({"window_size": size, "pair": pair_name,
                            "image_first": first, "image_second": second})
                all_rows.append(row)
    result = {
        "method": "Pillow RGBA pixel comparison of screenshot crops; no image scaling",
        "comparisons": all_rows,
    }
    (ROOT / "pixel-comparisons.json").write_text(
        json.dumps(result, indent=2) + "\n", encoding="utf-8"
    )
    summary = [{"window_size": row["window_size"], "pair": row["pair"],
                "region": row["region"].split(":")[-1],
                "different_pixels": row["different_pixels"],
                "identical": row["identical"]}
               for row in all_rows]
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
