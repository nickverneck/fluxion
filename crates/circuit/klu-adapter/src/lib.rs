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

/// Numerical diagnostics calculated by KLU from one successful LU
/// factorization.
#[cfg(feature = "klu")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KluDiagnostics {
    /// Hager/Higham-Tisseur estimate of the matrix 1-norm condition number.
    /// This is an estimate, not an exact condition number or a formal bound.
    pub condition_number_1_norm_estimate: f64,
    /// KLU `klu_rcond`: `min(abs(diag(U))) / max(abs(diag(U)))`.
    /// This diagonal ratio is a cheap proxy, not a norm-based condition
    /// estimate and not the reciprocal of `condition_number_1_norm_estimate`.
    /// It reflects KLU's scaling and pivoting choices for this factorization.
    pub reciprocal_u_diagonal_ratio_rcond: f64,
    /// KLU's minimum reciprocal pivot-growth value across diagonal blocks.
    /// It reflects the scaling, permutations, and pivoting used for this
    /// factorization; it is not a normwise backward-error bound.
    pub reciprocal_pivot_growth: f64,
}

/// KLU's location hint for the first zero diagonal pivot found in `U`.
///
/// This is not a numerical-rank estimate. The pivot position is zero-based in
/// KLU's internal factor ordering; `original_matrix_column` maps that pivot
/// back to the corresponding column of the input matrix.
#[cfg(feature = "klu")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KluSingularPivotHint {
    pub zero_u_pivot_position: usize,
    pub original_matrix_column: usize,
}

/// One KLU symbolic/numeric factorization. Methods are deliberately split so
/// benchmark callers can time analysis, factorization and solve separately.
#[cfg(feature = "klu")]
#[allow(unsafe_code)]
mod ffi_adapter {
    use super::{c_int, CscMatrix, KluDiagnostics, KluError, KluSingularPivotHint};
    use std::ptr;
    use std::time::{Duration, Instant};
    use suitesparse_sys as ffi;

    // suitesparse_sys does not expose KLU's status macros as Rust constants.
    // KLU 2.3.x defines KLU_SINGULAR as status 1 (klu.h).
    const KLU_SINGULAR_STATUS: c_int = 1;

