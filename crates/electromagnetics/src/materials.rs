//! Source-backed reference material data used by local EM previews.
//!
//! These records augment the simulation crate's electrical/thermal material
//! profiles without changing their persisted IDs or reinterpreting their
//! effective wire-resistance temperature coefficients.

use electrocad_simulation::{Material, MaterialProfile};
use electrocad_units::{Kelvins, OhmMeters, PerCubicMeter};

use crate::{RoundConductorError, RoundConductorProperties};

/// Exact Avogadro constant in mol⁻¹.
const AVOGADRO_PER_MOLE: f64 = 6.022_140_76e23;
/// Offset from degrees Celsius to kelvins.
const CELSIUS_TO_KELVIN_OFFSET: f64 = 273.15;

/// A versioned electromagnetic extension to an existing material profile.
///
/// The embedded simulation profile remains the source of reference
/// resistivity, mass density, reference temperature, provenance, uncertainty,
/// and existing references. This record adds a simple free-electron carrier
/// estimate for the solid-round-conductor preview.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElectromagneticMaterialProfile {
    stable_id: &'static str,
    material: Material,
    molar_mass_kg_per_mol: f64,
    ideal_free_electrons_per_atom: f64,
    carrier_density_assumption: &'static str,
    carrier_density_sources: &'static [&'static str],
    carrier_density_uncertainty: &'static str,
}

const COPPER_IACS_EM_PROFILE: ElectromagneticMaterialProfile = ElectromagneticMaterialProfile {
    stable_id: "copper_iacs_round_conductor_em_v1",
    material: Material::Copper,
    molar_mass_kg_per_mol: 0.063_546,
    ideal_free_electrons_per_atom: 1.0,
    carrier_density_assumption:
        "ideal free-electron estimate assuming one conduction electron per copper atom",
    carrier_density_sources: &[
        "NIST Atomic Weights and Isotopic Compositions for Copper: https://physics.nist.gov/cgi-bin/Compositions/stand_alone.pl?ele=Cu",
        "NIST elemental data index for copper ground-state configuration: https://physics.nist.gov/cgi-bin/Elements/elInfo.pl?element=29",
        "NIST CODATA 2022, exact Avogadro constant: https://physics.nist.gov/cuu/pdf/JPCRD2022CODATA.pdf",
    ],
    carrier_density_uncertainty: "This is an ideal free-electron count, not a measured carrier density; no uncertainty is assigned to the model assumption. The mass density and atomic weight are rounded reference values.",
};

const ALUMINUM_1350_EM_PROFILE: ElectromagneticMaterialProfile =
    ElectromagneticMaterialProfile {
        stable_id: "aluminum_1350_ec_h1x_round_conductor_em_v1",
        material: Material::Aluminum,
        molar_mass_kg_per_mol: 0.026_981_538,
        ideal_free_electrons_per_atom: 3.0,
        carrier_density_assumption:
            "ideal free-electron estimate assuming three valence electrons per aluminum atom",
        carrier_density_sources: &[
            "NIST Atomic Data for Aluminum: https://physics.nist.gov/PhysRefData/Handbook/Tables/aluminumtable1_a.htm",
            "NIST neutral aluminum ground-state configuration: https://physics.nist.gov/cgi-bin/Ionization/atom.php?element=Al",
            "NIST CODATA 2022, exact Avogadro constant: https://physics.nist.gov/cuu/pdf/JPCRD2022CODATA.pdf",
        ],
        carrier_density_uncertainty: "This is an ideal free-electron count, not a measured carrier density; no uncertainty is assigned to the model assumption. The elemental aluminum molar mass and three-electron assumption are applied to 1350 alloy density without modeling alloying-element differences. The density and atomic weight are rounded reference values, and the resistivity is a specification maximum.",
    };

