#!/usr/bin/python3
import json
import sys
import time
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))
import critic_driver as d


def current_sample():
    return d.name(d.find_prefix("Sample ", "panel"))


def selected_chart():
    return [d.row(n) for n in d.nodes() if d.name(n).startswith("Current chart,")]


def capture_ledger(label, width, height):
    d.scroll_to_end("down")
    tree = d.snapshot(label + "-tree")
    d.screenshot(label, width, height)
    sample = next(r for r in tree if r["name"].startswith("Sample "))
    final_status = next(r for r in tree if r["name"] == "Complete · reached t = 3.000 s")
    matches = [r for r in tree if any(key in r["name"].lower() for key in ("ledger", "energy", "residual"))]
    d.log("ledger-capture", label=label, sample=sample, final_status=final_status, named_ledger_nodes=matches)
    return tree


def compare_ledger_region(before_name, after_name, width):
    before = Image.open(ROOT / before_name).convert("RGB")
    after = Image.open(ROOT / after_name).convert("RGB")
    # Compare the central Results body below the pinned navigation row. The
    # sample selection row itself is intentionally excluded from the ledger check.
    x0, y0, x1, y1 = 175, 160, 780, min(before.height - 200, after.height - 200)
    before_crop = before.crop((x0, y0, x1, y1))
    after_crop = after.crop((x0, y0, x1, y1))
    diff = ImageChops.difference(before_crop, after_crop)
    changed = sum(1 for px in diff.getdata() if px != (0, 0, 0))
    pixels = before_crop.width * before_crop.height
    payload = {
        "before": before_name,
        "after": after_name,
        "client_width": width,
        "crop": [x0, y0, x1, y1],
        "different_pixels": changed,
        "crop_pixels": pixels,
        "different_fraction": changed / pixels if pixels else 0,
        "same_dimensions": before.size == after.size,
    }
    path = ROOT / f"ledger-visual-comparison-{width}.json"
    path.write_text(json.dumps(payload, indent=2) + "\n")
    ImageChops.difference(before_crop, after_crop).save(ROOT / f"ledger-visual-diff-{width}.png")
    d.log("ledger-visual-comparison", **payload)
    return payload


