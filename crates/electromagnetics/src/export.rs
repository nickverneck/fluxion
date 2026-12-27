//! Machine-readable exports for sampled magnetic-field results.

use std::borrow::Borrow;
use std::io::{self, Write};

use crate::{FieldError, MagneticFieldFrame};

/// Writes magnetic-field frames as a long-form CSV table.
///
/// Frames and observations are emitted in their stored order. `frame_index`
/// and `observation_index` are zero-based. Numeric fields use Rust's shortest
/// round-trip `f64` formatting and are expressed in SI units. Successful
/// samples have `status=ok` and an empty error code. Failed samples retain
/// their observation coordinates, have blank field components, and carry a
/// stable `error_code`; they are never omitted or replaced by zero. A frame
/// with no observations emits one `empty_frame` row with its time and frame
/// index, and the other sample-specific fields blank. An empty frame slice
/// emits only the header.
///
/// Error codes intentionally identify the error category, not the model name
/// carried by some [`FieldError`] variants. See the crate documentation for
/// the physical assumptions of the field samples; exporting does not change
/// their fidelity or imply that they are transient Maxwell solutions.
pub fn write_magnetic_field_frames_csv<W: Write>(
    frames: &[MagneticFieldFrame],
    writer: W,
) -> io::Result<()> {
    write_magnetic_field_stream_csv(frames, writer)
}

/// Same ordering, error encoding and units as [write_magnetic_field_frames_csv].
/// Accepts lazy, owned or borrowed frames without collecting the time series.
pub fn write_magnetic_field_stream_csv(
    frames: impl IntoIterator<Item = impl Borrow<MagneticFieldFrame>>,
    mut writer: impl Write,
) -> io::Result<()> {
    writeln!(
        writer,
        "frame_index,time_s,observation_index,x_m,y_m,z_m,b_x_t,b_y_t,b_z_t,status,error_code"
    )?;

    for (frame_index, frame) in frames.into_iter().enumerate() {
        let frame = frame.borrow();
        if frame.samples.is_empty() {
            writeln!(
                writer,
                "{frame_index},{},,,,,,,,empty_frame,",
                frame.time.get()
            )?;
            continue;
        }

        for (observation_index, sample) in frame.samples.iter().enumerate() {
            let x = sample.observation.x();
            let y = sample.observation.y();
            let z = sample.observation.z();
            match sample.field {
                Ok(field) => {
                    writeln!(
                        writer,
                        "{frame_index},{},{observation_index},{},{},{},{},{},{},ok,",
                        frame.time.get(),
                        x.get(),
                        y.get(),
                        z.get(),
                        field.x.get(),
                        field.y.get(),
                        field.z.get(),
                    )?;
                }
                Err(error) => {
                    writeln!(
                        writer,
                        "{frame_index},{},{observation_index},{},{},{},,,,error,{}",
                        frame.time.get(),
                        x.get(),
                        y.get(),
                        z.get(),
                        error_code(error),
                    )?;
                }
            }
        }
    }
    Ok(())
}

