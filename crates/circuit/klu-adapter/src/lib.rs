#![deny(unsafe_code, unsafe_op_in_unsafe_fn)]

#[cfg(feature = "klu")]
use std::error::Error;
#[cfg(feature = "klu")]
use std::ffi::c_int;
#[cfg(feature = "klu")]
use std::fmt;

#[cfg(feature = "klu")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KluError(String);

#[cfg(feature = "klu")]
impl KluError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

#[cfg(feature = "klu")]
impl fmt::Display for KluError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(feature = "klu")]
impl Error for KluError {}

/// Owned 32-bit-index CSC data after validation and checked conversion.
///
/// The source values are copied unchanged as f64. Columns must have strictly
/// increasing row indices and the matrix must be square.
#[cfg(feature = "klu")]
#[derive(Debug, Clone)]
pub struct CscMatrix {
    dimension: c_int,
    column_pointers: Vec<c_int>,
    row_indices: Vec<c_int>,
    values: Vec<f64>,
}

#[cfg(feature = "klu")]
impl CscMatrix {
    pub fn new(
        dimension: usize,
        column_pointers: &[usize],
        row_indices: &[usize],
        values: &[f64],
    ) -> Result<Self, KluError> {
        let dimension = c_int::try_from(dimension)
            .map_err(|_| KluError::new("KLU dimension exceeds signed 32-bit range"))?;
        if dimension <= 0 {
            return Err(KluError::new("KLU matrix order must be positive"));
        }
        if column_pointers.len() != dimension as usize + 1 {
            return Err(KluError::new("CSC column pointer length must be n + 1"));
        }
        if row_indices.len() != values.len() {
            return Err(KluError::new("CSC row and value arrays differ in length"));
        }
        if column_pointers.first() != Some(&0) {
            return Err(KluError::new("CSC first column pointer must be zero"));
        }
        if column_pointers.last().copied() != Some(row_indices.len()) {
            return Err(KluError::new("CSC final pointer must equal nnz"));
        }
        if column_pointers.windows(2).any(|pair| pair[0] > pair[1]) {
            return Err(KluError::new("CSC column pointers must be nondecreasing"));
        }
        if values.iter().any(|value| !value.is_finite()) {
            return Err(KluError::new("CSC coefficients must be finite"));
        }

        let mut checked_pointers = Vec::with_capacity(column_pointers.len());
        for &pointer in column_pointers {
            checked_pointers.push(
                c_int::try_from(pointer)
                    .map_err(|_| KluError::new("KLU nnz exceeds signed 32-bit range"))?,
            );
        }
        let mut checked_rows = Vec::with_capacity(row_indices.len());
        for &row in row_indices {
            if row >= dimension as usize {
                return Err(KluError::new("CSC row index is outside the matrix"));
            }
            checked_rows.push(
                c_int::try_from(row)
                    .map_err(|_| KluError::new("KLU row index exceeds signed 32-bit range"))?,
            );
        }
        for column in 0..dimension as usize {
            let start = column_pointers[column];
            let end = column_pointers[column + 1];
            if row_indices[start..end]
                .windows(2)
                .any(|pair| pair[0] >= pair[1])
            {
                return Err(KluError::new(
                    "CSC row indices must increase strictly within each column",
                ));
            }
        }

        Ok(Self {
            dimension,
            column_pointers: checked_pointers,
            row_indices: checked_rows,
            values: values.to_vec(),
        })
    }

    pub fn dimension(&self) -> usize {
        self.dimension as usize
    }
}

/// One KLU symbolic/numeric factorization. Methods are deliberately split so
/// benchmark callers can time analysis, factorization and solve separately.
#[cfg(feature = "klu")]
#[allow(unsafe_code)]
mod ffi_adapter {
    use super::{c_int, CscMatrix, KluError};
    use std::ptr;
    use std::time::{Duration, Instant};
    use suitesparse_sys as ffi;

    pub struct KluSession {
        dimension: c_int,
        common: ffi::klu_common,
        symbolic: *mut ffi::klu_symbolic,
        numeric: *mut ffi::klu_numeric,
        analyzed_column_pointers: Vec<c_int>,
        analyzed_row_indices: Vec<c_int>,
    }