    pub struct KluSession {
        dimension: c_int,
        common: ffi::klu_common,
        symbolic: *mut ffi::klu_symbolic,
        numeric: *mut ffi::klu_numeric,
        analyzed_column_pointers: Vec<c_int>,
        analyzed_row_indices: Vec<c_int>,
        factored_values: Vec<f64>,
        last_singular_pivot_hint: Option<KluSingularPivotHint>,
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
            // KLU computes `klu_symbolic.structural_rank` during analysis only
            // when BTF is enabled. Make that diagnostic contract explicit
            // instead of relying on a version-specific default.
            common.btf = 1;
            Ok(Self {
                dimension,
                common,
                symbolic: ptr::null_mut(),
                numeric: ptr::null_mut(),
                analyzed_column_pointers: Vec::new(),
                analyzed_row_indices: Vec::new(),
                factored_values: Vec::new(),
                last_singular_pivot_hint: None,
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

        /// Returns KLU's structural rank for the analyzed CSC pattern.
        ///
        /// This is an opt-in symbolic diagnostic. It is computed by KLU's BTF
        /// maximum-transversal analysis from the CSC pattern only; coefficient
        /// values do not determine it. Structural rank is an upper bound on
        /// numerical rank and does not detect value-dependent singularities.
        pub fn structural_rank(&self, matrix: &CscMatrix) -> Result<usize, KluError> {
            self.ensure_matrix(matrix)?;
            if self.symbolic.is_null() {
                return Err(KluError::new(
                    "KLU structural rank requires successful symbolic analysis",
                ));
            }
            if self.analyzed_column_pointers != matrix.column_pointers
                || self.analyzed_row_indices != matrix.row_indices
            {
                return Err(KluError::new(
                    "KLU structural-rank CSC pattern differs from symbolic analysis",
                ));
            }

            // SAFETY: `symbolic` is a live `klu_symbolic` returned by
            // `klu_analyze`; this adapter is built against the matching KLU
            // header through suitesparse_sys, and BTF was explicitly enabled
            // before analysis so this field is defined.
            let structural_rank = unsafe { (*self.symbolic).structural_rank };
            if structural_rank < 0 || structural_rank > self.dimension {
                return Err(KluError::new(format!(
                    "KLU returned invalid or unavailable structural rank {structural_rank} for order {}",
                    self.dimension
                )));
            }
            Ok(structural_rank as usize)
        }

        /// Returns KLU's first-zero-U-pivot location hint from the most recent
        /// factor/refactor attempt that reported `KLU_SINGULAR`.
        ///
        /// KLU documents its `numerical_rank` field as the position of the
        /// first zero pivot, not a true rank estimate. This method therefore
        /// reports a pivot location, not a matrix rank. A new factor/refactor
        /// attempt clears the prior hint, including attempts rejected before
        /// entering KLU. The hint does not make singular factors usable.
        pub fn singular_pivot_hint(&self) -> Option<KluSingularPivotHint> {
            self.last_singular_pivot_hint
        }

        fn capture_singular_pivot_hint(&self) -> Option<KluSingularPivotHint> {
            if self.common.status != KLU_SINGULAR_STATUS {
                return None;
            }
            let zero_u_pivot_position = usize::try_from(self.common.numerical_rank).ok()?;
            let original_matrix_column = usize::try_from(self.common.singular_col).ok()?;
            let dimension = self.dimension as usize;
            if zero_u_pivot_position >= dimension || original_matrix_column >= dimension {
                return None;
            }
            Some(KluSingularPivotHint {
                zero_u_pivot_position,
                original_matrix_column,
            })
        }

        pub fn factor(&mut self, matrix: &CscMatrix) -> Result<(), KluError> {
            self.factor_timed(matrix).map(|_| ())
        }

        pub fn factor_timed(&mut self, matrix: &CscMatrix) -> Result<Duration, KluError> {
            self.last_singular_pivot_hint = None;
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
                self.last_singular_pivot_hint = self.capture_singular_pivot_hint();
                return Err(KluError::new(format!(
                    "klu_factor failed with status {}",
                    self.common.status
                )));
            }
            self.factored_values.clone_from(&matrix.values);
            Ok(elapsed)
        }

        /// Reuses KLU's existing numeric pivot order for a changed matrix with
        /// exactly the analyzed CSC pattern. KLU warns that this can be
        /// numerically unstable; callers must check independent equation error
        /// and factorization diagnostics after each successful refactor.
        pub fn refactor(&mut self, matrix: &CscMatrix) -> Result<(), KluError> {
            self.refactor_timed(matrix).map(|_| ())
        }

        pub fn refactor_timed(&mut self, matrix: &CscMatrix) -> Result<Duration, KluError> {
            self.last_singular_pivot_hint = None;
            self.ensure_matrix(matrix)?;
            if self.symbolic.is_null() || self.numeric.is_null() {
                return Err(KluError::new(
                    "KLU refactor requires successful symbolic analysis and numeric factorization",
                ));
            }
            if self.analyzed_column_pointers != matrix.column_pointers
                || self.analyzed_row_indices != matrix.row_indices
            {
                return Err(KluError::new(
                    "KLU refactor CSC pattern differs from symbolic analysis",
                ));
            }

            // KLU's C ABI takes mutable Ax even though the CSC coefficients are
            // input data. Keep the caller's matrix immutable and owned.
            let mut column_pointers = matrix.column_pointers.clone();
            let mut row_indices = matrix.row_indices.clone();
            let mut values = matrix.values.clone();
            let start = Instant::now();
            // SAFETY: the CSC pattern matches the live Symbolic object, Numeric
            // was created for this Symbolic, and all three mutable CSC arrays
            // are private copies. Common was initialized by `klu_defaults`.
            let succeeded = unsafe {
                ffi::klu_refactor(
                    column_pointers.as_mut_ptr(),
                    row_indices.as_mut_ptr(),
                    values.as_mut_ptr(),
                    self.symbolic,
                    self.numeric,
                    &mut self.common,
                )
            };
            let elapsed = start.elapsed();
            if succeeded != 1 || self.common.status != 0 {
                let status = self.common.status;
                self.last_singular_pivot_hint = self.capture_singular_pivot_hint();
                // With halt_if_singular enabled, KLU documents Numeric as only
                // partially defined after a failed refactor. Free it so solve
                // cannot reuse stale or damaged factors. The caller can retry
                // with a fresh session/factorization.
                self.discard_numeric();
                return Err(KluError::new(format!(
                    "klu_refactor failed with return {succeeded} and status {status}"
                )));
            }

            // KLU's refactor implementation does not check zero pivots in its
            // singleton BTF path. Verify the U-diagonal ratio before exposing
            // these factors as usable. A zero ratio means at least one U
            // diagonal is zero; this is a conservative singularity check, not
            // formal rank detection or a conditioning threshold. If the ratio
            // underflows to zero for a nonsingular matrix, the guard also
            // rejects it; arbitrarily small positive ratios remain accepted.
            let rcond_returned =
                unsafe { ffi::klu_rcond(self.symbolic, self.numeric, &mut self.common) };
            let rcond = self.common.rcond;
            if rcond_returned != 1 || self.common.status != 0 || !rcond.is_finite() || rcond <= 0.0
            {
                let status = self.common.status;
                self.discard_numeric();
                return Err(KluError::new(format!(
                    "klu_refactor produced invalid U-diagonal ratio (return {rcond_returned}, status {status}, rcond {rcond})"
                )));
            }
            self.factored_values.clone_from(&matrix.values);
            Ok(elapsed)
        }

        fn discard_numeric(&mut self) {
            // SAFETY: `numeric` is either a live object owned by this session
            // or the partially defined object returned by a failed refactor;
            // KLU's free routine accepts and nulls that pointer.
            unsafe {
                ffi::klu_free_numeric(&mut self.numeric, &mut self.common);
            }
            self.factored_values.clear();
        }

        /// Computes KLU's post-factorization diagnostics for the exact matrix
        /// values and CSC pattern used to create these numeric factors.
        ///
        /// The 1-norm condition number is estimated by KLU using Hager's method
        /// with the Higham-Tisseur extension. `klu_rcond` is reported by its
        /// actual meaning: the minimum-to-maximum absolute diagonal ratio of
        /// U. Reciprocal pivot growth is KLU's pivot-growth diagnostic; a small
        /// value can indicate an inaccurate factorization. The latter two
        /// diagnostics reflect KLU's scaling, permutations, and pivoting
        /// choices for this factorization. These results do not perform formal
        /// rank detection and are not mathematical bounds.
        pub fn diagnostics(&mut self, matrix: &CscMatrix) -> Result<KluDiagnostics, KluError> {
            self.ensure_matrix(matrix)?;
            if self.symbolic.is_null() || self.numeric.is_null() {
                return Err(KluError::new(
                    "KLU diagnostics require successful numeric factorization",
                ));
            }
            self.ensure_factored_matrix(matrix)?;

            // The generated C ABI uses mutable pointers even though KLU's
            // diagnostics document these arrays as input-only. Give FFI private
            // copies so the ABI cannot alias shared Rust matrix data.
            let mut condest_column_pointers = matrix.column_pointers.clone();
            let mut condest_values = matrix.values.clone();
            // SAFETY: these owned arrays use KLU's checked 32-bit/f64 ABI, and
            // symbolic, numeric, and common are live objects from this session.
            let condition_returned = unsafe {
                ffi::klu_condest(
                    condest_column_pointers.as_mut_ptr(),
                    condest_values.as_mut_ptr(),
                    self.symbolic,
                    self.numeric,
                    &mut self.common,
                )
            };
            ensure_klu_success("klu_condest", condition_returned, self.common.status)?;
            let condition_number_1_norm_estimate = self.common.condest;

            // SAFETY: symbolic and numeric are live KLU objects from the same
            // analyzed and factored matrix and `common` remains initialized.
            let rcond_returned =
                unsafe { ffi::klu_rcond(self.symbolic, self.numeric, &mut self.common) };
            ensure_klu_success("klu_rcond", rcond_returned, self.common.status)?;
            let reciprocal_u_diagonal_ratio_rcond = self.common.rcond;

            // KLU's C ABI likewise exposes mutable arrays for reciprocal pivot
            // growth, so pass fresh owned copies matching the factored matrix.
            let mut growth_column_pointers = matrix.column_pointers.clone();
            let mut growth_row_indices = matrix.row_indices.clone();
            let mut growth_values = matrix.values.clone();
            // SAFETY: the copies use KLU's checked 32-bit/f64 ABI, and
            // `ensure_factored_matrix` verifies they match the factor inputs.
            let growth_returned = unsafe {
                ffi::klu_rgrowth(
                    growth_column_pointers.as_mut_ptr(),
                    growth_row_indices.as_mut_ptr(),
                    growth_values.as_mut_ptr(),
                    self.symbolic,
                    self.numeric,
                    &mut self.common,
                )
            };
            ensure_klu_success("klu_rgrowth", growth_returned, self.common.status)?;
            let reciprocal_pivot_growth = self.common.rgrowth;

            let diagnostics = KluDiagnostics {
                condition_number_1_norm_estimate,
                reciprocal_u_diagonal_ratio_rcond,
                reciprocal_pivot_growth,
            };
            if [
                diagnostics.condition_number_1_norm_estimate,
                diagnostics.reciprocal_u_diagonal_ratio_rcond,
                diagnostics.reciprocal_pivot_growth,
            ]
            .iter()
            .any(|value| !value.is_finite())
            {
                return Err(KluError::new("KLU returned a non-finite diagnostic value"));
            }
            Ok(diagnostics)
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

        fn ensure_factored_matrix(&self, matrix: &CscMatrix) -> Result<(), KluError> {
            if self.analyzed_column_pointers != matrix.column_pointers
                || self.analyzed_row_indices != matrix.row_indices
            {
                return Err(KluError::new(
                    "KLU diagnostics CSC pattern differs from numeric factorization",
                ));
            }
            if self.factored_values != matrix.values {
                return Err(KluError::new(
                    "KLU diagnostics coefficients differ from numeric factorization",
                ));
            }
            Ok(())
        }
    }

    fn ensure_klu_success(operation: &str, returned: c_int, status: c_int) -> Result<(), KluError> {
        if returned != 1 || status != 0 {
            return Err(KluError::new(format!(
                "{operation} failed with return {returned} and status {status}"
            )));
        }
        Ok(())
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

    #[cfg(test)]
    mod status_tests {
        use super::ensure_klu_success;

        #[test]
        fn checks_both_klu_return_value_and_common_status() {
            assert!(ensure_klu_success("diagnostic", 1, 0).is_ok());
            let failed_return = ensure_klu_success("diagnostic", 0, 0).unwrap_err();
            assert!(failed_return.to_string().contains("return 0 and status 0"));
            let failed_status = ensure_klu_success("diagnostic", 1, -3).unwrap_err();
            assert!(failed_status.to_string().contains("return 1 and status -3"));
        }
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
    fn reports_full_structural_rank_from_analyzed_pattern() {
        // A diagonal 2x2 CSC pattern has an independent nonzero position in
        // each row and column, so its maximum transversal has size 2. This
        // tolerance-free integer result comes directly from KLU's symbolic
        // BTF analysis; no numeric factorization is needed.
        let matrix = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[2.0, 4.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&matrix).unwrap();

        assert_eq!(session.structural_rank(&matrix).unwrap(), 2);
    }

    #[test]
    fn reports_structural_deficiency_from_missing_pattern_matching() {
        // Both columns contain an entry only in row 0. The maximum transversal
        // can therefore match one row/column pair, independent of the values.
        // This is a structural-pattern reference result, not a floating-point
        // rank estimate.
        let matrix = CscMatrix::new(2, &[0, 1, 2], &[0, 0], &[1.0, 1.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&matrix).unwrap();

        assert_eq!(session.structural_rank(&matrix).unwrap(), 1);
    }

    #[test]
    fn reports_first_zero_pivot_for_value_singularity_with_full_pattern() {
        // The diagonal CSC pattern has structural rank 2, but the explicit
        // zero coefficient makes the numeric matrix rank-deficient. KLU's
        // first zero U pivot is at zero-based position 1 and maps to original
        // column 1. This checks a pivot-location hint, not a rank estimate.
        let singular = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[1.0, 0.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&singular).unwrap();
        assert_eq!(session.structural_rank(&singular).unwrap(), 2);
        assert!(session.factor(&singular).is_err());

        assert_eq!(
            session.singular_pivot_hint(),
            Some(super::KluSingularPivotHint {
                zero_u_pivot_position: 1,
                original_matrix_column: 1,
            })
        );
        assert!(session.solve(&[1.0, 1.0]).is_err());
    }

    #[test]
    fn reports_zero_pivot_hint_for_structurally_deficient_pattern() {
        // Both columns contain a position only in row 0, so the exact maximum
        // transversal size is 1. Numeric factorization still fails and KLU
        // reports the first zero pivot; only bounds are asserted because the
        // chosen unmatched original column depends on KLU's internal ordering.
        let singular = CscMatrix::new(2, &[0, 1, 2], &[0, 0], &[1.0, 1.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&singular).unwrap();
        assert_eq!(session.structural_rank(&singular).unwrap(), 1);
        assert!(session.factor(&singular).is_err());

        let hint = session.singular_pivot_hint().unwrap();
        assert!(hint.zero_u_pivot_position < singular.dimension());
        assert!(hint.original_matrix_column < singular.dimension());
        assert!(session.solve(&[1.0, 1.0]).is_err());
    }

    #[test]
    fn singular_pivot_hint_is_cleared_by_non_singular_or_rejected_attempts() {
        let singular = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[1.0, 0.0]).unwrap();
        let nonsingular = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[1.0, 2.0]).unwrap();
        let changed_pattern = CscMatrix::new(2, &[0, 2, 3], &[0, 1, 1], &[1.0, 1.0, 2.0]).unwrap();

        let mut session = KluSession::new(2).unwrap();
        session.analyze(&singular).unwrap();
        assert!(session.factor(&singular).is_err());
        assert!(session.singular_pivot_hint().is_some());

        assert!(session.factor(&changed_pattern).is_err());
        assert_eq!(session.singular_pivot_hint(), None);

        session.factor(&nonsingular).unwrap();
        assert_eq!(session.singular_pivot_hint(), None);
    }

    #[test]
    fn structural_rank_is_independent_of_coefficient_values() {
        let analyzed = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[2.0, 4.0]).unwrap();
        // The same stored diagonal positions with zero coefficients have a
        // different numerical matrix but the same CSC sparsity pattern.
        let zero_coefficients = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[0.0, 0.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&analyzed).unwrap();

        assert_eq!(session.structural_rank(&zero_coefficients).unwrap(), 2);
    }

    #[test]
    fn structural_rank_requires_analysis_and_the_same_csc_pattern() {
        let matrix = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[2.0, 4.0]).unwrap();
        let changed_pattern = CscMatrix::new(2, &[0, 2, 3], &[0, 1, 1], &[2.0, 1.0, 4.0]).unwrap();

        let mut session = KluSession::new(2).unwrap();
        assert!(session.structural_rank(&matrix).is_err());
        session.analyze(&matrix).unwrap();
        assert!(session.structural_rank(&changed_pattern).is_err());
    }

    #[test]
    fn reports_two_by_two_analytical_diagnostics() {
        // For A = diag(2, 4), ||A||_1 = 4 and ||A^-1||_1 = 1/2,
        // so cond_1(A) = 2. KLU's default row scaling makes the U diagonal
        // (1, 1), giving its min/max diagonal ratio 1; diagonal factorization
        // has reciprocal pivot growth 1. The exact values avoid permutation
        // ambiguity; 1e-12 allows f64 roundoff and estimator operations.
        let matrix = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[2.0, 4.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&matrix).unwrap();
        session.factor(&matrix).unwrap();

        let diagnostics = session.diagnostics(&matrix).unwrap();
        assert!((diagnostics.condition_number_1_norm_estimate - 2.0).abs() < 1.0e-12);
        assert!((diagnostics.reciprocal_u_diagonal_ratio_rcond - 1.0).abs() < 1.0e-12);
        assert!((diagnostics.reciprocal_pivot_growth - 1.0).abs() < 1.0e-12);
    }

    #[test]
    fn estimates_nondiagonal_condition_and_preserves_inputs_repeatably() {
        // A = [[1, 1], [1, 2]] has ||A||_1 = 3 and
        // A^-1 = [[2, -1], [-1, 1]], with ||A^-1||_1 = 3, so cond_1(A) = 9.
        // Tolerance 1e-12 allows f64 roundoff in KLU's estimator operations.
        let matrix = CscMatrix::new(2, &[0, 2, 4], &[0, 1, 0, 1], &[1.0, 1.0, 1.0, 2.0]).unwrap();
        let original = matrix.clone();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&matrix).unwrap();
        session.factor(&matrix).unwrap();

        let first = session.diagnostics(&matrix).unwrap();
        let second = session.diagnostics(&matrix).unwrap();
        assert!((first.condition_number_1_norm_estimate - 9.0).abs() < 1.0e-12);
        assert_eq!(first, second);
        assert_eq!(matrix.dimension, original.dimension);
        assert_eq!(matrix.column_pointers, original.column_pointers);
        assert_eq!(matrix.row_indices, original.row_indices);
        assert_eq!(matrix.values, original.values);
    }

