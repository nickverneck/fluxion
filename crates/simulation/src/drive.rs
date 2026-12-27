//! PM DC motor on a rigid shaft. Positive current draws from the battery,
//! positive speed produces opposing back EMF. The controller is a closed
//! series switch with constant resistance. All thermal states start at air
//! temperature, the shaft starts at rest and all currents start at zero.
use super::{
    advance_simulation_clock, thermal_context, thermal_solution, time_step_to_target,
    validate_battery, validate_nonnegative, validate_positive, validate_temperature, BatteryConfig,
    SimError, StopEvent, WireConfig,
};
use electrocad_units::{
    Amps, Celsius, Henries, Joules, JoulesPerKelvin, KilogramSquareMeters,
    NewtonMeterSecondsPerRadian, NewtonMeters, NewtonMetersPerAmp, Ohms, RadiansPerSecond,
    RadiansPerSecondSquared, Seconds, Volts, WattsPerKelvin, WattsPerSquareMeterKelvin,
};

#[derive(Clone, Copy, Debug)]
pub struct DcMachine {
    pub winding: WireConfig,
    pub inductance: Henries,
    /// Equal numerical constants for torque (N m/A) and EMF (V s/rad).
    pub constant: NewtonMetersPerAmp,
}

/// A PM generator on the same rigid shaft. Positive current supplies the
/// external resistor. Positive torque here opposes shaft motion.
#[derive(Clone, Copy, Debug)]
pub struct Generator {
    pub machine: DcMachine,
    pub load: Ohms,
}

#[derive(Clone, Copy, Debug)]
pub struct GeneratorState {
    pub temperature: Celsius,
    pub current: Amps,
    pub opposing_torque: NewtonMeters,
    pub emf: Volts,
}

