//! Spatial scalar pilot. A distributed sine potential along the upper
//! edge of a square, all other edges grounded. SI, no fringing.
use electrocad_circuit::sheet::{Domain, Sheet};
use electrocad_units::{FaradsPerMeter, Meters, Seconds, SiemensPerMeter, Volts};
use std::{
    error::Error,
    f64::consts::PI,
    io::{self, Write},
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let n: usize = args.next().as_deref().unwrap_or("64").parse()?;
    let annular = match args.next().as_deref() {
        None | Some("planar") => false,
        Some("coaxial") => true,
        _ => return Err("expected planar or coaxial".into()),
    };
    if args.next().is_some() {
        return Err("expected cell count along each axis".into());
    }
    let side = Meters::new(0.1)?;
    let design = Sheet {
        cells: [n, n],
        width: side,
        height: side,
        domain: if annular {
            Domain::Annular { inner_radius: side }
        } else {
            Domain::Planar {
                thickness: Meters::new(0.01)?,
            }
        },
        permittivity: FaradsPerMeter::new(2e-11)?,
        conductivity: SiemensPerMeter::new(1e-9)?,
    };
    let solution = design.solve(|x, y| {
        if annular {
            Volts::new((2. * side.get() / x.get()).ln() / 2_f64.ln()).unwrap()
        } else if y == side && x < side {
            Volts::new((PI * x.get() / side.get()).sin()).unwrap()
        } else {
            Volts::ZERO
        }
    })?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    let labels = if annular {
        "r_m,z_m,v,er_v_m,ez_v_m,jr_a_m2,jz_a_m2"
    } else {
        "x_m,y_m,v,ex_v_m,ey_v_m,jx_a_m2,jy_a_m2"
    };
    writeln!(out,"time_s,{labels},field_j,joule_w,work_j,heat_j,interval_residual_j,interval_absolute_j,interval_normalized,residual_j,absolute_j,normalized,backward_error")?;
    let mut work = 0.;
    let mut heat = 0.;
    for (k, (start, end)) in [(0., 0.5), (0.5, 1.), (1., 0.)].into_iter().enumerate() {
        let time = (k + 1) as f64 * 0.5;
        let step = solution.ramp(start, end, Seconds::new(0.5)?)?;
        work += step.boundary_work.get();
        heat += step.joule_heat.get();
        let stored = step.end_field_energy.get();
        let residual = work - heat - stored;
        let scale = work.abs() + heat + stored;
        let q = step.residual.get();
        for y in 0..n {
            for x in 0..n {
                let cell = solution.cell(x, y, end)?;
                writeln!(out,"{time},{},{},{},{},{},{},{},{stored},{},{work},{heat},{q},{},{},{residual},{},{},{}",
                    cell.center[0].get(),cell.center[1].get(),cell.potential.get(),
                    cell.electric[0].get(),cell.electric[1].get(),cell.current_density[0].get(),cell.current_density[1].get(),
                    step.end_power.get(),q.abs(),step.normalized_residual,residual.abs(),residual.abs()/scale,solution.backward_error())?;
            }
        }
    }
    out.flush()?;
    Ok(())
}
