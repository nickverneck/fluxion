//! Developer timing harness for the bounded Shockley backward-Euler path.
//!
//! Run with:
//! `cargo run --release -p electrocad-circuit --example shockley_transient_profile`
//!
//! This reports isolated Circuit clone/build estimates and end-to-end fixed
//! step time. The isolated timings do not attribute CPU samples inside the
//! solver; they are useful for deciding whether a dedicated profiler is
//! warranted before scaling this path.

use std::hint::black_box;
use std::time::Instant;

use electrocad_circuit::{Circuit, NodeId, ShockleyRlcCircuit};
use electrocad_units::{Amps, Farads, Kelvins, Ohms, Seconds, Volts};

const BRANCH_COUNTS: [usize; 3] = [1, 8, 32];
const BATCHES: usize = 9;
const FULL_RUN_STEPS: usize = 200;
const TIME_STEP_S: f64 = 1.0e-4;
const CAPACITANCE_F: f64 = 1.0e-6;
const RESISTANCE_OHM: f64 = 1.0e3;
const SOURCE_V: f64 = 1.0;
const SATURATION_CURRENT_A: f64 = 1.0e-12;
const TEMPERATURE_K: f64 = 300.0;

struct Fixture {
    static_network: Circuit,
    transient: ShockleyRlcCircuit,
    outputs: Vec<NodeId>,
}

fn fixture(branches: usize) -> Fixture {
    let mut static_network = Circuit::new();
    let mut transient = ShockleyRlcCircuit::new();
    let supply_static = static_network.add_node("supply").unwrap();
    let supply = transient.add_node("supply").unwrap();
    static_network
        .add_voltage_source(
            "V1",
            supply_static.clone(),
            NodeId::ground(),
            Volts::new(SOURCE_V).unwrap(),
        )
        .unwrap();
    transient
        .add_voltage_source(
            "V1",
            supply.clone(),
            NodeId::ground(),
            Volts::new(SOURCE_V).unwrap(),
        )
        .unwrap();

    let mut outputs_static = Vec::with_capacity(branches);
    for index in 0..branches {
        let name = format!("out{index}");
        let output_static = static_network.add_node(&name).unwrap();
        let output = transient.add_node(&name).unwrap();
        let resistor_id = format!("R{index}");
        let diode_id = format!("D{index}");
        let capacitor_id = format!("C{index}");
        static_network
            .add_resistor(
                &resistor_id,
                supply_static.clone(),
                output_static.clone(),
                Ohms::new(RESISTANCE_OHM).unwrap(),
            )
            .unwrap();
        static_network
            .add_shockley_diode(
                &diode_id,
                output_static.clone(),
                NodeId::ground(),
                Amps::new(SATURATION_CURRENT_A).unwrap(),
                1.0,
                Kelvins::new(TEMPERATURE_K).unwrap(),
            )
            .unwrap();
        transient
            .add_resistor(
                &resistor_id,
                supply.clone(),
                output.clone(),
                Ohms::new(RESISTANCE_OHM).unwrap(),
            )
            .unwrap();
        transient
            .add_capacitor(
                &capacitor_id,
                output.clone(),
                NodeId::ground(),
                Farads::new(CAPACITANCE_F).unwrap(),
                Volts::ZERO,
            )
            .unwrap();
        transient
            .add_shockley_diode(
                &diode_id,
                output.clone(),
                NodeId::ground(),
                Amps::new(SATURATION_CURRENT_A).unwrap(),
                1.0,
                Kelvins::new(TEMPERATURE_K).unwrap(),
            )
            .unwrap();
        outputs_static.push(output_static);
    }

    Fixture {
        static_network,
        transient,
        outputs: outputs_static,
    }
}

