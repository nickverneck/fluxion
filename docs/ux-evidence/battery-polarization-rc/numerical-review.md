# Battery polarization branch numerical review

**Result:** One blocking event-detection issue found; the fixed-resistance RC
solution, moments, and energy identity are otherwise implemented consistently.
Full validation was inspected from the implementation report, not rerun here.

## Independent formulation check

For fixed sampled total resistance `Rs = R0 + Rload + Rwire1 + Rwire2`, the
configured model is

```text
I = (U - Vp) / Rs
Cp dVp/dt = I - Vp/Rp
```

Its pole is `tau = Cp (Rp || Rs)`, with `Vp_inf = U Rp/(Rp+Rs)` and
`I_inf = U/(Rp+Rs)`. The implementation's `I0 + (I_inf-I0)(1-exp(-t/tau))`
and `Vp0 + (Vp_inf-Vp0)(1-exp(-t/tau))` forms are correct. `exponential_rise_moments`
computes the normalized averages of `1-exp(-g u)` and its square; the series
coefficients below `g=0.01` and the `expm1` formulas above it agree with the
analytic expansion. The resulting current charge, squared-current, and
squared-polarization-voltage integrals have the correct signs and dimensions.
The zero-duration path retains the instantaneous initial operating point.

The parameter and derived-value guards reject nonpositive/nonfinite `Rp`,
`Cp`, resistance sums, time constants, step ratios, moments, and returned
integrals. The branch state starts at zero and is constrained to the
discharge-only domain `0 <= Vp <= U`. The disabled branch dispatches through the
pre-existing solve and step routines.

For the frozen `Rs` model, the energy identity is correctly represented:

```text
U ∫I dt = R0 ∫I² dt + Rload ∫I² dt + ΣRwire ∫I² dt
          + (1/Rp) ∫Vp² dt + 1/2 Cp (Vp1² - Vp0²)
```

The ledger keeps `R0` and `Rp` heat separate, includes signed capacitor
storage, and carries the new terms into residual assessment and cumulative
ledger accumulation. SOC uses integrated charge. Voltage and SOC localization
re-solve each candidate duration from the original wire temperatures and
polarization state. The report and CSV distinguish endpoint electrical
observables from interval-integrated energies. Wire heating uses exact
mean-square current as constant power with the existing analytic lumped
thermal solver; the frozen/time-average resistance limitation is clearly
documented. The tests reported by the implementation independently compare
fixed-resistance endpoints/moments, one-step energy terms, a 60-second ledger,
small-step moments, and cutoff localization. Their stated tolerances are
consistent with the fixture scales.

## Blocking finding: voltage cutoff can be crossed and missed

`step_with_polarization` searches for a voltage event only when the requested
step's endpoint terminal voltage is at or below the cutoff. That condition is
not sufficient when the sampled wire resistance changes with candidate step
duration: heating raises external resistance, reducing the drop across `R0`
and allowing terminal voltage to rebound after an earlier polarization sag.
Consequently the endpoint function of candidate duration is not guaranteed to
be monotonic, so bisection cannot be gated solely by the full-step endpoint.

I independently evaluated a supported fixture with the same frozen-resistance
RC equations and the existing zero-convection analytic wire thermal step:

| Input | Value |
|---|---:|
| OCV / `R0` / load | 48 V / 5 Ω / 0.1 Ω |
| Conductors | 2 × Copper AWG 40, 2 m |
| Initial / ambient temperature, convection | 25 °C / 25 °C, 0 W/(m²·K) |
| `Rp` / `Cp` / initial `Vp` | 1 Ω / 0.01 F / 0 V |
| Voltage cutoff | 35.25 V |

The initial terminal voltage is about 35.457 V, above the cutoff. Re-solving
the branch and thermal average from the same initial state at a 3 ms candidate
gives about 35.049 V, below cutoff; at a 100 ms candidate it is about 35.509 V,
above cutoff again. The 100 ms wire endpoint temperature is about 133 °C,
within Copper's 200 °C validity limit. Thus a requested 100 ms step has both an
above-cutoff initial value and an above-cutoff final value, while a shorter
candidate crosses the threshold. The current endpoint-only guard returns the
whole step without localizing the earlier event.

Please add a regression using these inputs and make the enabled-branch event
path find the earliest above/below bracket even when the requested endpoint is
above cutoff. The event search must not assume candidate endpoint voltage is
monotonic; candidate solves should continue to start from the original step
state. A time-scale-aware deterministic scan or another justified event
bracketing method can precede the existing root localization.

## Coverage note

The polarized whole-run energy regression currently spans 60 s. Once the event
fix is in place, a one-hour or cutoff-terminated active-branch run would better
check accumulated energy closure across the Phase 1 hour-scale path and expose
small per-step coupling residuals. This is an additional coverage request, not
a second demonstrated defect.

I did not rerun the test suites or modify source during this review. The
candidate time sweep above is an independent scalar calculation using the
documented AWG/Copper resistance law and lumped thermal equation, not a run of
the Workbench/CLI binary.
