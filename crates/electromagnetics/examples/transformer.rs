//! Linear transformer, time-domain MNA with cycle-resolved thermal feedback.
//! Configuration and reference equations in docs/experiments.md.
use electrocad_circuit::{LinearRlcCircuit, NodeId, PiecewiseLinearVoltageWaveform};
use electrocad_electromagnetics::transformer::{LinearCore, Winding};
use electrocad_simulation::Material;
use electrocad_units::{
    Amps, Celsius, Henries, Joules, Meters, Ohms, Seconds, SquareMeters, Volts,
    WattsPerSquareMeterKelvin,
};
use std::{
    error::Error,
    f64::consts::{SQRT_2, TAU},
    io::{self, Write},
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let n: u32 = args.next().as_deref().unwrap_or("512").parse()?;
    let cycles: u32 = args.next().as_deref().unwrap_or("50").parse()?;
    let load: f64 = args.next().as_deref().unwrap_or("8").parse()?;
    if !(4..=1_000_000).contains(&n) || cycles == 0 || args.next().is_some() {
        return Err("usage: transformer [samples_per_cycle [cycles [load_ohm]]]".into());
    }
    let core = LinearCore {
        area: SquareMeters::new(8e-4)?,
        path: Meters::new(0.25)?,
        relative_permeability: 1500.,
    };
    let windings = [
        Winding {
            turns: 200,
            mean_turn_length: Meters::new(0.16)?,
            material: Material::Copper,
            awg: 22,
            leakage: Henries::new(0.0024)?,
        },
        Winding {
            turns: 100,
            mean_turn_length: Meters::new(0.18)?,
            material: Material::Copper,
            awg: 20,
            leakage: Henries::new(0.0006)?,
        },
    ];
    let model = core.equivalent(windings)?;
    let ambient = Celsius::new(25.)?;
    let h = WattsPerSquareMeterKelvin::new(10.)?;
    let period = Seconds::new(1. / 50.)?;
    let duration = period.get();
    let mut knots = Vec::new();
    for j in 0..=n {
        let phase = f64::from(j) / f64::from(n);
        knots.push((
            Seconds::new(duration * phase)?,
            Volts::new(12. * SQRT_2 * (TAU * phase).cos())?,
        ));
    }
    let source = PiecewiseLinearVoltageWaveform::new(knots)?;
    let mut currents = [Amps::ZERO; 2];
    let mut temps = [ambient; 2];
    let mut magnetic = 0.;
    let mut totals = [0.; 5];
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out,"time_s,primary_rms_a,secondary_rms_a,load_rms_v,magnetizing_rms_a,peak_flux_wb,rp_ohm,rs_ohm,tp_c,ts_c,input_w,output_w,copper_w,cycle_output_input_ratio,copper_only_efficiency,magnetic_j,source_j,load_j,stored_heat_j,cooling_j,be_loss_j,interval_residual_j,interval_absolute_j,interval_normalized,residual_j,absolute_j,normalized,peak_electrical_residual_j")?;
    for cycle in 1..=cycles {
        let [p, s] = model.wires;
        let r = [p.resistance_at(temps[0])?, s.resistance_at(temps[1])?];
        let mut c = LinearRlcCircuit::new();
        let v = c.add_node("drive")?;
        let a = c.add_node("primary")?;
        let b = c.add_node("secondary")?;
        let y = c.add_node("output")?;
        let g = NodeId::ground();
        c.add_piecewise_linear_voltage_source("source", v.clone(), g.clone(), source.clone())?;
        c.add_resistor("primary_R", v, a.clone(), r[0])?;
        c.add_resistor("secondary_R", b.clone(), y.clone(), r[1])?;
        c.add_resistor("load", y, g.clone(), Ohms::new(load)?)?;
        for (idx, (id, node)) in [("P", a), ("S", b)].into_iter().enumerate() {
            c.add_inductor(
                id,
                node,
                g.clone(),
                model.self_inductances[idx],
                currents[idx],
            )?;
        }
        c.couple_inductors("P", "S", model.mutual)?;
        let samples = c.run_backward_euler_with_waveforms(period, period)?;
        let start = magnetic;
        let mut t = 0.;
        let mut integrals = [0.; 3];
        let mut peak = 0_f64;
        let mut electrical = 0_f64;
        let mut input = 0.;
        let mut damping = 0.;
        for sample in samples {
            let dt = sample.time().get() - t;
            t = sample.time().get();
            currents = ["P", "S"].map(|id| sample.inductor_current(id).unwrap());
            let mag = model.magnetizing_current(currents)?;
            let flux = model.flux(currents)?.get();
            peak = peak.max(flux.abs());
            for (acc, i) in integrals.iter_mut().zip([currents[0], currents[1], mag]) {
                *acc += i.get().powi(2) * dt;
            }
            let e = *sample.energy_balance();
            input += e.source_energy_delivered().get();
            damping += e.backward_euler_numerical_dissipation().get();
            electrical = electrical.max(e.residual().get().abs());
            magnetic = sample.total_inductor_energy().get();
        }
        let output = load * integrals[1];
        let mut flows = [input, output, 0., 0., damping];
        let mut copper = 0.;
        for i in 0..2 {
            let work = r[i].get() * integrals[i];
            copper += work;
            let heat = model.wires[i].advance_wire_heat(
                temps[i],
                ambient,
                h,
                Joules::new(work)?,
                period,
            )?;
            temps[i] = heat.temperature;
            flows[2] += heat.stored_change.get();
            flows[3] += heat.to_ambient.get();
        }
        for (total, val) in totals.iter_mut().zip(flows) {
            *total += val;
        }
        let balance = |f: [f64; 5], change: f64| {
            let residual = f[0] - f[1] - f[2] - f[3] - f[4] - change;
            let scale = f.iter().map(|v| v.abs()).sum::<f64>() + change.abs();
            (
                residual,
                if scale == 0. {
                    0.
                } else {
                    residual.abs() / scale
                },
            )
        };
        let (err, norm) = balance(flows, magnetic - start);
        let (net, relative) = balance(totals, magnetic);
        let [ip, is, im] = integrals.map(|x| (x / duration).sqrt());
        let [source_j, load_j, store_j, air_j, loss_j] = totals;
        writeln!(out,"{},{ip},{is},{},{im},{peak},{},{},{},{},{},{},{},{},{},{magnetic},{source_j},{load_j},{store_j},{air_j},{loss_j},{err},{},{norm},{net},{},{relative},{electrical}",
            f64::from(cycle)*duration,is*load,r[0].get(),r[1].get(),temps[0].get(),temps[1].get(),
            input/duration,output/duration,copper/duration,output/input,output/(output+copper),err.abs(),net.abs())?;
    }
    out.flush()?;
    Ok(())
}