const fn error_code(error: FieldError) -> &'static str {
    match error {
        FieldError::ObservationOnWireAxis => "observation_on_wire_axis",
        FieldError::ObservationOnWireSegment => "observation_on_wire_segment",
        FieldError::InvalidSegmentLength => "invalid_segment_length",
        FieldError::InvalidLoopRadius => "invalid_loop_radius",
        FieldError::InvalidSolenoidLength => "invalid_solenoid_length",
        FieldError::InvalidSolenoidRadius => "invalid_solenoid_radius",
        FieldError::InvalidObservationRadius => "invalid_observation_radius",
        FieldError::NegativeInductionStartTime => "negative_induction_start_time",
        FieldError::NonIncreasingSolenoidCurrentInterval => {
            "non_increasing_solenoid_current_interval"
        }
        FieldError::ZeroTurns => "zero_turns",
        FieldError::GeometryOutOfRange(_) => "geometry_out_of_range",
        FieldError::FieldOutOfRange(_) => "field_out_of_range",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MagneticField, MagneticFieldSample};
    use electrocad_geometry::Point3;
    use electrocad_units::{Seconds, Teslas};

    fn point(x: f64, y: f64, z: f64) -> Point3 {
        Point3::from_meters(x, y, z).unwrap()
    }

    fn sample(
        observation: Point3,
        field: Result<MagneticField, FieldError>,
    ) -> MagneticFieldSample {
        MagneticFieldSample { observation, field }
    }

    fn frame(time: f64, samples: Vec<MagneticFieldSample>) -> MagneticFieldFrame {
        MagneticFieldFrame {
            time: Seconds::new(time).unwrap(),
            samples,
        }
    }

    fn csv_rows(csv: &str) -> Vec<Vec<&str>> {
        csv.lines().map(|line| line.split(',').collect()).collect()
    }

    #[test]
    fn writes_successful_samples_in_frame_and_observation_order_with_round_trip_values() {
        let time_a = 1.234_567_890_123_456_7;
        let time_b = f64::from_bits(0x3fef_ffff_ffff_fffe);
        let x_a = -0.012_345_678_901_234_567;
        let y_a = f64::from_bits(0x3fa5_5555_5555_5555);
        let bz_a = 2.345_678_901_234_567e-9;
        let samples = vec![
            sample(
                point(x_a, y_a, 3.0),
                Ok(MagneticField {
                    x: Teslas::new(-1.234_567_890_123_456_7e-6).unwrap(),
                    y: Teslas::new(0.0).unwrap(),
                    z: Teslas::new(bz_a).unwrap(),
                }),
            ),
            sample(
                point(4.0, 5.0, 6.0),
                Ok(MagneticField {
                    x: Teslas::new(7.0).unwrap(),
                    y: Teslas::new(8.0).unwrap(),
                    z: Teslas::new(9.0).unwrap(),
                }),
            ),
        ];
        let frames = vec![frame(time_a, samples), frame(time_b, Vec::new())];

        let mut output = Vec::new();
        write_magnetic_field_frames_csv(&frames, &mut output).unwrap();
        let csv = String::from_utf8(output).unwrap();
        let rows = csv_rows(&csv);

        assert_eq!(
            rows[0],
            [
                "frame_index",
                "time_s",
                "observation_index",
                "x_m",
                "y_m",
                "z_m",
                "b_x_t",
                "b_y_t",
                "b_z_t",
                "status",
                "error_code"
            ]
        );
        assert_eq!(rows[1].len(), 11);
        assert_eq!(&rows[1][..3], ["0", &time_a.to_string(), "0"]);
        assert_eq!(rows[1][9..], ["ok", ""]);
        assert_eq!(rows[2][0], "0");
        assert_eq!(rows[2][2], "1");
        assert_eq!(rows[2][9..], ["ok", ""]);

        for (actual, expected) in [
            (rows[1][1], time_a),
            (rows[1][3], x_a),
            (rows[1][4], y_a),
            (rows[1][5], 3.0),
            (rows[1][6], -1.234_567_890_123_456_7e-6),
            (rows[1][7], 0.0),
            (rows[1][8], bz_a),
            (rows[2][1], time_a),
            (rows[2][3], 4.0),
            (rows[2][6], 7.0),
        ] {
            assert_eq!(actual.parse::<f64>().unwrap().to_bits(), expected.to_bits());
        }

        assert_eq!(rows[3].len(), 11);
        assert_eq!(rows[3][..2], ["1", &time_b.to_string()]);
        assert_eq!(rows[3][2], "");
        assert_eq!(rows[3][9], "empty_frame");
    }

    #[test]
    fn retains_point_local_errors_with_stable_codes_and_blank_field_components() {
        let frames = [frame(
            2.0,
            vec![
                sample(
                    point(0.0, 1.0, 0.0),
                    Ok(MagneticField {
                        x: Teslas::new(1.0e-6).unwrap(),
                        y: Teslas::ZERO,
                        z: Teslas::new(-3.0e-6).unwrap(),
                    }),
                ),
                sample(
                    point(1.0, 2.0, 3.0),
                    Err(FieldError::ObservationOnWireSegment),
                ),
                sample(
                    point(-1.0, -2.0, -3.0),
                    Err(FieldError::GeometryOutOfRange("polyline")),
                ),
                sample(
                    point(4.0, 5.0, 6.0),
                    Ok(MagneticField {
                        x: Teslas::ZERO,
                        y: Teslas::new(2.0e-6).unwrap(),
                        z: Teslas::ZERO,
                    }),
                ),
            ],
        )];
        let mut output = Vec::new();
        write_magnetic_field_frames_csv(&frames, &mut output).unwrap();
        let rows = csv_rows(std::str::from_utf8(&output).unwrap());

        assert_eq!(rows.len(), 5);
        assert_eq!(rows[1][2], "0");
        assert_eq!(rows[1][9], "ok");
        assert_eq!(rows[2][2], "1");
        assert_eq!(rows[2][3..6], ["1", "2", "3"]);
        assert_eq!(rows[2][6..9], ["", "", ""]);
        assert_eq!(rows[2][9..], ["error", "observation_on_wire_segment"]);
        assert_eq!(rows[3][2], "2");
        assert_eq!(rows[3][9..], ["error", "geometry_out_of_range"]);
        assert_eq!(rows[4][2], "3");
        assert_eq!(rows[4][9], "ok");
    }

    #[test]
    fn empty_input_and_empty_observation_frames_have_explicit_csv_shapes() {
        let mut output = Vec::new();
        write_magnetic_field_frames_csv(&[], &mut output).unwrap();
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "frame_index,time_s,observation_index,x_m,y_m,z_m,b_x_t,b_y_t,b_z_t,status,error_code\n"
        );

        let mut output = Vec::new();
        write_magnetic_field_frames_csv(&[frame(3.5, Vec::new())], &mut output).unwrap();
        let rows = csv_rows(std::str::from_utf8(&output).unwrap());
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[1],
            ["0", "3.5", "", "", "", "", "", "", "", "empty_frame", ""]
        );

        let mut output = Vec::new();
        write_magnetic_field_frames_csv(
            &[frame(0.0, Vec::new()), frame(1.0, Vec::new())],
            &mut output,
        )
        .unwrap();
        let rows = csv_rows(std::str::from_utf8(&output).unwrap());
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1][0..2], ["0", "0"]);
        assert_eq!(rows[2][0..2], ["1", "1"]);
    }

    #[test]
    fn writer_propagates_io_errors() {
        struct FailingWriter;

        impl Write for FailingWriter {
            fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("deliberate write failure"))
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        assert!(write_magnetic_field_frames_csv(&[], FailingWriter).is_err());
    }
}