fn with_companions(mut network: Circuit, outputs: &[NodeId]) -> Circuit {
    let dt = TIME_STEP_S;
    let conductance = CAPACITANCE_F / dt;
    let resistance = 1.0 / conductance;
    // A representative nonzero previous state, matching the late portion of
    // the clamp transient. Each capacitor receives the actual BE Norton pair:
    // R=dt/C and I_history=−(C/dt)V_prev from output to ground.
    let history_current = -conductance * 0.5;
    for (index, output) in outputs.iter().enumerate() {
        network
            .add_resistor(
                format!("__electrocad_be_capacitor_{index}_r"),
                output.clone(),
                NodeId::ground(),
                Ohms::new(resistance).unwrap(),
            )
            .unwrap();
        network
            .add_current_source(
                format!("__electrocad_be_capacitor_{index}_history"),
                output.clone(),
                NodeId::ground(),
                Amps::new(history_current).unwrap(),
            )
            .unwrap();
    }
    network
}

fn timed_batches(
    mut operation: impl FnMut(),
    warmup_iterations: usize,
    iterations: usize,
) -> Vec<f64> {
    for _ in 0..warmup_iterations {
        operation();
    }
    let mut samples = Vec::with_capacity(BATCHES);
    for _ in 0..BATCHES {
        let start = Instant::now();
        for _ in 0..iterations {
            operation();
        }
        samples.push(start.elapsed().as_nanos() as f64 / iterations as f64);
    }
    samples
}

fn summary(mut values: Vec<f64>) -> (f64, f64, f64) {
    values.sort_by(f64::total_cmp);
    let percentile = |fraction: f64| {
        let index = ((values.len() - 1) as f64 * fraction).round() as usize;
        values[index]
    };
    (percentile(0.5), percentile(0.1), percentile(0.9))
}

fn print_row(
    branches: usize,
    metric: &str,
    samples: &[f64],
    warmup_iterations: usize,
    iterations: usize,
    steps: Option<usize>,
) {
    let (median_ns, p10_ns, p90_ns) = summary(samples.to_vec());
    let samples_json = samples
        .iter()
        .map(|sample| format!("{sample:.3}"))
        .collect::<Vec<_>>()
        .join(",");
    println!(
        r#"{{"branches":{branches},"metric":"{metric}","median_ns_per_operation":{median_ns:.3},"p10_ns_per_operation":{p10_ns:.3},"p90_ns_per_operation":{p90_ns:.3},"batches":{BATCHES},"warmup_iterations":{warmup_iterations},"iterations_per_batch":{iterations},"steps_per_operation":{},"samples_ns_per_operation":[{samples_json}]}}"#,
        steps.map_or_else(|| "null".to_owned(), |value| value.to_string())
    );
}

fn main() {
    println!(
        r#"{{"kind":"metadata","profile":"{}","debug_assertions":{},"target_arch":"{}","time_step_s":{TIME_STEP_S},"full_run_steps":{FULL_RUN_STEPS},"measured_batches":{BATCHES},"percentile_index":"round((n−1)·p)"}}"#,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        cfg!(debug_assertions),
        std::env::consts::ARCH
    );
    for branches in BRANCH_COUNTS {
        let fixture = fixture(branches);

        let clone_iterations = 50_000;
        let clone_samples = timed_batches(
            || {
                black_box(fixture.static_network.clone());
            },
            2_000,
            clone_iterations,
        );
        print_row(
            branches,
            "clone_only",
            &clone_samples,
            2_000,
            clone_iterations,
            None,
        );

        let assembly_iterations = (20_000 / branches).max(1_000);
        let assembly_samples = timed_batches(
            || {
                black_box(with_companions(
                    fixture.static_network.clone(),
                    &fixture.outputs,
                ));
            },
            50,
            assembly_iterations,
        );
        print_row(
            branches,
            "clone_plus_capacitor_companions",
            &assembly_samples,
            50,
            assembly_iterations,
            None,
        );

        let mut full_run = || {
            black_box(
                fixture
                    .transient
                    .run_backward_euler(Seconds::new(TIME_STEP_S).unwrap(), FULL_RUN_STEPS)
                    .unwrap(),
            );
        };
        let full_run_samples = timed_batches(&mut full_run, 2, 1);
        print_row(
            branches,
            "full_transient_run",
            &full_run_samples,
            2,
            1,
            Some(FULL_RUN_STEPS),
        );
        let per_step = full_run_samples
            .iter()
            .map(|elapsed| elapsed / FULL_RUN_STEPS as f64)
            .collect::<Vec<_>>();
        print_row(branches, "full_transient_step", &per_step, 2, 1, Some(1));
    }
}
