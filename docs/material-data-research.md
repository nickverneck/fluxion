# Built-in conductor material profiles

Reviewed 2026-11-27. This note documents the source-backed profiles exposed by
`Material::profile()` in `crates/simulation/src/lib.rs` and separate
reference-only electromagnetic profiles in `crates/electromagnetics`. They are
bounded engineering approximations, not material certificates or validation
of the complete electrical/thermal or electromagnetic model.

The electromagnetic carrier-density section below was added 2026-12-07; the
original lumped-profile source review date remains 2026-11-27.

## Profiles in the MVP

| Profile | Reference electrical data at 20 °C | Thermal constants | Model range |
|---|---|---|---|
| Copper IACS / standard annealed conductor | `rho20 = 1.7241e-8 Ω·m`; effective wire-resistance coefficient `alpha_R = 0.00393 K^-1` | Density `8890 kg/m³`; specific heat `385.1 J/(kg·K)` | 0–200 °C |
| Aluminum 1350 EC H1x maximum | `rho20 = 28.2e-9 Ω·m` maximum; effective wire-resistance coefficient `alpha_R = +0.00408 K^-1` | Density `2705 kg/m³`; specific heat `900 J/(kg·K)` | 20–100 °C |

The density and specific heat are held constant at their room-temperature profile
values. Their source points do not establish temperature-independent behavior
across the full model range. Each profile exposes its name, SI values, reference
temperature, range, provenance, and source links for UI and result metadata.

## Electromagnetic carrier-density estimates

The steady solid-round-conductor preview uses a free-electron number density
for the drift-velocity relation. The two built-in electromagnetic reference
profiles derive an explicitly ideal estimate from the existing material
profile's mass density at 20 °C:

```text
n_e = z * rho_mass * N_A / M
```

Here `M` is elemental molar mass, `N_A = 6.02214076e23 mol⁻¹` is the exact
Avogadro constant, and `z` is an assumed mobile-electron count per atom. The
Copper IACS profile uses `z = 1`; the Aluminum 1350 profile uses `z = 3`, based
on their neutral-atom outer-electron configurations. These are ideal
free-electron-model assumptions, not measured carrier densities or claims
about a full band-structure model. The aluminum estimate applies elemental
aluminum's molar mass and three-electron assumption to 1350 alloy density;
alloying-element differences are omitted. No statistical uncertainty is
available for this approximation.

Using `rho_mass = 8890 kg/m³` and `M = 0.063546 kg/mol`, the copper estimate is
`8.424893991e28 m⁻³`. Using `rho_mass = 2705 kg/m³` and
`M = 0.026981538 kg/mol`, the aluminum estimate is `1.811226338e29 m⁻³`.
These rounded display values are independently checked against the formula in
tests. The electromagnetic profile IDs version the carrier-count assumptions
separately from the existing persisted electrical/thermal material profile
IDs.

| Electromagnetic profile ID | Existing material profile ID |
|---|---|
| `copper_iacs_round_conductor_em_v1` | `copper_iacs_standard_annealed_v1` |
| `aluminum_1350_ec_h1x_round_conductor_em_v1` | `aluminum_1350_ec_h1x_maximum_v1` |