    #[test]
    fn diagnostics_require_successful_factorization_and_matching_matrix() {
        let matrix = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[2.0, 4.0]).unwrap();
        let changed_values = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[2.0, 5.0]).unwrap();
        let changed_pattern = CscMatrix::new(2, &[0, 2, 3], &[0, 1, 1], &[2.0, 1.0, 4.0]).unwrap();
        let other_dimension = CscMatrix::new(1, &[0, 1], &[0], &[1.0]).unwrap();

        let mut analyzed_only = KluSession::new(2).unwrap();
        analyzed_only.analyze(&matrix).unwrap();
        assert!(analyzed_only.diagnostics(&matrix).is_err());

        let mut factored = KluSession::new(2).unwrap();
        factored.analyze(&matrix).unwrap();
        factored.factor(&matrix).unwrap();
        assert!(factored.diagnostics(&changed_values).is_err());
        assert!(factored.diagnostics(&changed_pattern).is_err());
        assert!(factored.diagnostics(&other_dimension).is_err());
    }

    #[test]
    fn same_pattern_refactor_solves_changed_coefficients_and_preserves_inputs() {
        // A0 = [[2, -1], [-1, 2]], A0*[1,1] = [1,1]. Change only A00
        // while preserving the full CSC pattern. For A1 = [[3,-1],[-1,2]],
        // the independent exact state [2,-1] gives b=[7,-4].
        let initial =
            CscMatrix::new(2, &[0, 2, 4], &[0, 1, 0, 1], &[2.0, -1.0, -1.0, 2.0]).unwrap();
        let changed =
            CscMatrix::new(2, &[0, 2, 4], &[0, 1, 0, 1], &[3.0, -1.0, -1.0, 2.0]).unwrap();
        let original_values = changed.values.clone();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&initial).unwrap();
        session.factor(&initial).unwrap();
        session.refactor(&changed).unwrap();

        assert_eq!(changed.values, original_values);
        let diagnostics = session.diagnostics(&changed).unwrap();
        assert!(diagnostics.condition_number_1_norm_estimate.is_finite());
        let solution = session.solve(&[7.0, -4.0]).unwrap();
        // Exact solution is [2 V, -1 V]; allow a few f64 rounding units.
        assert!((solution[0] - 2.0).abs() <= 1.0e-14);
        assert!((solution[1] + 1.0).abs() <= 1.0e-14);
    }

    #[test]
    fn refactor_rejects_missing_factors_or_changed_csc_pattern() {
        let initial =
            CscMatrix::new(2, &[0, 2, 4], &[0, 1, 0, 1], &[2.0, -1.0, -1.0, 2.0]).unwrap();
        let changed_values =
            CscMatrix::new(2, &[0, 2, 4], &[0, 1, 0, 1], &[3.0, -1.0, -1.0, 2.0]).unwrap();
        let changed_pattern = CscMatrix::new(2, &[0, 1, 3], &[0, 0, 1], &[2.0, -1.0, 2.0]).unwrap();

        let mut analyzed_only = KluSession::new(2).unwrap();
        analyzed_only.analyze(&initial).unwrap();
        assert!(analyzed_only.refactor(&changed_values).is_err());

        let mut factored = KluSession::new(2).unwrap();
        factored.analyze(&initial).unwrap();
        factored.factor(&initial).unwrap();
        assert!(factored.refactor(&changed_pattern).is_err());
        // The rejected topology change does not invalidate the original factors.
        assert_eq!(factored.solve(&[1.0, 1.0]).unwrap(), [1.0, 1.0]);
    }

    #[test]
    fn failed_coupled_singular_refactor_discards_partially_defined_numeric_factors() {
        // KLU's default halt_if_singular leaves Numeric partially defined after
        // a failed refactor. Solve must reject those factors instead of reusing
        // the prior nonsingular result. The full pattern keeps both nodes in
        // one non-singleton block, exercising KLU's singular-refactor path.
        let initial =
            CscMatrix::new(2, &[0, 2, 4], &[0, 1, 0, 1], &[2.0, -1.0, -1.0, 2.0]).unwrap();
        let singular = CscMatrix::new(2, &[0, 2, 4], &[0, 1, 0, 1], &[1.0, 1.0, 1.0, 1.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&initial).unwrap();
        session.factor(&initial).unwrap();
        assert!(session.refactor(&singular).is_err());
        let hint = session.singular_pivot_hint().unwrap();
        assert!(hint.zero_u_pivot_position < singular.dimension());
        assert!(hint.original_matrix_column < singular.dimension());
        assert!(session.solve(&[1.0, 1.0]).is_err());
        assert!(session.diagnostics(&singular).is_err());
    }

    #[test]
    fn singleton_zero_pivot_refactor_is_rejected_by_rcond_guard() {
        // KLU's singleton BTF refactor path may report success for a zero
        // diagonal. The adapter must detect the zero U-diagonal ratio and
        // discard those unusable factors.
        let initial = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[1.0, 1.0]).unwrap();
        let singular = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[1.0, 0.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&initial).unwrap();
        session.factor(&initial).unwrap();
        assert!(session.refactor(&singular).is_err());
        assert!(session.solve(&[1.0, 1.0]).is_err());
        assert!(session.diagnostics(&singular).is_err());
    }

    #[test]
    fn diagnostics_reject_factorization_failure_status() {
        // A zero diagonal entry makes this matrix singular. KLU reports the
        // factorization failure; diagnostics must not use absent/invalid factors.
        let singular = CscMatrix::new(2, &[0, 1, 2], &[0, 1], &[1.0, 0.0]).unwrap();
        let mut session = KluSession::new(2).unwrap();
        session.analyze(&singular).unwrap();
        assert!(session.factor(&singular).is_err());
        assert!(session.diagnostics(&singular).is_err());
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
