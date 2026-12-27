//! Experiment 5. Two coaxial loops, voltage step and a secondary load.
//! The resistances are prescribed total equivalent values. No thermal feedback.
use electrocad_circuit::{LinearRlcCircuit, NodeId};
use electrocad_electromagnetics::mutual::RoundLoop;
use electrocad_units::{Amps, Meters, Ohms, Seconds, Volts};
use std::error::Error;
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let steps: usize = args.next().as_deref().unwrap_or("4000").parse()?;
    let segments: usize = args.next().as_deref().unwrap_or("512").parse()?;
    let load: f64 = args.next().as_deref().unwrap_or("0.001").parse()?;
    if args.next().is_some() || steps == 0 {
        return Err("usage: coupled_loops [positive_steps [segments [load_ohm]]]".into());
    }
    let primary = RoundLoop {
        z: Meters::ZERO,
        radius: Meters::new(0.1)?,
        wire_radius: Meters::new(0.001)?,
    };
    let secondary = RoundLoop {
        z: Meters::new(0.05)?,
        ..primary
    };
    let l1 = primary.self_inductance()?;
    let l2 = secondary.self_inductance()?;
    let m = primary.mutual_inductance(secondary, segments)?;
    let mut circuit = LinearRlcCircuit::new();
    let supply = circuit.add_node("supply")?;
    let p = circuit.add_node("primary")?;
    let s = circuit.add_node("secondary")?;
    let out = circuit.add_node("load")?;
    let g = NodeId::ground();
    circuit.add_voltage_source("drive", supply.clone(), g.clone(), Volts::new(0.005)?)?;
    circuit.add_resistor("primary_R", supply, p.clone(), Ohms::new(0.005)?)?;
    circuit.add_inductor("Lp", p, g.clone(), l1, Amps::ZERO)?;
    circuit.add_inductor("Ls", s.clone(), g.clone(), l2, Amps::ZERO)?;
    circuit.add_resistor("secondary_R", s, out.clone(), Ohms::new(0.004)?)?;
    circuit.add_resistor("load", out, g, Ohms::new(load)?)?;
    circuit.couple_inductors("Lp", "Ls", m)?;
    let h = 0.001 / steps as f64;
    let samples = circuit.run_backward_euler(Seconds::new(h)?, steps)?;
    let mut writer = io::BufWriter::new(io::stdout().lock());
    writeln!(writer,"time_s,lp_h,ls_h,m_h,ip_a,is_a,linkage_p_wb,linkage_s_wb,emf_p_v,emf_s_v,mutual_emf_s_v,source_w,load_w,source_j,load_j,winding_heat_j,magnetic_j,be_loss_j,interval_residual_j,interval_absolute_j,interval_normalized,residual_j,absolute_j,normalized")?;
    let (mut old_p, mut old_s, mut old_i) = (0., 0., 0.);
    let (mut source, mut work, mut heat, mut damping) = (0., 0., 0., 0.);
    for sample in samples {
        let e = *sample.energy_balance();
        let i = sample.inductor_current("Lp").unwrap().get();
        let j = sample.inductor_current("Ls").unwrap().get();
        let fp = sample.flux_linkage("Lp").unwrap().get();
        let fs = sample.flux_linkage("Ls").unwrap().get();
        let magnetic = sample.total_inductor_energy().get();
        let loss = load * j * j;
        source += e.source_energy_delivered().get();
        work += h * loss;
        heat += h * (0.005 * i * i + 0.004 * j * j);
        damping += e.backward_euler_numerical_dissipation().get();
        let residual = source - work - heat - magnetic - damping;
        let scale = source.abs() + work + heat + magnetic + damping;
        let r = e.residual().get();
        writeln!(writer,"{},{},{},{},{i},{j},{fp},{fs},{},{},{},{},{loss},{source},{work},{heat},{magnetic},{damping},{r},{},{},{residual},{},{}",
            sample.time().get(),l1.get(),l2.get(),m.get(),(old_p-fp)/h,(old_s-fs)/h,m.get()*(old_i-i)/h,
            0.005*i,r.abs(),e.normalized_residual(),residual.abs(),if scale == 0. {0.} else {residual.abs()/scale})?;
        (old_p, old_s, old_i) = (fp, fs, i);
    }
    writer.flush()?;
    Ok(())
}
