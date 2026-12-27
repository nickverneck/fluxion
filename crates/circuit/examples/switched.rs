//! Experiment 4. Complementary switches drive an initially relaxed C, L
//! or series LC. See docs/experiments.md for references and signs.
use electrocad_circuit::{
    AdaptiveBackwardEulerOptions, LinearRlcCircuit, NodeId, ResistanceSwitch,
};
use electrocad_units::{Amps, Farads, Henries, Ohms, Seconds, Volts};
use std::error::Error;
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let tolerance: f64 = args.next().as_deref().unwrap_or("1e-6").parse()?;
    if args.next().is_some() {
        return Err("expected only an optional tolerance".into());
    }
    let options = AdaptiveBackwardEulerOptions::new(
        Seconds::new(1e-4)?,
        Seconds::new(1e-12)?,
        Seconds::new(5e-4)?,
        Volts::new(10. * tolerance)?,
        Amps::new(tolerance)?,
        tolerance,
        32,
    )?;
    let time = Seconds::new(0.003123)?;
    let switches = [
        ResistanceSwitch {
            time,
            resistor: "high",
            resistance: Ohms::new(1000.)?,
        },
        ResistanceSwitch {
            time,
            resistor: "low",
            resistance: Ohms::new(10.)?,
        },
    ];
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out,"case,time_s,high_ohm,capacitor_v,inductor_a,source_w,heat_w,electric_j,magnetic_j,interval_source_j,interval_heat_j,interval_damping_j,interval_residual_j,interval_absolute_j,interval_normalized,source_j,heat_j,damping_j,residual_j,absolute_j,normalized")?;
    for kind in ["RC", "RL", "RLC"] {
        let mut circuit = LinearRlcCircuit::new();
        let v = circuit.add_node("supply")?;
        let port = circuit.add_node("port")?;
        let g = NodeId::ground();
        circuit.add_voltage_source("source", v.clone(), g.clone(), Volts::new(10.)?)?;
        circuit.add_resistor("high", v, port.clone(), Ohms::new(10.)?)?;
        circuit.add_resistor("low", port.clone(), g.clone(), Ohms::new(1000.)?)?;
        let end = match kind {
            "RL" => g.clone(),
            "RC" => port.clone(),
            _ => circuit.add_node("storage")?,
        };
        if kind != "RC" {
            circuit.add_inductor("L", port, end.clone(), Henries::new(0.01)?, Amps::ZERO)?;
        }
        if kind != "RL" {
            circuit.add_capacitor("C", end, g, Farads::new(1e-5)?, Volts::ZERO)?;
        }
        let samples = circuit.run_adaptive_backward_euler_with_switches(
            Seconds::new(0.008)?,
            options,
            &switches,
        )?;
        let mut source = 0.;
        let mut heat = 0.;
        let mut damping = 0.;
        let mut previous = 0.;
        for sample in samples {
            let t = sample.time().get();
            let dt = t - previous;
            previous = t;
            let high = if t <= time.get() { 10. } else { 1000. };
            let cap = sample
                .capacitor_voltage("C")
                .map(|x| x.get().to_string())
                .unwrap_or_default();
            let coil = sample
                .inductor_current("L")
                .map(|x| x.get().to_string())
                .unwrap_or_default();
            let electric = sample.total_capacitor_energy().get();
            let magnetic = sample.total_inductor_energy().get();
            let e = sample.energy_balance();
            let input = e.source_energy_delivered().get();
            let loss = e.resistor_energy_dissipated().get();
            let artificial = e.backward_euler_numerical_dissipation().get();
            let r = e.residual().get();
            source += input;
            heat += loss;
            damping += artificial;
            // Both stores start at zero. Reconstruct the cumulative balance
            // independently of the sum of interval residuals.
            let balance = source - heat - electric - magnetic - damping;
            let scale = source.abs() + heat + electric + magnetic + damping;
            writeln!(out,"{kind},{t},{high},{cap},{coil},{},{},{electric},{magnetic},{input},{loss},{artificial},{r},{},{},{source},{heat},{damping},{balance},{},{}",
                input/dt,loss/dt,r.abs(),e.normalized_residual(),balance.abs(),if scale == 0. {0.} else {balance.abs()/scale})?;
        }
    }
    out.flush()?;
    Ok(())
}
