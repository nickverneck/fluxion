use std::{fs, path::Path};

use truck_meshalgo::prelude::*;
use truck_stepio::{r#in::*, out::*};
use truck_topology::shell::ShellCondition;

// Absolute model-coordinate tolerance for this fixture regression check. It
// does not state the tessellator's surface-deviation error.
const BBOX_TOLERANCE: f64 = 1.0e-9;

fn assert_extent(label: &str, actual: [f64; 3], expected: [f64; 3]) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() <= BBOX_TOLERANCE,
            "{label} axis {axis}: expected {}, got {} (tolerance {})",
            expected[axis],
            actual[axis],
            BBOX_TOLERANCE
        );
    }
}

fn main() {
    for name in std::env::args().skip(1) {
        let path = Path::new(&name);
        let expected_extent = match path.file_name().and_then(|name| name.to_str()) {
            Some("occt-cube.step") => [10.0, 10.0, 10.0],
            Some("occt-torus.step") => [24.0, 24.0, 4.0],
            other => panic!("unexpected fixture name: {other:?}"),
        };
        let src = fs::read_to_string(path).expect("read STEP fixture");
        let table = Table::from_step(&src).expect("parse STEP");
        assert_eq!(table.shell.len(), 1, "expected one shell in {name}");
        println!(
            "{}: parsed shell count {}",
            path.file_name().unwrap().to_string_lossy(),
            table.shell.len()
        );

        let mut first_export = None;
        for (index, shell) in table.shell.values().enumerate() {
            let compressed = table
                .to_compressed_shell(shell)
                .expect("convert STEP shell");
            let mut mesh = compressed.triangulation(0.01).to_polygon();
            let bounds = mesh.bounding_box();
            let extent = bounds.max() - bounds.min();
            mesh.put_together_same_attrs(TOLERANCE * 50.0)
                .remove_degenerate_faces();
            assert_eq!(
                mesh.shell_condition(),
                ShellCondition::Closed,
                "imported shell {index} in {name}"
            );
            assert_extent(
                &format!("imported shell {index} in {name}"),
                [extent.x, extent.y, extent.z],
                expected_extent,
            );
            println!(
                "  shell {index}: B-rep faces={} edges={} vertices={}; positions={} triangles={} quads={} other={}; bbox={:.9},{:.9},{:.9}; welded={:?}",
                compressed.faces.len(),
                compressed.edges.len(),
                compressed.vertices.len(),
                mesh.positions().len(),
                mesh.tri_faces().len(),
                mesh.quad_faces().len(),
                mesh.other_faces().len(),
                extent.x,
                extent.y,
                extent.z,
                mesh.shell_condition()
            );

            if first_export.is_none() {
                first_export = Some(
                    CompleteStepDisplay::new(StepModel::from(&compressed), Default::default())
                        .to_string(),
                );
            }
        }

        let output = first_export.expect("exported STEP shell");
        println!("  first-shell STEP output bytes={}", output.len());
        let reimport = Table::from_step(&output).expect("parse Truck STEP export");
        assert_eq!(reimport.shell.len(), 1, "expected one reimported shell");
        let shell = reimport.shell.values().next().expect("shell in output");
        let compressed = reimport
            .to_compressed_shell(shell)
            .expect("convert exported shell");
        let mut mesh = compressed.triangulation(0.01).to_polygon();
        let bounds = mesh.bounding_box();
        let extent = bounds.max() - bounds.min();
        mesh.put_together_same_attrs(TOLERANCE * 50.0)
            .remove_degenerate_faces();
        assert_eq!(
            mesh.shell_condition(),
            ShellCondition::Closed,
            "reimported shell in {name}"
        );
        assert_extent(
            &format!("reimported shell in {name}"),
            [extent.x, extent.y, extent.z],
            expected_extent,
        );
        println!(
            "  reimport: B-rep faces={}; bbox={:.9},{:.9},{:.9}; welded={:?}; triangles={}",
            compressed.faces.len(),
            extent.x,
            extent.y,
            extent.z,
            mesh.shell_condition(),
            mesh.tri_faces().len()
        );
    }
}
