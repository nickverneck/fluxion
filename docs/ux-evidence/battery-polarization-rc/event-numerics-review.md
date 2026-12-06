# Fresh numerical review: polarization voltage-event search

**Result:** The supplied interior-crossing reference and the branch energy/state
formulation check out. One blocking event-search issue remains: flat terminal
voltage plateaus above cutoff are treated as a local minimum at every sample,
which can exhaust the bounded minimization budget on a valid no-crossing step.

## Independent crossing calculation

I independently evaluated the requested AWG40 fixture from the equations and
material profile in the source. For each candidate interval I iterated the
frozen total resistance against the zero-convection lumped-wire temperature
average. The RC branch used

```text
tau = Cp (Rp || Rs)
I(t) = I_inf + (I0 - I_inf) exp(-t/tau)
Vp(t) = Vp_inf + (Vp0 - Vp_inf) exp(-t/tau)
```

with the analytic mean-square-current moment for Joule heating. The independent
results are:

| Candidate interval | Terminal voltage | Wire endpoint temperature |
|---:|---:|---:|
| 1 ms | 35.30432670386104 V | 26.279226592402203 °C |
| 3 ms | 35.04919885249469 V | 28.794447113081688 °C |
| 100 ms | 35.50930475081042 V | 133.04725547646296 °C |

Bisection on the independently evaluated candidate function gives the first
35.25 V crossing at `0.0013864196072561074 s`, matching the implementation's
reference `0.0013864196072560732 s` within about `3.5e-17 s`. The fixture
therefore demonstrates the interior crossing and endpoint recovery as intended.

## Blocking finding: flat plateaus trigger repeated minimization

The scan's local-minimum condition is non-strict on both sides:

```rust
center_voltage <= left_voltage && center_voltage <= right_voltage
```

When all three values are equal and above cutoff, the code still calls
`refine_minimum`. On a flat plateau every subsequent triple repeats that work.
Each golden-section refinement consumes dozens of candidate evaluations even
though it cannot discover a lower voltage. The global 65,536-evaluation cap
then turns a legitimate no-crossing step into `VoltageEventSearchUnresolved`.

A valid configuration exposing the issue is:

| Input | Value |
|---|---:|
| Battery OCV / `R0` / cutoff | 48 V / 0.08 Ω / 47 V |
| Load | 1e12 Ω |
| Conductors | 2 × Copper AWG 12, 2 m, initial/ambient 25 °C |
| Convection | 10 W/(m²·K) |
| `Rp` / `Cp` | 1e-12 Ω / 1e12 F |
| Requested step | 3600 s |

The branch pole is approximately one second, so the current scan formula asks
for 57,600 intervals at a 0.0625 s maximum gap, below the 65,536-interval
preflight limit. The branch's terminal-voltage excursion is below binary64
resolution at this operating point; the load current is about 4.8e-11 A and
wire heating over the requested interval is negligible. Candidate terminal
voltages therefore round to the same value, approximately 47.99999999999616 V,
well above cutoff. Each flat triple meets the current non-strict minimum test.
Roughly 36 golden-section evaluations per triple would require over two million
evaluations, so the runtime cap errors after only a small fraction of the scan.

This is distinct from the documented limit for sub-gap physical excursions: no
cutoff exists in this configuration, and numerical equality itself should not
cause an unresolved-step error. Use tie-aware plateau handling (for example,
refine a sampled valley only when its neighboring samples show a strict descent,
and avoid repeating work across a flat run) and add this no-crossing regression.

## Other numerical checks

- Ascending uniform sampling guarantees a sample in any below-cutoff interval
  wider than the maximum actual grid gap. The documentation correctly limits
  this guarantee: it cannot certify a narrower excursion, tangent touch, or
  globally earliest crossing when unresolved extrema fit between samples.
- Adjacent above/below samples form a valid bracket. Bisection re-solves each
  candidate from the original wire temperatures and `Vp0`; it does not advance
  state incrementally. The algorithm only promises the earliest bracket found
  under its documented sampling limit, not a global guarantee for arbitrary
  sub-gap extrema.
- The RC endpoint and charge/current-squared/voltage-squared moments are
  dimensionally and algebraically consistent for frozen `Rs`. The energy
  identity `U∫I = Rs∫I² + (1/Rp)∫Vp² + Δ(½CpVp²)` follows from the parallel-RC
  branch equation. The ledger separates `R0` and `Rp` losses and includes signed
  capacitor storage.
- Positive-current charge drives SOC, and voltage/SOC candidate steps are
  re-solved from their common initial state. Inspection of the commit path shows
  errors occur before assignment to the caller's state.
- The branch-disabled dispatch still uses the pre-existing legacy step path.

During the initial review I inspected source and independently evaluated the
equations; I did not edit production code or tests.

## Verification addendum: plateau fix

The current source changes the valley predicate to require strict descent from
the left sample while allowing equality on the right. This detects a sampled
flat-bottom valley when its first lower sample arrives, but an all-equal
above-cutoff trace no longer triggers a minimization at every sample. The new
3,600 s regression uses the reproducing parameters above and checks completion,
no stop event, endpoint voltage above cutoff, advanced simulation time, and
energy residual below `1e-8 J`.

I ran the two focused simulation tests on this fixed snapshot:

- `polarization_flat_above_cutoff_plateau_does_not_refine_every_sample` — pass
- `polarization_finds_interior_voltage_cutoff_after_endpoint_recovers` — pass

The reported 1.386419607 ms crossing and the documented sample-gap limitation
remain unchanged. The tie-handling fix closes the plateau-budget blocker; the
bounded search still explicitly cannot guarantee detection of below-cutoff
excursions narrower than a scan gap or certify their global order.