impl ElectromagneticMaterialProfile {
    /// Returns the EM reference profile associated with a built-in electrical
    /// material. EM assumptions have their own stable IDs so the existing
    /// project material profile IDs remain unchanged.
    pub const fn for_material(material: Material) -> &'static Self {
        match material {
            Material::Copper => &COPPER_IACS_EM_PROFILE,
            Material::Aluminum => &ALUMINUM_1350_EM_PROFILE,
        }
    }

    /// Separate stable ID for this material's electromagnetic assumptions.
    pub const fn stable_id(&self) -> &'static str {
        self.stable_id
    }

    /// Existing source-backed simulation material profile used for base data.
    pub const fn material(&self) -> Material {
        self.material
    }

    /// Source-backed electrical/thermal profile extended by this EM record.
    pub const fn source_material_profile(&self) -> &'static MaterialProfile {
        self.material.profile()
    }

    /// Molar mass used by the carrier estimate, in kg/mol.
    pub const fn molar_mass_kg_per_mol(&self) -> f64 {
        self.molar_mass_kg_per_mol
    }

    /// Assumed free electrons per atom in the ideal free-electron estimate.
    pub const fn ideal_free_electrons_per_atom(&self) -> f64 {
        self.ideal_free_electrons_per_atom
    }

    /// Carrier-count assumption. This is a model assumption, not measurement
    /// provenance for the effective carrier density in a real alloy.
    pub const fn carrier_density_assumption(&self) -> &'static str {
        self.carrier_density_assumption
    }

    /// Uncertainty and limits for the derived carrier-density estimate.
    pub const fn carrier_density_uncertainty(&self) -> &'static str {
        self.carrier_density_uncertainty
    }

    /// References for atomic mass, electron-count assumption, and Avogadro's
    /// constant. The simulation profile's sources remain available separately.
    pub fn carrier_density_sources(&self) -> &'static [&'static str] {
        self.carrier_density_sources
    }

    /// Estimates carrier number density at the source profile's reference
    /// condition using `nₑ = z ρₘ Nₐ / M`.
    ///
    /// `z` is the explicitly stated ideal free-electron count per atom, `ρₘ`
    /// is source-profile mass density, `Nₐ` is exact, and `M` is the supplied
    /// standard molar mass. This does not assert an experimentally measured
    /// carrier density or capture alloy-specific band structure.
    pub fn ideal_free_electron_density_estimate(
        &self,
    ) -> Result<PerCubicMeter, RoundConductorError> {
        let material_profile = self.material.profile();
        let mass_density = material_profile.density_kg_per_m3;
        let molar_mass = self.molar_mass_kg_per_mol;
        let electron_count = self.ideal_free_electrons_per_atom;
        for (name, value) in [
            ("mass_density", mass_density),
            ("molar_mass", molar_mass),
            ("ideal_free_electrons_per_atom", electron_count),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(RoundConductorError::InvalidPositiveProperty { name, value });
            }
        }

        // Order the bounded profile arithmetic so every intermediate is
        // checked and follows the declared SI formula.
        let atoms_per_cubic_meter = (mass_density / molar_mass) * AVOGADRO_PER_MOLE;
        let electron_density = atoms_per_cubic_meter * electron_count;
        if !atoms_per_cubic_meter.is_finite()
            || atoms_per_cubic_meter <= 0.0
            || !electron_density.is_finite()
            || electron_density <= 0.0
        {
            return Err(RoundConductorError::DerivedValueOutOfRange(
                "ideal free-electron number density",
            ));
        }

        PerCubicMeter::new(electron_density).map_err(|_| {
            RoundConductorError::DerivedValueOutOfRange("ideal free-electron number density")
        })
    }

    /// Builds fixed-reference round-conductor properties from the existing
    /// source-backed material profile.
    ///
    /// The material's effective wire-resistance temperature coefficient is
    /// deliberately not converted into a volumetric resistivity curve. The
    /// resulting properties are valid only at their reference temperature.
    pub fn round_conductor_properties(
        &self,
    ) -> Result<RoundConductorProperties, RoundConductorError> {
        let material_profile: &MaterialProfile = self.material.profile();
        let temperature_k = material_profile.reference_temperature_c + CELSIUS_TO_KELVIN_OFFSET;
        let reference_temperature = Kelvins::new(temperature_k)
            .map_err(|_| RoundConductorError::DerivedValueOutOfRange("reference temperature"))?;
        let resistivity = OhmMeters::new(
            material_profile.resistivity_ohm_m_at_reference_temperature,
        )
        .map_err(|_| RoundConductorError::DerivedValueOutOfRange("reference resistivity"))?;
        let carrier_density = self.ideal_free_electron_density_estimate()?;

        let profile_sources = material_profile.sources.join("; ");
        let carrier_sources = self.carrier_density_sources.join("; ");
        let provenance = format!(
            "{} (electromagnetic profile {}). Reference resistivity and mass density come from simulation material profile {}: {}. Carrier density is an {} using nₑ = z ρₘ Nₐ / M, with M={} kg/mol and z={}. The effective wire-resistance alpha_R is not used as volumetric rho(T). Source-profile uncertainty: {}. Carrier estimate limits: {}. Sources: {}; {}",
            material_profile.profile_name,
            self.stable_id,
            material_profile.stable_id,
            material_profile.provenance,
            self.carrier_density_assumption,
            self.molar_mass_kg_per_mol,
            self.ideal_free_electrons_per_atom,
            material_profile.uncertainty_note,
            self.carrier_density_uncertainty,
            profile_sources,
            carrier_sources,
        );

        RoundConductorProperties::new(
            resistivity,
            carrier_density,
            reference_temperature,
            reference_temperature,
            reference_temperature,
            provenance,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use electrocad_units::Meters;

    use crate::{RoundConductorError, SolidRoundConductor};

    // Approximately 45 f64 epsilons covers formula-order rounding against the
    // independently rounded reference values; it excludes material-model
    // uncertainty, which is documented separately.
    const RELATIVE_TOLERANCE: f64 = 1.0e-14;

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= RELATIVE_TOLERANCE * expected.abs(),
            "actual={actual:.16e}, expected={expected:.16e}, relative tolerance={RELATIVE_TOLERANCE:e}"
        );
    }

    #[test]
    fn copper_carrier_estimate_and_properties_match_independent_reference() {
        let profile = ElectromagneticMaterialProfile::for_material(Material::Copper);
        assert_eq!(profile.stable_id(), "copper_iacs_round_conductor_em_v1");
        assert_eq!(profile.material(), Material::Copper);
        assert_eq!(profile.molar_mass_kg_per_mol(), 0.063_546);
        assert_eq!(profile.ideal_free_electrons_per_atom(), 1.0);

        let expected_density = 8.424_893_991_187_485e28;
        let formula_density = 1.0 * 8_890.0 * 6.022_140_76e23 / 0.063_546;
        let estimated_density = profile
            .ideal_free_electron_density_estimate()
            .unwrap()
            .get();
        close(estimated_density, formula_density);
        close(estimated_density, expected_density);

        let properties = profile.round_conductor_properties().unwrap();
        assert_eq!(properties.resistivity().get(), 1.7241e-8);
        assert_eq!(properties.reference_temperature().get(), 293.15);
        assert_eq!(
            properties.valid_temperature_minimum(),
            properties.reference_temperature()
        );
        assert_eq!(
            properties.valid_temperature_maximum(),
            properties.reference_temperature()
        );
        assert!(properties.resistivity_table().is_none());
        assert!(properties.provenance().contains(profile.stable_id()));
        assert!(properties
            .provenance()
            .contains(profile.source_material_profile().stable_id));
        assert!(properties.provenance().contains("alpha_R is not used"));
        assert!(properties
            .provenance()
            .contains(profile.source_material_profile().uncertainty_note));
        assert_eq!(profile.carrier_density_sources().len(), 3);
        assert!(profile
            .carrier_density_uncertainty()
            .contains("not a measured"));

        let model = SolidRoundConductor::new(Meters::new(0.01).unwrap(), properties).unwrap();
        assert!(model
            .sample_at_temperature(
                electrocad_units::Amps::new(1.0).unwrap(),
                Meters::new(0.0).unwrap(),
                Kelvins::new(293.15).unwrap(),
            )
            .is_ok());
        assert!(matches!(
            model.sample_at_temperature(
                electrocad_units::Amps::new(1.0).unwrap(),
                Meters::new(0.0).unwrap(),
                Kelvins::new(300.0).unwrap(),
            ),
            Err(RoundConductorError::TemperatureOutsideMaterialRange {
                temperature: 300.0,
                minimum: 293.15,
                maximum: 293.15,
            })
        ));
    }

    #[test]
    fn aluminum_carrier_estimate_and_properties_match_independent_reference() {
        let profile = ElectromagneticMaterialProfile::for_material(Material::Aluminum);
        assert_eq!(
            profile.stable_id(),
            "aluminum_1350_ec_h1x_round_conductor_em_v1"
        );
        assert_eq!(profile.material(), Material::Aluminum);
        assert_eq!(profile.molar_mass_kg_per_mol(), 0.026_981_538);
        assert_eq!(profile.ideal_free_electrons_per_atom(), 3.0);

        let expected_density = 1.811_226_338_076_058e29;
        let formula_density = 3.0 * 2_705.0 * 6.022_140_76e23 / 0.026_981_538;
        let estimated_density = profile
            .ideal_free_electron_density_estimate()
            .unwrap()
            .get();
        close(estimated_density, formula_density);
        close(estimated_density, expected_density);

        let properties = profile.round_conductor_properties().unwrap();
        assert_eq!(properties.resistivity().get(), 28.2e-9);
        assert_eq!(properties.reference_temperature().get(), 293.15);
        assert_eq!(
            properties.valid_temperature_minimum(),
            properties.reference_temperature()
        );
        assert_eq!(
            properties.valid_temperature_maximum(),
            properties.reference_temperature()
        );
        assert!(properties.resistivity_table().is_none());
        assert!(properties.provenance().contains(profile.stable_id()));
        assert!(properties
            .provenance()
            .contains(profile.source_material_profile().stable_id));
        assert!(properties.provenance().contains("alpha_R is not used"));
        assert!(properties
            .provenance()
            .contains(profile.source_material_profile().uncertainty_note));
        assert_eq!(profile.carrier_density_sources().len(), 3);
        assert!(profile
            .carrier_density_uncertainty()
            .contains("not a measured"));
    }
}
