#!/usr/bin/python3
import json
import sys
import time
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))
import critic_driver as d
from continue_critic import capture_ledger


def current_sample():
    return d.name(d.find_prefix("Sample ", "panel"))


def wait_sample(expected):
    deadline = time.monotonic() + 2
    while time.monotonic() < deadline:
        if current_sample() == expected:
            return
        time.sleep(0.05)
    raise AssertionError(f"sample did not become {expected!r}; current={current_sample()!r}")


def ledger_signature(tree):
    return [
        {k: row.get(k) for k in ("name", "description", "role")}
        for row in tree
        if row["name"].startswith(("Run energy ledger", "Energy ledger entries", "Battery chemical decrease:", "Battery internal-resistance heat:", "Load energy:", "Wire stored-heat change:", "Net wire-to-ambient heat:", "Numerical residual:"))
    ]


def compare_ledger(before_name, after_name):
    before = Image.open(ROOT / before_name).convert("RGB")
    after = Image.open(ROOT / after_name).convert("RGB")
    x0, y0, x1, y1 = 244, 160, 956, 550
    before_crop = before.crop((x0, y0, x1, y1))
    after_crop = after.crop((x0, y0, x1, y1))
    diff = ImageChops.difference(before_crop, after_crop)
    pixels = diff.load()
    changed = sum(1 for y in range(diff.height) for x in range(diff.width) if pixels[x, y] != (0, 0, 0))
    result = {
        "before": before_name,
        "after": after_name,
        "crop": [x0, y0, x1, y1],
        "different_pixels": changed,
        "crop_pixels": before_crop.width * before_crop.height,
        "different_fraction": changed / (before_crop.width * before_crop.height),
    }
    (ROOT / "ledger-visual-comparison-1256.json").write_text(json.dumps(result, indent=2) + "\n")
    diff.save(ROOT / "ledger-visual-diff-1256.png")
    d.log("ledger-visual-comparison-wide", **result)
    return result


def main():
    if current_sample() != "Sample 2 of 3 · t = 2 s":
        raise AssertionError(f"expected sample 2 after the wide keyboard check, got {current_sample()!r}")
    d.snapshot("sample-2-wide-after-keyboard-prev-tree-1256x756")
    d.screenshot("sample-2-wide-after-keyboard-prev-1256x756", 1256, 756)

    exact = d.find_exact("Show exact sample values")
    exact_bounds = d.bounds(exact)
    if not (exact_bounds and 0 <= exact_bounds["y"] and exact_bounds["y"] + exact_bounds["height"] <= 756):
        raise AssertionError(f"wide exact-values button is outside the window: {exact_bounds}")
    tree = d.snapshot("sample-2-exact-wide-before-tree-1256x756")
    detail_index = next(i for i, r in enumerate(tree) if r["name"].startswith("Show exact data details for Wire temp chart"))
    exact_index = next(i for i, r in enumerate(tree) if r["name"] == "Show exact sample values")
    if exact_index <= detail_index:
        raise AssertionError("wide exact sample disclosure precedes chart disclosures in AT-SPI order")
    d.screenshot("sample-2-exact-wide-before-1256x756", 1256, 756)
    d.action(exact)
    expanded = d.snapshot("sample-2-exact-wide-expanded-tree-1256x756")
    d.screenshot("sample-2-exact-wide-expanded-1256x756", 1256, 756)
    if not any(r["name"] == "Hide exact sample values" for r in expanded):
        raise AssertionError("wide exact-value disclosure did not open")
    d.log("wide-exact-disclosure", sample=current_sample(), button_bounds=exact_bounds, chart_detail_tree_index=detail_index, sample_exact_tree_index=exact_index)

    # First boundary at 1256×756. Previous has focus from the keyboard step.
    previous = d.find_prefix("Previous retained simulation sample", "button")
    if not d.state(previous)["focused"]:
        previous.grab_focus()
    d.action(previous)
    wait_sample("Sample 1 of 3 · t = 1 s")
    previous_unavailable = d.find_prefix("Previous retained simulation sample, unavailable", "button")
    next_button = d.find_prefix("Next retained simulation sample", "button")
    if d.state(previous_unavailable)["enabled"] or not d.state(next_button)["enabled"] or not d.state(next_button)["focused"]:
        raise AssertionError(f"wide first-boundary focus recovery failed: prev={d.row(previous_unavailable)}, next={d.row(next_button)}")
    d.snapshot("first-boundary-wide-tree-1256x756")
    d.screenshot("first-boundary-wide-1256x756", 1256, 756)
    if any(d.name(n) == "Hide exact sample values" for n in d.nodes()):
        raise AssertionError("changing samples failed to close the exact-values disclosure")
    d.log("wide-first-boundary-focus-recovery", sample=current_sample(), previous=d.row(previous_unavailable), next=d.row(next_button))

    # Return to sample 2 and capture its sample time beside the final 3 s ledger.
    d.action(next_button)
    wait_sample("Sample 2 of 3 · t = 2 s")
    if d.name(d.scroll_state()) != "Results scroll position: middle":
        raise AssertionError("wide Next from the first boundary changed the Results offset")
    d.scroll_to_end("down")
    sample2_tree = capture_ledger("sample-2-ledger-final-1256x756", 1256, 756)
    sample2_ledger = ledger_signature(sample2_tree)
    capture_ledger("ledger-before-wide-final-navigation-1256x756", 1256, 756)
    next_button = d.find_prefix("Next retained simulation sample", "button")
    next_button.grab_focus()
    offset_before = d.name(d.scroll_state())
    d.action(next_button)
    wait_sample("Sample 3 of 3 · t = 3 s")
    offset_after = d.name(d.scroll_state())
    previous = d.find_prefix("Previous retained simulation sample", "button")
    next_unavailable = d.find_prefix("Next retained simulation sample, unavailable", "button")
    if offset_before != offset_after or d.state(next_unavailable)["enabled"] or not d.state(previous)["enabled"] or not d.state(previous)["focused"]:
        raise AssertionError(f"wide last-boundary/focus recovery failed: offset={offset_before}/{offset_after}, prev={d.row(previous)}, next={d.row(next_unavailable)}")
    d.snapshot("last-boundary-wide-tree-1256x756")
    d.screenshot("last-boundary-wide-1256x756", 1256, 756)
    if any(d.name(n) == "Hide exact sample values" for n in d.nodes()):
        raise AssertionError("wide navigation to sample 3 did not close exact-value disclosure")

    final_tree = capture_ledger("ledger-final-after-navigation-1256x756", 1256, 756)
    final_ledger = ledger_signature(final_tree)
    if sample2_ledger != final_ledger:
        raise AssertionError(f"cumulative ledger AX entries changed while sample moved: {sample2_ledger} != {final_ledger}")
    visual = compare_ledger("results-bottom-1256x756.png", "ledger-final-after-navigation-1256x756.png")
    d.log(
        "wide-last-boundary-focus-recovery",
        sample=current_sample(),
        previous=d.row(previous),
        next=d.row(next_unavailable),
        offset_before=offset_before,
        offset_after=offset_after,
        ledger_signature=final_ledger,
        ledger_crop_comparison=visual,
    )
    d.log("finalize-finished", window=d.client(), sample=current_sample())


if __name__ == "__main__":
    main()