    impl KluSession {
        pub fn new(dimension: usize) -> Result<Self, KluError> {
            let dimension = c_int::try_from(dimension)
                .map_err(|_| KluError::new("KLU dimension exceeds signed 32-bit range"))?;
            if dimension <= 0 {
                return Err(KluError::new("KLU matrix order must be positive"));
            }
            let mut common = ffi::klu_common::default();
            // SAFETY: `common` is a live, correctly generated KLU common struct;
            // klu_defaults initializes every field before any other KLU call.
            let initialized = unsafe { ffi::klu_defaults(&mut common) };
            if initialized != 1 {
                return Err(KluError::new(format!(
                    "klu_defaults returned {initialized}"
                )));
            }
            Ok(Self {
                dimension,
                common,
                symbolic: ptr::null_mut(),
                numeric: ptr::null_mut(),
                analyzed_column_pointers: Vec::new(),
                analyzed_row_indices: Vec::new(),
            })
        }

        pub fn analyze(&mut self, matrix: &CscMatrix) -> Result<(), KluError> {
            self.analyze_timed(matrix).map(|_| ())
        }

        pub fn analyze_timed(&mut self, matrix: &CscMatrix) -> Result<Duration, KluError> {
            self.ensure_matrix(matrix)?;
            if !self.symbolic.is_null() {
                return Err(KluError::new("KLU symbolic analysis already exists"));
            }
            // SAFETY: matrix CSC pointers remain alive for this call, the checked
            // arrays use KLU's 32-bit index ABI, and `common` was initialized.
            let start = Instant::now();
            self.symbolic = unsafe {
                ffi::klu_analyze(
                    self.dimension,
                    matrix.column_pointers.as_ptr(),
                    matrix.row_indices.as_ptr(),
                    &mut self.common,
                )
            };
            let elapsed = start.elapsed();
            if self.symbolic.is_null() || self.common.status != 0 {
                return Err(KluError::new(format!(
                    "klu_analyze failed with status {}",
                    self.common.status
                )));
            }
            self.analyzed_column_pointers = matrix.column_pointers.clone();
            self.analyzed_row_indices = matrix.row_indices.clone();
            Ok(elapsed)
        }

        pub fn factor(&mut self, matrix: &CscMatrix) -> Result<(), KluError> {
            self.factor_timed(matrix).map(|_| ())
        }

        pub fn factor_timed(&mut self, matrix: &CscMatrix) -> Result<Duration, KluError> {
            self.ensure_matrix(matrix)?;
            if self.symbolic.is_null() {
                return Err(KluError::new(
                    "KLU factorization requires symbolic analysis",
                ));
            }
            if !self.numeric.is_null() {
                return Err(KluError::new("KLU numeric factorization already exists"));
            }
            if self.analyzed_column_pointers != matrix.column_pointers
                || self.analyzed_row_indices != matrix.row_indices
            {
                return Err(KluError::new(
                    "KLU factorization CSC pattern differs from symbolic analysis",
                ));
            }
            // SAFETY: the CSC pattern matches the analyzed matrix and all input
            // arrays plus the initialized KLU objects remain alive for the call.
            let start = Instant::now();
            self.numeric = unsafe {
                ffi::klu_factor(
                    matrix.column_pointers.as_ptr(),
                    matrix.row_indices.as_ptr(),
                    matrix.values.as_ptr(),
                    self.symbolic,
                    &mut self.common,
                )
            };
            let elapsed = start.elapsed();
            if self.numeric.is_null() || self.common.status != 0 {
                return Err(KluError::new(format!(
                    "klu_factor failed with status {}",
                    self.common.status
                )));
            }
            Ok(elapsed)
        }

        pub fn solve(&mut self, rhs: &[f64]) -> Result<Vec<f64>, KluError> {
            let mut solution = rhs.to_vec();
            self.solve_in_place(&mut solution)?;
            Ok(solution)
        }

        pub fn solve_in_place(&mut self, solution: &mut [f64]) -> Result<(), KluError> {
            self.solve_in_place_timed(solution).map(|_| ())
        }

