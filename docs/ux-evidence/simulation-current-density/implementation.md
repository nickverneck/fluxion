# Lumped simulation current-density observables

## Scope

`StepReport` now exposes an endpoint cross-section-average conventional-current-density magnitude for each modeled conductor. For conductor `k`, it is computed as

```text
J̄ₖ = |I_endpoint| / Aₖ
```

where `Aₖ` is the nominal bare-conductor area derived from that conductor's AWG gauge. The result uses the typed SI quantity `AmpsPerSquareMeter`. CSV exports use the explicit columns `wire1_endpoint_cross_section_average_current_density_magnitude_a_per_m2` and `wire2_endpoint_cross_section_average_current_density_magnitude_a_per_m2`; the existing `endpoint_instantaneous` convention applies.

The observable describes the lumped resistive discharge model. It has no spatial distribution or direction, uses bare rather than insulated area, and does not claim the local `J` field of the independent infinite-cylinder electromagnetic preview. No electron-drift velocity is inferred here; that remains tied to the separately parameterized Drude material estimate.

## Validation

- A reference test uses two distinct conductors, AWG 12 copper and AWG 14 aluminum. Their nominal geometric areas are `3.3087728761114766e-6 m²` and `2.080907717098377e-6 m²`, respectively. Each report density is compared independently with `abs(report.current) / A` at relative tolerance `3e-15`, which allows binary64 rounding in the AWG geometric factors.
- A helper-contract test verifies zero current maps to zero density and negative signed current maps to positive magnitude. The discharge model itself remains discharge-only.
- Structured CSV values are parsed and compared exactly with their `StepReport` f64 values, confirming round-trip-safe formatting.

The output is an instantaneous derived observable. It does not alter the circuit solve, thermal evolution, project state, or energy ledger.
