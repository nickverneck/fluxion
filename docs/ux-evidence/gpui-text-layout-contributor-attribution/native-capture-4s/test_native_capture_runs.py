#!/usr/bin/env python3
"""Focused tests for capture protocol acceptance checks; no desktop access."""
from __future__ import annotations

import hashlib
import tempfile
import unittest
from pathlib import Path

from native_capture_runs import validate_instrumented_report, verify_binary_hash


def summary(
    *,
    samples: int = 59,
    dropped: int = 0,
    unavailable: int = 0,
    text_closure_samples: int | None = None,
    text_mismatches: int = 0,
    family_closure_samples: int | None = None,
    family_mismatches: int = 0,
    family_overflows: int = 0,
) -> str:
    if text_closure_samples is None:
        text_closure_samples = samples
    if family_closure_samples is None:
        family_closure_samples = samples
    return " ".join(
        (
            f"gpui_root_prepaint_samples={samples}",
            f"gpui_root_prepaint_samples_dropped={dropped}",
            f"gpui_root_prepaint_samples_unavailable={unavailable}",
            f"gpui_root_measure_callback_family_closure[n={family_closure_samples}]_residual_ns[mean/max]=0.0/0",
            f"gpui_root_measure_callback_family_closure_mismatch_samples={family_mismatches}",
            f"gpui_root_measure_callback_family_closure_overflow_samples={family_overflows}",
            f"gpui_text_measure_attribution_closure[n={text_closure_samples}]_residual_ns[mean/max]=0.0/0",
            f"gpui_text_measure_attribution_closure_mismatch_samples={text_mismatches}",
        )
    )


class InstrumentedSummaryTests(unittest.TestCase):
    def test_accepts_complete_59_and_60_sample_summaries(self) -> None:
        self.assertEqual(validate_instrumented_report(summary(samples=59)), (59, 0))
        self.assertEqual(validate_instrumented_report(summary(samples=60)), (60, 0))

    def test_accepts_reported_post_cap_drops_at_60_samples(self) -> None:
        self.assertEqual(
            validate_instrumented_report(summary(samples=60, dropped=2)),
            (60, 2),
        )

    def test_rejects_sample_count_outside_predeclared_range(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "expected 59 or 60"):
            validate_instrumented_report(summary(samples=58))

    def test_rejects_drops_before_the_60_sample_cap(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "dropped before the 60-sample storage cap"):
            validate_instrumented_report(summary(samples=59, dropped=1))

    def test_rejects_unavailable_root_samples(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "unavailable root-prepaint"):
            validate_instrumented_report(summary(unavailable=1))

    def test_rejects_text_closure_count_mismatch(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "closure sample count"):
            validate_instrumented_report(summary(text_closure_samples=58))

    def test_rejects_text_attribution_closure_mismatch(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "Text attribution closure mismatches"):
            validate_instrumented_report(summary(text_mismatches=1))

    def test_rejects_root_callback_family_closure_mismatch(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "root callback-family closure mismatches"):
            validate_instrumented_report(summary(family_mismatches=1))

    def test_rejects_root_callback_family_closure_count_mismatch(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "root callback-family closure count"):
            validate_instrumented_report(summary(family_closure_samples=58))

    def test_rejects_root_callback_family_closure_overflow(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "root callback-family closure overflow"):
            validate_instrumented_report(summary(family_overflows=1))

    def test_rejects_missing_closure_field(self) -> None:
        report = summary().replace("gpui_text_measure_attribution_closure[n=59]", "missing")
        with self.assertRaisesRegex(RuntimeError, "missing Text attribution closure count"):
            validate_instrumented_report(report)

    def test_rejects_missing_root_callback_family_closure_field(self) -> None:
        report = summary().replace("gpui_root_measure_callback_family_closure[n=59]", "missing")
        with self.assertRaisesRegex(RuntimeError, "missing root callback-family closure count"):
            validate_instrumented_report(report)


class BinaryIdentityTests(unittest.TestCase):
    def test_verifies_and_returns_observed_binary_digest(self) -> None:
        with tempfile.TemporaryDirectory() as temporary_directory:
            binary = Path(temporary_directory) / "binary"
            binary.write_bytes(b"captured diagnostic binary")
            expected = hashlib.sha256(binary.read_bytes()).hexdigest()
            self.assertEqual(verify_binary_hash(binary, expected), expected)
            with self.assertRaisesRegex(RuntimeError, "binary SHA-256 changed"):
                verify_binary_hash(binary, "0" * 64)


if __name__ == "__main__":
    unittest.main()