        pub fn solve_in_place_timed(&mut self, solution: &mut [f64]) -> Result<Duration, KluError> {
            if self.numeric.is_null() || self.symbolic.is_null() {
                return Err(KluError::new("KLU solve requires numeric factors"));
            }
            if solution.len() != self.dimension as usize {
                return Err(KluError::new("KLU RHS length does not match matrix order"));
            }
            if solution.iter().any(|value| !value.is_finite()) {
                return Err(KluError::new("KLU RHS must be finite"));
            }
            // SAFETY: factors are live for this session and the mutable RHS has
            // exactly n finite f64 entries; KLU overwrites it with the solution.
            let start = Instant::now();
            let succeeded = unsafe {
                ffi::klu_solve(
                    self.symbolic,
                    self.numeric,
                    self.dimension,
                    1,
                    solution.as_mut_ptr(),
                    &mut self.common,
                )
            };
            let elapsed = start.elapsed();
            if succeeded != 1 || self.common.status != 0 {
                return Err(KluError::new(format!(
                    "klu_solve failed with return {succeeded} and status {}",
                    self.common.status
                )));
            }
            if solution.iter().any(|value| !value.is_finite()) {
                return Err(KluError::new("KLU returned a non-finite solution"));
            }
            Ok(elapsed)
        }

        fn ensure_matrix(&self, matrix: &CscMatrix) -> Result<(), KluError> {
            if self.dimension != matrix.dimension {
                return Err(KluError::new("KLU session and matrix dimensions differ"));
            }
            Ok(())
        }
    }

    impl Drop for KluSession {
        fn drop(&mut self) {
            // SAFETY: these pointers are either null or owned KLU objects returned
            // by this session. Numeric must be released before its symbolic parent.
            unsafe {
                if !self.numeric.is_null() {
                    ffi::klu_free_numeric(&mut self.numeric, &mut self.common);
                }
                if !self.symbolic.is_null() {
                    ffi::klu_free_symbolic(&mut self.symbolic, &mut self.common);
                }
            }
        }
    }

    pub fn runtime_version() -> [i32; 3] {
        let mut version = [0_i32; 3];
        // SAFETY: KLU writes exactly three integers to this initialized array.
        unsafe { ffi::klu_version(version.as_mut_ptr()) };
        version
    }
}

#[cfg(feature = "klu")]
pub use ffi_adapter::{runtime_version, KluSession};

#[cfg(all(test, feature = "klu"))]
mod tests {
    use super::{runtime_version, CscMatrix, KluSession};

    #[test]
    fn validates_csc_and_solves_two_by_two_system() {
        // [2 -1; -1 2] * [1, 1] = [1, 1].
        let matrix = CscMatrix::new(2, &[0, 2, 4], &[0, 1, 0, 1], &[2.0, -1.0, -1.0, 2.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&matrix).unwrap();
        session.factor(&matrix).unwrap();
        let solution = session.solve(&[1.0, 1.0]).unwrap();
        assert!((solution[0] - 1.0).abs() < 1.0e-14);
        assert!((solution[1] - 1.0).abs() < 1.0e-14);
    }

    #[test]
    fn rejects_malformed_csc_before_ffi() {
        assert!(CscMatrix::new(0, &[0], &[], &[]).is_err());
        assert!(CscMatrix::new(2, &[0, 1], &[0], &[1.0]).is_err());
        assert!(CscMatrix::new(2, &[0, 2, 2], &[1, 0], &[1.0, 1.0]).is_err());
        assert!(CscMatrix::new(2, &[0, 1, 1], &[2], &[1.0]).is_err());
        assert!(CscMatrix::new(1, &[0, 1], &[0], &[f64::NAN]).is_err());
    }

    #[test]
    fn rejects_pattern_change_between_analysis_and_factorization() {
        let analyzed = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[2.0, 2.0]).unwrap();
        let changed = CscMatrix::new(2, &[0, 2, 3], &[0, 1, 1], &[2.0, -1.0, 2.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&analyzed).unwrap();
        assert!(session.factor(&changed).is_err());
    }

    #[test]
    fn runtime_version_is_well_formed() {
        assert!(runtime_version().iter().all(|part| *part >= 0));
    }
}