These electromagnetic profiles use only each material's reference resistivity
at 20 °C. Their valid temperature range is therefore limited to that reference
point. In particular, the existing `alpha_R` values below describe effective
wire resistance and are not used to fabricate a volumetric resistivity curve.
Temperature-dependent electromagnetic sampling requires an explicit caller
table as documented in [analytical magnetics](analytical-magnetics.md#solid-round-conductor-steady-current-preview).

## Resistance law and coefficient convention

For an AWG conductor, the model first computes nominal room-temperature
resistance from the profile's volumetric resistivity and nominal geometry:

```text
R20 = rho20 * length / cross_section_area
R(T) = R20 * (1 + alpha_R * (T - 20 °C))
```

`alpha_R` is a coefficient for wire resistance. It is not treated as a
temperature coefficient of volumetric resistivity. The Copper source defines
its coefficient for resistance between points on freely expanding wire, so
the model applies that coefficient to geometry-derived `R20` and does not add a
separate thermal-expansion correction to the dimensions. The nominal AWG area
and length are otherwise fixed in this lumped model. This is a declared
approximation, not a general material constitutive law.

## Copper profile

NBS Handbook 100, *Copper Wire Tables*, defines standard annealed copper at
20 °C using the IACS conductivity reference of 58 m/(Ω·mm²), equivalent to
`rho20 = 1.7241e-8 Ω·m`. It gives the `0.00393 K^-1` coefficient for resistance
between fixed potential points on freely expanding wire. The same conductor
reference gives density `8.89 g/cm³`, represented as `8890 kg/m³` here. Specific
heat is a room-temperature elemental-copper proxy: NIST-JANAF reports about
`385.1 J/(kg·K)` at 298 K after conversion from molar heat capacity.

The NBS handbook describes measured resistance linearity over 10–100 °C and
states that the tabulated relation is probably linear from about −100 to
300 °C at the accuracy warranted by the handbook tables. Its engineering tables
use 0–200 °C. The profile therefore enforces **0–200 °C as a conservative
application policy**; that lower bound is not a claim that the source lacks
support below −50 °C. This range applies to the IACS linear resistance
approximation and does not validate other copper compositions or tempers.

IACS is an electrical-conductivity reference, not a purity or alloy designation.
The profile is a named standard-annealed conductor approximation and does not
represent every copper wire product or a specific purchased lot.

## Aluminum profile

The `28.2 nΩ·m` value is the 20 °C maximum listed for H1x tempers of 1350
electrical-conductor aluminum (EC, UNS A91350). The broad 1350 limits and
thermal points come from the ASM Handbook chapter *Properties of Wrought
Aluminum and Aluminum Alloys* (1990), hosted/indexed by NIST materials data:
the chapter is ASM material, not authored by NIST. ASM's chapter DOI is the
preferred citation. A NIST-cataloged mirror PDF URL is retained below for
traceability, although that endpoint currently returns 404. The listed 1350
thermal values are `2.705 g/cm³` and `900 J/(kg·K)` at 20 °C.

Kanthal's 1350 datasheet gives a resistivity of `0.028 Ω·mm²/m` at 20 °C and
shows `±0.00408 K^-1` over 20–100 °C. The prose section labels this a
“coefficient of resistivity,” while the table labels it “coefficient of
resistance”; the implementation follows the table's resistance-coefficient
convention. The published `±` notation does not clearly settle the sign. NIST's
1350 entry reports a positive absolute temperature slope of `0.1 nΩ·m/K` at
20 °C, rounded to one significant digit. The profile therefore uses the
positive Kanthal magnitude, with sign inferred from the positive NIST slope.
The coarse NIST slope supports direction but is not precise enough to validate
`0.00408` for generic 1350 stock. This remains a provisional, cross-source
assumption; `20–100 °C` is the only range used because it is the explicit
Kanthal coefficient interval.

The profile combines an H1x maximum resistivity with Kanthal's coefficient
magnitude and 1350 thermal properties. The sources do not establish this exact
combination for a single manufacturer's lot. ASTM B233 covers 1350 drawing
stock, but the previously cited exact H16 value of `28.126 nΩ·m` was not
independently verified in this review; this profile relies on the broader
ASM/NIST H1x maximum of `28.2 nΩ·m` instead. Specification maxima are limits,
not typical values or statistical uncertainties.

## Sources

- NBS/NIST, [*Copper Wire Tables*, NBS Handbook 100 (1966)](https://nvlpubs.nist.gov/nistpubs/Legacy/hb/nbshandbook100.pdf): IACS electrical reference, resistance coefficient, linearity discussion, and conductor density. Accessed 2026-11-27.
- NIST, [Chemistry WebBook / JANAF: copper solid heat capacity](https://webbook.nist.gov/cgi/inchi?ID=C7440508&Table=on&Type=JANAFS): used as a room-temperature elemental-Cu specific-heat proxy. Accessed 2026-11-27.
- NIST, [Atomic Weights and Isotopic Compositions for Copper](https://physics.nist.gov/cgi-bin/Compositions/stand_alone.pl?ele=Cu): standard atomic weight used in the ideal carrier-density estimate. Accessed 2026-12-07.
- NIST, [Copper elemental data](https://physics.nist.gov/cgi-bin/Elements/elInfo.pl?element=29): neutral copper ground-state configuration used to state the one-electron-per-atom assumption. Accessed 2026-12-07.
- ASM International, [*Properties of Wrought Aluminum and Aluminum Alloys*, ASM Handbook chapter DOI](https://doi.org/10.31399/asm.hb.v02.a0001060): 1350 EC grade, resistivity maxima, density, and specific heat. The chapter is also cataloged/hosted by NIST materials data; [the cataloged PDF endpoint](https://materialsdata.nist.gov/bitstream/handle/11115/179/Properties%20of%20Wrought%20Aluminum.pdf?isAllowed=y&sequence=3) currently returns 404. Accessed 2026-11-27.
- Kanthal, [1350 Aluminum material datasheet](https://www.kanthal.com/en/products/datasheets/material-datasheets/wire/conductive-wire/1350-aluminum/): product-specific resistivity, coefficient notation and 20–100 °C interval, and density. Accessed 2026-11-27.
- NIST, [Chemistry WebBook / JANAF: aluminum solid heat capacity](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7429905&Table=on&Type=JANAFS): reference check for elemental aluminum heat capacity. Accessed 2026-11-27.
- ASTM International, [ASTM B233-26 scope](https://store.astm.org/b0233-26.html): current specification scope. The profile does not rely on an independently unverified exact H16 table value. Accessed 2026-11-27.
- NIST, [Atomic data for aluminum](https://physics.nist.gov/cgi-bin/Ionization/atom.php?element=Al): atomic weight and neutral aluminum ground-state configuration used in the three-electron-per-atom assumption. Accessed 2026-12-07.
- NIST, [2022 CODATA fundamental constants](https://physics.nist.gov/cuu/Constants/): exact Avogadro constant used by the carrier-density calculation. Accessed 2026-12-07.

## Limitations

- Most cited handbook points do not include measurement uncertainty. Limits and
  rounded values must not be presented as statistical confidence intervals.
- The aluminum `+0.00408 K^-1` coefficient is a provisional positive-sign
  interpretation of Kanthal's `±` notation informed by NIST's coarse positive
  absolute slope. Further grade- and temper-specific primary data should replace
  this cross-source inference.
- The thermal model uses constant density and specific heat, bare-wire lumped
  thermal mass, and convection to a fixed ambient. Insulation, strand packing,
  contacts, radiation, and spatial gradients are omitted.
- These profiles support reproducible MVP assumptions. They do not establish
  lot-specific properties or validate a user's system for engineering release.