def main():
    if current_sample() != "Sample 3 of 3 · t = 3 s":
        raise AssertionError(f"continuation expects final retained sample; found {current_sample()!r}")

    # At compact size, make the selected sample differ from the final ledger time,
    # then capture the ledger while that sample remains selected.
    d.scroll_to_end("up")
    d.action(d.scroll_button("down"))
    before_offset = d.name(d.scroll_state())
    before_chart = selected_chart()
    previous = d.find_prefix("Previous retained simulation sample", "button")
    if not previous.grab_focus():
        raise AssertionError("Previous could not receive focus")
    d.send_key("Return")
    time.sleep(0.2)
    if current_sample() != "Sample 2 of 3 · t = 2 s":
        raise AssertionError(f"Previous did not select sample 2: {current_sample()}")
    if d.name(d.scroll_state()) != before_offset:
        raise AssertionError("keyboard Previous at middle moved the Results scroll offset")
    after_chart = selected_chart()
    d.snapshot("sample-2-after-keyboard-prev-tree-1000x700")
    d.screenshot("sample-2-after-keyboard-prev-1000x700", 1000, 700)
    d.log("sample-time-vs-final-time", sample=current_sample(), final_run_status="Complete · reached t = 3.000 s", offset=before_offset, chart_before=before_chart, chart_after=after_chart)
    capture_ledger("sample-2-ledger-final-1000x700", 1000, 700)

    # Return to the final report and compare the final ledger's visible region
    # against the pre-navigation capture.
    next_button = d.find_prefix("Next retained simulation sample", "button")
    d.action(next_button)
    if current_sample() != "Sample 3 of 3 · t = 3 s":
        raise AssertionError(f"Next did not return to sample 3: {current_sample()}")
    if d.name(d.scroll_state()) != "Results scroll position: bottom":
        raise AssertionError("sample navigation unexpectedly changed the bottom Results position")
    capture_ledger("ledger-after-navigation-1000x700", 1000, 700)
    compare_ledger_region("ledger-before-navigation-1000x700.png", "ledger-after-navigation-1000x700.png", 1000)

    # Repeat top/middle/bottom pinned-row evidence at the wide client size.
    wide_states = d.inspect_size(1256, 756)
    # From the final offset, capture a wide sample-2/final-ledger contrast too.
    d.scroll_to_end("up")
    d.action(d.scroll_button("down"))
    wide_offset = d.name(d.scroll_state())
    wide_chart = selected_chart()
    previous = d.find_prefix("Previous retained simulation sample", "button")
    previous.grab_focus()
    d.send_key("Return")
    time.sleep(0.2)
    if current_sample() != "Sample 2 of 3 · t = 2 s" or d.name(d.scroll_state()) != wide_offset:
        raise AssertionError("wide keyboard Previous changed more than one sample or moved plots")
    d.snapshot("sample-2-wide-after-prev-tree-1256x756")
    d.screenshot("sample-2-wide-after-prev-1256x756", 1256, 756)
    d.log("wide-sample-navigation-no-scroll", sample=current_sample(), offset=wide_offset, chart_before=wide_chart, chart_after=selected_chart())

    # Exact sample disclosure remains reachable after the chart cards at the wide size.
    exact = d.find_exact("Show exact sample values")
    exact_bounds = d.bounds(exact)
    if not (exact_bounds and exact_bounds["y"] >= 0 and exact_bounds["y"] + exact_bounds["height"] <= 756):
        for _ in range(8):
            b = d.bounds(d.find_exact("Show exact sample values"))
            if b and 0 <= b["y"] and b["y"] + b["height"] <= 756:
                break
            d.action(d.scroll_button("down"))
        exact_bounds = d.bounds(d.find_exact("Show exact sample values"))
    if not (exact_bounds and 0 <= exact_bounds["y"] and exact_bounds["y"] + exact_bounds["height"] <= 756):
        raise AssertionError(f"wide exact sample disclosure did not enter the viewport: {exact_bounds}")
    tree = d.snapshot("sample-2-exact-wide-before-tree-1256x756")
    detail_index = next(i for i, r in enumerate(tree) if r["name"].startswith("Show exact data details for Wire temp chart"))
    exact_index = next(i for i, r in enumerate(tree) if r["name"] == "Show exact sample values")
    if exact_index <= detail_index:
        raise AssertionError("wide exact sample disclosure precedes chart disclosures in tree order")
    d.screenshot("sample-2-exact-wide-before-1256x756", 1256, 756)
    d.action("Show exact sample values")
    exact_tree = d.snapshot("sample-2-exact-wide-expanded-tree-1256x756")
    d.screenshot("sample-2-exact-wide-expanded-1256x756", 1256, 756)
    if not any(r["name"] == "Hide exact sample values" for r in exact_tree):
        raise AssertionError("wide exact sample values disclosure failed to open")
    d.log("wide-exact-disclosure", sample=current_sample(), button_bounds=exact_bounds, chart_detail_tree_index=detail_index, sample_exact_tree_index=exact_index)

    # AT-SPI Next returns to 3 s and should close the selected-sample disclosure.
    d.action(d.find_prefix("Next retained simulation sample", "button"))
    if current_sample() != "Sample 3 of 3 · t = 3 s":
        raise AssertionError(f"wide Next did not return to the final sample: {current_sample()}")
    if any(d.name(n) == "Hide exact sample values" for n in d.nodes()):
        raise AssertionError("changing samples did not close the exact-value disclosure")
    d.scroll_to_end("down")
    capture_ledger("ledger-final-after-navigation-1256x756", 1256, 756)
    d.log("continuation-finished", window=d.client(), sample=current_sample(), wide_state_count=len(wide_states))


if __name__ == "__main__":
    main()
