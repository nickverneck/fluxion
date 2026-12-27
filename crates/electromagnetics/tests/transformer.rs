//! The common flux must transform induced voltages in the turns ratio.
//! Check core and leakage energies separately from copper heating.
use electrocad_electromagnetics::transformer::{LinearCore, Winding};
use electrocad_simulation::Material;
use electrocad_units::{
    Amps, Celsius, Henries, Joules, Meters, Seconds, SquareMeters, WattsPerSquareMeterKelvin,
};

fn fixture() -> (LinearCore, [Winding; 2]) {
    let core = LinearCore {
        area: SquareMeters::new(8e-4).unwrap(),
        path: Meters::new(0.25).unwrap(),
        relative_permeability: 1500.,
    };
    let coil = |turns, length, awg, leakage| Winding {
        turns,
        mean_turn_length: Meters::new(length).unwrap(),
        material: Material::Copper,
        awg,
        leakage: Henries::new(leakage).unwrap(),
    };
    (
        core,
        [coil(200, 0.16, 22, 0.0024), coil(100, 0.18, 20, 0.0006)],
    )
}

#[test]
fn common_flux_and_separate_leakage_recover_both_winding_linkages_and_energy() {
    let (core, windings) = fixture();
    let eq = core.equivalent(windings).unwrap();
    assert_eq!(eq.wires.map(|wire| wire.length.get()), [32., 18.]);
    let [lp, ls] = eq.self_inductances.map(Henries::get);
    let m = eq.mutual.get();
    // Equal/opposite ampere-turns cancel core flux. Reversing the secondary
    // adds it. 1e-14 absolute covers a handful of operations on O(1) values.
    for j in [-2., -1., 0., 2.] {
        let currents = [Amps::new(1.).unwrap(), Amps::new(j).unwrap()];
        let flux = eq.flux(currents).unwrap().get();
        let mmf = 200. + 100. * j;
        let expected = 1.25663706127e-6 * 1500. * 8e-4 / 0.25 * mmf;
        assert!((flux - expected).abs() < 1e-17);
        assert!((lp + m * j - 0.0024 - 200. * flux).abs() < 1e-14);
        assert!((ls * j + m - 0.0006 * j - 100. * flux).abs() < 1e-14);
        let energy = 0.5 * (lp + ls * j * j) + m * j;
        assert!((energy - 0.5 * (mmf * flux + 0.0024 + 0.0006 * j * j)).abs() < 1e-14);
    }
}

#[test]
fn winding_heat_is_stored_once_and_changes_next_cycle_resistance() {
    let (core, windings) = fixture();
    let wire = core.equivalent(windings).unwrap().wires[0];
    let start = Celsius::new(25.).unwrap();
    let result = wire
        .advance_wire_heat(
            start,
            start,
            WattsPerSquareMeterKelvin::ZERO,
            Joules::new(4.).unwrap(),
            Seconds::new(0.02).unwrap(),
        )
        .unwrap();
    // Adiabatic, all 4 J stored. Allow 1e-12 J from subtracting two
    // temperatures ~25 °C and multiplying by thermal capacity.
    assert_eq!(result.to_ambient, Joules::ZERO);
    assert!((result.stored_change.get() - 4.).abs() < 1e-12);
    assert!(wire.resistance_at(result.temperature).unwrap() > wire.resistance_at(start).unwrap());
}

#[test]
fn singular_ideal_transformer_and_nonphysical_core_are_rejected() {
    let (mut core, windings) = fixture();
    assert!(core
        .equivalent(windings.map(|w| Winding {
            leakage: Henries::ZERO,
            ..w
        }))
        .is_err());
    core.relative_permeability = f64::NAN;
    assert!(core.equivalent(windings).is_err());
}