#[derive(Clone, Copy, Debug)]
pub struct Drive {
    pub battery: BatteryConfig,
    pub battery_heat_capacity: JoulesPerKelvin,
    pub battery_conductance: WattsPerKelvin,
    pub leads: [WireConfig; 2],
    pub controller: Ohms,
    pub motor: DcMachine,
    pub generator: Option<Generator>,
    /// Total reflected inertia at the shaft, including the load.
    pub inertia: KilogramSquareMeters,
    pub friction: NewtonMeterSecondsPerRadian,
    pub mechanical_load: NewtonMeterSecondsPerRadian,
    pub air: Celsius,
    pub convection: WattsPerSquareMeterKelvin,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DriveEnergy {
    pub chemical: Joules,
    pub controller_heat: Joules,
    pub friction_heat: Joules,
    pub mechanical_output: Joules,
    pub generator_output: Joules,
    pub kinetic_change: Joules,
    pub magnetic_change: Joules,
    pub thermal_change: Joules,
    pub cooling: Joules,
    // Internal transfers are diagnostics only.
    pub battery_heat: Joules,
    pub lead_heat: Joules,
    pub motor_heat: Joules,
    pub motor_conversion: Joules,
    pub generator_conversion: Joules,
    pub generator_heat: Joules,
}

impl DriveEnergy {
    fn terms(self) -> [f64; 9] {
        [
            self.chemical.get(),
            -self.controller_heat.get(),
            -self.friction_heat.get(),
            -self.mechanical_output.get(),
            -self.generator_output.get(),
            -self.kinetic_change.get(),
            -self.magnetic_change.get(),
            -self.thermal_change.get(),
            -self.cooling.get(),
        ]
    }
    pub fn residual(self) -> Result<Joules, SimError> {
        Ok(Joules::new(self.terms().iter().sum())?)
    }
    pub fn normalized_residual(self) -> Result<f64, SimError> {
        let scale = self.terms().into_iter().map(f64::abs).sum::<f64>();
        validate_nonnegative("drive ledger scale", scale)?;
        Ok(if scale == 0. {
            0.
        } else {
            self.residual()?.get().abs() / scale
        })
    }
    fn add(&mut self, e: Self) -> Result<(), SimError> {
        macro_rules! add {
            ($($name:ident),*) => {$(self.$name=Joules::new(self.$name.get()+e.$name.get())?;)*};
        }
        add!(
            chemical,
            controller_heat,
            friction_heat,
            mechanical_output,
            kinetic_change,
            magnetic_change,
            thermal_change,
            cooling,
            battery_heat,
            lead_heat,
            motor_heat,
            motor_conversion,
            generator_conversion,
            generator_heat,
            generator_output
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DriveState {
    pub time: Seconds,
    pub soc: f64,
    pub current: Amps,
    pub speed: RadiansPerSecond,
    pub battery_temperature: Celsius,
    pub generator: Option<GeneratorState>,
    /// Positive conductor, return conductor, motor armature.
    pub temperatures: [Celsius; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct DriveReport {
    pub state: DriveState,
    pub elapsed: Seconds,
    pub terminal: Volts,
    pub torque: NewtonMeters,
    pub back_emf: Volts,
    pub acceleration: RadiansPerSecondSquared,
    pub interval: DriveEnergy,
    pub energy: DriveEnergy,
    pub iterations: usize,
    pub stop: Option<StopEvent>,
}

impl Drive {
    fn wires(&self) -> [WireConfig; 3] {
        [self.leads[0], self.leads[1], self.motor.winding]
    }

    fn initial(&self) -> Result<DriveState, SimError> {
        let initial = validate_battery(self.battery)?;
        if self.battery.polarization.is_some() || initial <= self.battery.cutoff_voltage {
            return Err(SimError::InvalidConfiguration(
                "drive requires an unpolarized battery above cutoff",
            ));
        }
        validate_positive("motor constant", self.motor.constant.get())?;
        validate_positive("motor inductance", self.motor.inductance.get())?;
        if let Some(g) = self.generator {
            validate_positive("generator constant", g.machine.constant.get())?;
            validate_positive("generator inductance", g.machine.inductance.get())?;
            validate_positive("generator load", g.load.get())?;
            g.machine.winding.resistance_at(self.air)?;
        }
        validate_positive("shaft inertia", self.inertia.get())?;
        validate_positive("battery heat capacity", self.battery_heat_capacity.get())?;
        for (name, value) in [
            ("battery conductance", self.battery_conductance.get()),
            ("convection", self.convection.get()),
            ("friction", self.friction.get()),
            ("mechanical load", self.mechanical_load.get()),
            ("controller resistance", self.controller.get()),
        ] {
            validate_nonnegative(name, value)?;
        }
        for wire in self.wires() {
            wire.resistance_at(self.air)?;
        }
        Ok(DriveState {
            time: Seconds::ZERO,
            soc: self.battery.initial_soc,
            current: Amps::ZERO,
            speed: RadiansPerSecond::ZERO,
            battery_temperature: self.air,
            generator: self.generator.map(|_| GeneratorState {
                temperature: self.air,
                current: Amps::ZERO,
                opposing_torque: NewtonMeters::ZERO,
                emf: Volts::ZERO,
            }),
            temperatures: [self.air; 3],
        })
    }

    /// Implicit midpoint for current, charge and speed. At each thermal
    /// iteration eliminate armature current from the scalar shaft equation.
    /// The midpoint work identity exactly matches quadratic storage changes.
    fn trial(&self, old: DriveState, elapsed: Seconds) -> Result<DriveReport, SimError> {
        let h = elapsed.get();
        let u = self.battery.open_circuit_voltage(old.soc)?.get();
        let slope = self.battery.nominal_voltage.get()
            - self
                .battery
                .empty_voltage
                .unwrap_or(self.battery.nominal_voltage)
                .get();
        let q = self.battery.capacity.get() * 3600.;
        let rb = self.battery.internal_resistance.get();
        let k = self.motor.constant.get();
        let l = self.motor.inductance.get();
        let inertia = self.inertia.get();
        let friction = self.friction.get();
        let load = self.mechanical_load.get();
        let a = 2. * l / h;
        let b = 2. * inertia / h;
        let wires = self.wires();
        let mut mean = old.temperatures;
        let mut gen_mean = old.generator.map_or(self.air, |s| s.temperature);
        let old_gen = old.generator.map_or(0., |s| s.current.get());
        let (kg, lg, rl) = self.generator.map_or((0., 0., 0.), |g| {
            (
                g.machine.constant.get(),
                g.machine.inductance.get(),
                g.load.get(),
            )
        });
        for iterations in 1..=32 {
            let mut r = [0.; 3];
            for (idx, wire) in wires.iter().enumerate() {
                r[idx] = wire.resistance_at(mean[idx])?.get();
            }
            let z = a + rb + self.controller.get() + r.iter().sum::<f64>() + 0.5 * h * slope / q;
            let drive = u + a * old.current.get();
            // Generator midpoint current j = offset + slope * omega.
            // Reflect its load into the shaft solve before computing i.
            let (rg, offset, rate) = if let Some(g) = self.generator {
                let rg = g.machine.winding.resistance_at(gen_mean)?.get();
                let history = 2. * lg / h;
                let zg = history + rg + rl;
                validate_positive("generator midpoint impedance", zg)?;
                (rg, history * old_gen / zg, kg / zg)
            } else {
                (0., 0., 0.)
            };
            validate_positive("motor midpoint impedance", z)?;
            let omega = (b * old.speed.get() + k * drive / z - kg * offset)
                / (b + friction + load + k * k / z + kg * rate);
            let j = offset + rate * omega;
            let gen_end = 2. * j - old_gen;
            let i = (drive - k * omega) / z;
            let current = Amps::new(2. * i - old.current.get())?;
            let speed = RadiansPerSecond::new(2. * omega - old.speed.get())?;
            if current.get() < 0. || speed.get() < 0. {
                return Err(SimError::InvalidConfiguration(
                    "drive supports forward motoring only, check timestep and loading",
                ));
            }
            let charge = h * i;
            let soc = old.soc - charge / q;
            let delta_u = slope * charge / q;
            let terminal = Volts::new(u - delta_u - rb * current.get())?;
            let time = advance_simulation_clock(old.time, elapsed)?;
            let stop = if soc <= self.battery.cutoff_soc {
                Some(StopEvent::StateOfChargeCutoff {
                    time,
                    state_of_charge: soc,
                })
            } else if terminal <= self.battery.cutoff_voltage {
                Some(StopEvent::VoltageCutoff {
                    time,
                    terminal_voltage: terminal,
                })
            } else {
                None
            };

            let integrand = h * i * i;
            let battery_heat = rb * integrand;
            let capacity = self.battery_heat_capacity.get();
            let context = thermal_context(
                old.battery_temperature,
                self.air,
                capacity,
                self.battery_conductance.get(),
                h,
            )?;
            let (tb, _, mut cooling) = thermal_solution(context, battery_heat / h);
            let battery_temperature = Celsius::new(tb)?;
            validate_temperature(battery_temperature)?;
            let mut thermal = capacity * (tb - old.battery_temperature.get());
            let mut temperatures = old.temperatures;
            let mut error = 0_f64;
            for (idx, wire) in wires.iter().enumerate() {
                let heat = wire.advance_wire_heat(
                    old.temperatures[idx],
                    self.air,
                    self.convection,
                    Joules::new(integrand * r[idx])?,
                    elapsed,
                )?;
                temperatures[idx] = heat.temperature;
                let next = 0.5 * (old.temperatures[idx].get() + heat.temperature.get());
                error = error.max((next - mean[idx].get()).abs());
                mean[idx] = Celsius::new(next)?;
                thermal += heat.stored_change.get();
                cooling += heat.to_ambient.get();
            }
            let generator = if let Some((g, previous)) = self.generator.zip(old.generator) {
                let heat = g.machine.winding.advance_wire_heat(
                    previous.temperature,
                    self.air,
                    self.convection,
                    Joules::new(h * j * j * rg)?,
                    elapsed,
                )?;
                let next = 0.5 * (previous.temperature.get() + heat.temperature.get());
                error = error.max((next - gen_mean.get()).abs());
                gen_mean = Celsius::new(next)?;
                thermal += heat.stored_change.get();
                cooling += heat.to_ambient.get();
                Some(GeneratorState {
                    temperature: heat.temperature,
                    current: Amps::new(gen_end)?,
                    opposing_torque: NewtonMeters::new(kg * gen_end)?,
                    emf: Volts::new(kg * speed.get())?,
                })
            } else {
                None
            };
            if error > 1e-10 {
                continue;
            }
            let interval = DriveEnergy {
                chemical: Joules::new(charge * (u - 0.5 * delta_u))?,
                controller_heat: Joules::new(self.controller.get() * integrand)?,
                friction_heat: Joules::new(h * friction * omega * omega)?,
                mechanical_output: Joules::new(h * load * omega * omega)?,
                kinetic_change: Joules::new(
                    0.5 * inertia * (speed.get().powi(2) - old.speed.get().powi(2)),
                )?,
                magnetic_change: Joules::new(
                    0.5 * l * (current.get().powi(2) - old.current.get().powi(2))
                        + 0.5 * lg * (gen_end.powi(2) - old_gen.powi(2)),
                )?,
                thermal_change: Joules::new(thermal)?,
                cooling: Joules::new(cooling)?,
                battery_heat: Joules::new(battery_heat)?,
                lead_heat: Joules::new((r[0] + r[1]) * integrand)?,
                motor_heat: Joules::new(r[2] * integrand)?,
                motor_conversion: Joules::new(k * i * omega * h)?,
                generator_conversion: Joules::new(kg * j * omega * h)?,
                generator_output: Joules::new(rl * j * j * h)?,
                generator_heat: Joules::new(rg * j * j * h)?,
            };
            interval.normalized_residual()?;
            return Ok(DriveReport {
                state: DriveState {
                    time,
                    soc,
                    current,
                    speed,
                    battery_temperature,
                    generator,
                    temperatures,
                },
                elapsed,
                terminal,
                torque: NewtonMeters::new(k * current.get())?,
                back_emf: Volts::new(k * speed.get())?,
                acceleration: RadiansPerSecondSquared::new(
                    (k * current.get() - (friction + load) * speed.get() - kg * gen_end) / inertia,
                )?,
                interval,
                energy: DriveEnergy::default(),
                iterations,
                stop,
            });
        }
        Err(SimError::ThermalSolveDidNotConverge)
    }

    /// Advance until duration or first bracketed battery cutoff. Choose
    /// steps that resolve armature and shaft transients. A terminal dip
    /// wholly inside one step cannot be detected by an endpoint bracket.
    pub fn run(&self, duration: Seconds, step: Seconds) -> Result<Vec<DriveReport>, SimError> {
        let mut state = self.initial()?;
        let mut energy = DriveEnergy::default();
        let mut reports = Vec::new();
        while let Some(dt) = time_step_to_target(state.time, duration, step)? {
            let mut report = self.trial(state, dt)?;
            if report.stop.is_some() {
                let (mut low, mut high) = (0., dt.get());
                let mut feasible: Option<DriveReport> = None;
                for _ in 0..80 {
                    let mid = 0.5 * (low + high);
                    let resolved = high - low <= 1e-12 * dt.get().max(1.)
                        && (report.state.soc >= 0.
                            || feasible.is_some_and(|r| r.state.soc <= 1e-13));
                    if resolved || mid <= low || mid >= high {
                        break;
                    }
                    let candidate = self.trial(state, Seconds::new(mid)?)?;
                    if candidate.stop.is_some() {
                        high = mid;
                        report = candidate;
                    } else {
                        low = mid;
                        feasible = Some(candidate);
                    }
                }
                if report.state.soc < 0. {
                    // The high side of a zero-SOC bracket can be negative.
                    // Retain the last physical state and its actual integrated
                    // charge instead of clamping an overspent reservoir.
                    report = feasible.filter(|r| r.state.soc <= 1e-13).ok_or(
                        SimError::InvalidConfiguration(
                            "unresolved drive depletion, reduce timestep",
                        ),
                    )?;
                    report.stop = Some(StopEvent::StateOfChargeCutoff {
                        time: report.state.time,
                        state_of_charge: report.state.soc,
                    });
                }
            }
            energy.add(report.interval)?;
            report.energy = energy;
            state = report.state;
            reports.push(report);
            if report.stop.is_some() || state.time == duration {
                break;
            }
        }
        Ok(reports)
    }
}
