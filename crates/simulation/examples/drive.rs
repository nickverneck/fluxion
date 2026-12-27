//! Runs the drive fixture with an optional loaded generator.
#[path = "drive/design.rs"]
mod design;
use electrocad_units::Seconds;
use std::{
    error::Error,
    io::{self, Write},
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let load: f64 = args.next().as_deref().unwrap_or("0.002").parse()?;
    let step: f64 = args.next().as_deref().unwrap_or("0.001").parse()?;
    let generator_load = args.next().map(|x| x.parse()).transpose()?;
    if args.next().is_some() {
        return Err(
            "expected mechanical load coefficient, step seconds and optional generator load ohms"
                .into(),
        );
    }
    let drive = design::design(load, generator_load)?;
    let reports = drive.run(Seconds::new(5.)?, Seconds::new(step)?)?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out,"time_s,soc,terminal_v,current_a,back_emf_v,torque_nm,speed_rad_s,acceleration_rad_s2,load_nm,friction_nm,battery_c,positive_c,negative_c,motor_c,terminal_w,converted_w,mechanical_load_w,chemical_j,controller_j,battery_heat_j,lead_heat_j,motor_heat_j,motor_conversion_j,kinetic_j,magnetic_j,thermal_j,cooling_j,friction_j,mechanical_load_j,generator_a,generator_emf_v,opposing_nm,generator_c,generated_w,load_w,generator_heat_j,generator_conversion_j,load_j,efficiency,interval_residual_j,interval_absolute_j,interval_normalized,residual_j,absolute_j,normalized,iterations")?;
    for r in reports {
        let s = r.state;
        let v = r.terminal.get();
        let i = s.current.get();
        let w = s.speed.get();
        let u = r.back_emf.get();
        let e = r.energy;
        let q = r.interval.residual()?.get();
        let residual = e.residual()?.get();
        let efficiency = (e.mechanical_output.get() + e.generator_output.get()) / e.chemical.get();
        write!(
            out,
            "{},{},{v},{i},{u},{},{w},{},{},{},{},{},{},{},{},{},{}",
            s.time.get(),
            s.soc,
            r.torque.get(),
            r.acceleration.get(),
            load * w,
            drive.friction.get() * w,
            s.battery_temperature.get(),
            s.temperatures[0].get(),
            s.temperatures[1].get(),
            s.temperatures[2].get(),
            i * v,
            u * i,
            load * w * w
        )?;
        for transfer in [
            e.chemical,
            e.controller_heat,
            e.battery_heat,
            e.lead_heat,
            e.motor_heat,
            e.motor_conversion,
            e.kinetic_change,
            e.magnetic_change,
            e.thermal_change,
            e.cooling,
            e.friction_heat,
            e.mechanical_output,
        ] {
            write!(out, ",{}", transfer.get())?;
        }
        if let Some((g, config)) = s.generator.zip(drive.generator) {
            let j = g.current.get();
            write!(
                out,
                ",{j},{},{},{},{},{},{},{},{}",
                g.emf.get(),
                g.opposing_torque.get(),
                g.temperature.get(),
                g.emf.get() * j,
                config.load.get() * j * j,
                e.generator_heat.get(),
                e.generator_conversion.get(),
                e.generator_output.get()
            )?;
        } else {
            write!(out, ",,,,,,,,,")?;
        }
        writeln!(
            out,
            ",{efficiency},{q},{},{},{residual},{},{},{}",
            q.abs(),
            r.interval.normalized_residual()?,
            residual.abs(),
            e.normalized_residual()?,
            r.iterations
        )?;
    }
    out.flush()?;
    Ok(())
}
