//! Headless, SI-valued geometry primitives for ElectroCAD.
//!
//! Coordinates and measured lengths use [`Meters`] and `f64`. The crate only
//! provides points and finite straight-segment polylines. It does not define
//! project entities, conductor routes, materials, persistence, meshes, CAD
//! solids, or rendering. In particular, callers must not interpret these
//! primitives as a physical design until a project schema assigns them that
//! meaning.

use std::fmt;

use electrocad_units::{Meters, QuantityError};

pub mod winding;

/// A point in three-dimensional SI space.
///
/// Coordinates may be positive, negative, or zero. Each coordinate is a
/// finite [`Meters`] value; non-finite raw values are rejected by
/// [`Point3::from_meters`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point3 {
    x: Meters,
    y: Meters,
    z: Meters,
}

impl Point3 {
    /// Creates a point from already validated SI coordinates.
    pub const fn new(x: Meters, y: Meters, z: Meters) -> Self {
        Self { x, y, z }
    }

    /// Creates a point from raw SI coordinate values, rejecting NaN and
    /// infinities.
    pub fn from_meters(x: f64, y: f64, z: f64) -> Result<Self, GeometryError> {
        Ok(Self::new(
            Meters::new(x).map_err(GeometryError::InvalidCoordinate)?,
            Meters::new(y).map_err(GeometryError::InvalidCoordinate)?,
            Meters::new(z).map_err(GeometryError::InvalidCoordinate)?,
        ))
    }

    pub const fn x(self) -> Meters {
        self.x
    }

    pub const fn y(self) -> Meters {
        self.y
    }

    pub const fn z(self) -> Meters {
        self.z
    }

    /// Returns the straight-line distance to `other` in SI meters.
    ///
    /// The hypot chain avoids unnecessary intermediate overflow. A
    /// coordinate subtraction or resulting distance that cannot be
    /// represented by `f64` is reported rather than silently returning an
    /// infinite length.
    pub fn distance_to(self, other: Self) -> Result<Meters, GeometryError> {
        let dx = other.x.get() - self.x.get();
        let dy = other.y.get() - self.y.get();
        let dz = other.z.get() - self.z.get();
        let distance = dx.hypot(dy).hypot(dz);
        if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() || !distance.is_finite() {
            return Err(GeometryError::UnrepresentableDistance);
        }
        Meters::new(distance).map_err(|_| GeometryError::UnrepresentableDistance)
    }
}

/// An ordered chain of finite, straight segments in SI space.
///
/// Construction rejects empty/one-point paths, adjacent duplicate points,
/// unrepresentable segment distances, and an unrepresentable accumulated
/// length. Segment and total lengths are computed in `f64`; no curve fitting,
/// mesh generation, or physical conductor effects are implied.
#[derive(Clone, Debug, PartialEq)]
pub struct Polyline3 {
    points: Vec<Point3>,
    total_length: Meters,
}

impl Polyline3 {
    /// Creates a polyline and measures its straight segments.
    pub fn new(points: impl Into<Vec<Point3>>) -> Result<Self, GeometryError> {
        let points = points.into();
        if points.len() < 2 {
            return Err(GeometryError::TooFewPoints {
                actual: points.len(),
            });
        }

        let mut total_length_m = 0.0;
        for (segment_index, pair) in points.windows(2).enumerate() {
            let segment_length_m = pair[0].distance_to(pair[1])?.get();
            if segment_length_m == 0.0 {
                return Err(GeometryError::ZeroLengthSegment { segment_index });
            }

            total_length_m += segment_length_m;
            if !total_length_m.is_finite() {
                return Err(GeometryError::UnrepresentableTotalLength);
            }
        }

        let total_length =
            Meters::new(total_length_m).map_err(|_| GeometryError::UnrepresentableTotalLength)?;
        Ok(Self {
            points,
            total_length,
        })
    }

    /// Vertices in path order.
    pub fn points(&self) -> &[Point3] {
        &self.points
    }

    /// Number of straight segments (`points().len() - 1`).
    pub fn segment_count(&self) -> usize {
        self.points.len() - 1
    }

    /// Sum of the straight segment lengths in SI meters.
    pub const fn total_length(&self) -> Meters {
        self.total_length
    }

    /// Finds the closest point on this polyline to `query`.
    ///
    /// Every segment is considered in path order. If two or more segments
    /// produce exactly equal computed `f64` distances, the lowest zero-based
    /// segment index wins. The projection dot product and segment norm are
    /// accumulated exactly from the input binary64 coordinates, including
    /// endpoint-clamp comparisons. The public segment fraction is rounded to
    /// `f64`; projected coordinates are formed as exact rational numerators
    /// from the original coordinates and rounded only after cancellation is
    /// resolved. Thus the public fraction can round to 0, 0.5, or 1 while the
    /// nearest point still retains a representable offset from that fraction.
    /// Route station uses the scaled fraction and the polyline's `f64` segment
    /// lengths. A segment whose nearest-point distance is not
    /// representable is ignored when another segment has a representable
    /// candidate; an error is returned only when no segment has a
    /// representable candidate. The query and result are geometric points in
    /// SI space; this does not imply a physical surface, clearance, contact,
    /// or connectivity.
    pub fn nearest_point(&self, query: Point3) -> Result<NearestPointOnPolyline3, GeometryError> {
        let mut best: Option<NearestPointOnPolyline3> = None;
        let mut station_before_segment = 0.0;

        for (segment_index, pair) in self.points.windows(2).enumerate() {
            let start = pair[0];
            let end = pair[1];
            let segment_length = start.distance_to(end)?.get();
            let (numerator, denominator) = projection_equations(query, start, end);
            let scaled_fraction = projection_fraction(&numerator, &denominator);
            let fraction = public_fraction(&numerator, &denominator);
            let Ok((nearest, distance)) =
                projected_point_and_distance(query, start, end, &numerator, &denominator)
            else {
                // An unrepresentable candidate cannot be closer than a
                // candidate whose finite distance is at most f64::MAX. Keep
                // searching so an earlier extreme segment cannot hide a
                // later usable segment.
                station_before_segment += segment_length;
                continue;
            };
            let station_m = (station_before_segment + scaled_fraction.multiply_f64(segment_length))
                .min(self.total_length.get());
            let Ok(station) = Meters::new(station_m) else {
                station_before_segment += segment_length;
                continue;
            };
            let candidate = NearestPointOnPolyline3 {
                point: nearest,
                distance,
                segment_index,
                fraction,
                station,
            };

            if best.is_none_or(|current| candidate.distance.get() < current.distance.get()) {
                best = Some(candidate);
            }
            station_before_segment += segment_length;
        }

        best.ok_or(GeometryError::UnrepresentableDistance)
    }
}

/// A closest-point result on a [`Polyline3`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearestPointOnPolyline3 {
    point: Point3,
    distance: Meters,
    segment_index: usize,
    fraction: f64,
    station: Meters,
}

impl NearestPointOnPolyline3 {
    /// Nearest point on the selected straight segment, in SI coordinates.
    pub const fn point(self) -> Point3 {
        self.point
    }

    /// Euclidean query-to-centerline distance in SI meters.
    pub const fn distance(self) -> Meters {
        self.distance
    }

    /// Zero-based segment index in the polyline's saved vertex order.
    pub const fn segment_index(self) -> usize {
        self.segment_index
    }

    /// Projection fraction along the selected segment, in the closed interval
    /// `[0, 1]`. This public `f64` can round to an endpoint or to 0.5 while
    /// the returned nearest point retains a smaller representable offset.
    pub const fn fraction(self) -> f64 {
        self.fraction
    }

    /// Distance along the polyline from its first vertex to the nearest point.
    pub const fn station(self) -> Meters {
        self.station
    }
}

// A finite value represented as `mantissa * 2^exponent`, where a nonzero
// mantissa has magnitude in [0.5, 1). This is used only after the projection
// dot and segment norm have been accumulated exactly, so converting their
// ratio cannot overflow or lose a cancellation sign.
#[derive(Clone, Copy)]
struct Scaled {
    mantissa: f64,
    exponent: i32,
}

impl Scaled {
    const ZERO: Self = Self {
        mantissa: 0.0,
        exponent: 0,
    };

    const ONE: Self = Self {
        mantissa: 0.5,
        exponent: 1,
    };

    fn ratio(self, other: Self) -> Self {
        let exponent = self.exponent - other.exponent;
        let significand = self.mantissa / other.mantissa;
        let mut ratio = if significand >= 1.0 {
            Self {
                mantissa: significand * 0.5,
                exponent: exponent + 1,
            }
        } else {
            Self {
                mantissa: significand,
                exponent,
            }
        };
        if ratio.mantissa >= 1.0 {
            ratio.mantissa *= 0.5;
            ratio.exponent += 1;
        }
        ratio
    }

    fn unit_ratio(self, other: Self) -> Self {
        let ratio = self.ratio(other);
        // The exact numerator is smaller than the denominator for an
        // interior projection, but rounding the two normalized magnitudes
        // before division can put their ratio a fraction of an ulp above 1.
        if ratio.exponent > 1 || (ratio.exponent == 1 && ratio.mantissa >= 0.5) {
            Self::ONE
        } else {
            ratio
        }
    }

    fn to_f64(self) -> f64 {
        if self.mantissa == 0.0 || self.exponent < -1074 {
            return 0.0;
        }

        if self.exponent < -1021 {
            // Multiplication by the minimum subnormal performs the final
            // round-to-nearest, ties-to-even operation. At exponent -1074,
            // mantissa 0.5 is exactly the half-way value and rounds to zero.
            (self.mantissa * 2.0_f64.powi(self.exponent + 1074)) * f64::from_bits(1)
        } else if self.exponent <= 1024 {
            // The mantissa is normalized to [0.5, 1), whose unbiased
            // exponent is -1. Adjust its exponent bits directly so scaling
            // near f64::MAX is exact and cannot double-round through an
            // intermediate 2^1024.
            let unbiased_exponent = self.exponent - 1;
            let exponent_bits = (unbiased_exponent + 1023) as u64;
            let fraction_bits = self.mantissa.to_bits() & ((1_u64 << 52) - 1);
            f64::from_bits((exponent_bits << 52) | fraction_bits)
        } else {
            f64::INFINITY
        }
    }

    fn multiply_f64(self, value: f64) -> f64 {
        if self.mantissa == 0.0 || value == 0.0 {
            return 0.0;
        }

        let (negative, significand, value_exponent) = exact_f64_parts(value);
        let highest_bit = u64::BITS as i32 - 1 - significand.leading_zeros() as i32;
        let value_mantissa = significand as f64 / (1_u64 << (highest_bit + 1)) as f64;
        let mut product_mantissa = self.mantissa * value_mantissa;
        let mut product_exponent = self.exponent + value_exponent + highest_bit + 1;
        if product_mantissa < 0.5 {
            product_mantissa *= 2.0;
            product_exponent -= 1;
        } else if product_mantissa >= 1.0 {
            product_mantissa *= 0.5;
            product_exponent += 1;
        }
        let product = Self {
            mantissa: product_mantissa,
            exponent: product_exponent,
        }
        .to_f64();
        if negative {
            -product
        } else {
            product
        }
    }
}

// The exact products used by `(query - start) · (end - start)` and
// `|end - start|²` have binary exponents from -2148 (two minimum subnormals)
// through a highest set bit at exponent 2047 (two maximum finite f64 values).
// The three-axis expansions have no more than twelve maximum-magnitude
// products in either sign, so their summed high bit is at most exponent 2051.
// The 66 u64 limbs span weights 2^-2148 through 2^2075, including this range
// and carry. Keeping positive and negative terms separate makes cancellation
// exact before the final ratio is rounded to f64. This fixed accumulator is
// deliberately scoped to these three-dimensional projection expressions.
const EXACT_PRODUCT_BASE_EXPONENT: i32 = -2148;
const EXACT_ACCUMULATOR_LIMBS: usize = 66;
// A projected coordinate numerator contains one more finite binary64 factor
// than the dot/norm sums. Its 33 signed triple-product terms have lowest bit
// exponent -3222 and highest set bit at most 3077 after coefficients and carry.
// The 100 limbs span weights 2^-3222 through 2^3177.
const EXACT_TRIPLE_PRODUCT_BASE_EXPONENT: i32 = -3222;
const EXACT_TRIPLE_ACCUMULATOR_LIMBS: usize = 100;
const EXACT_RATIO_LIMBS: usize = EXACT_TRIPLE_ACCUMULATOR_LIMBS;

#[derive(Clone)]
struct ExactSum {
    positive: [u64; EXACT_ACCUMULATOR_LIMBS],
    negative: [u64; EXACT_ACCUMULATOR_LIMBS],
}

impl ExactSum {
    fn new() -> Self {
        Self {
            positive: [0; EXACT_ACCUMULATOR_LIMBS],
            negative: [0; EXACT_ACCUMULATOR_LIMBS],
        }
    }

    fn add_product(&mut self, lhs: f64, rhs: f64, negate: bool, doubled: bool) {
        let (lhs_negative, lhs_significand, lhs_exponent) = exact_f64_parts(lhs);
        let (rhs_negative, rhs_significand, rhs_exponent) = exact_f64_parts(rhs);
        if lhs_significand == 0 || rhs_significand == 0 {
            return;
        }

        let negative = lhs_negative ^ rhs_negative ^ negate;
        let mut significand = u128::from(lhs_significand) * u128::from(rhs_significand);
        if doubled {
            significand <<= 1;
        }
        let exponent = lhs_exponent + rhs_exponent;
        let bit_offset = usize::try_from(exponent - EXACT_PRODUCT_BASE_EXPONENT)
            .expect("finite f64 product exponent is within accumulator range");
        let accumulator = if negative {
            &mut self.negative
        } else {
            &mut self.positive
        };
        add_shifted_u128(accumulator, significand, bit_offset);
    }

    fn sign_and_magnitude(&self) -> (std::cmp::Ordering, [u64; EXACT_ACCUMULATOR_LIMBS]) {
        match compare_limbs(&self.positive, &self.negative) {
            std::cmp::Ordering::Equal => (std::cmp::Ordering::Equal, [0; EXACT_ACCUMULATOR_LIMBS]),
            std::cmp::Ordering::Greater => (
                std::cmp::Ordering::Greater,
                subtract_limbs(&self.positive, &self.negative),
            ),
            std::cmp::Ordering::Less => (
                std::cmp::Ordering::Less,
                subtract_limbs(&self.negative, &self.positive),
            ),
        }
    }

    fn nonnegative_cmp(&self, other: &Self) -> std::cmp::Ordering {
        let (self_sign, self_magnitude) = self.sign_and_magnitude();
        let (other_sign, other_magnitude) = other.sign_and_magnitude();
        debug_assert_ne!(self_sign, std::cmp::Ordering::Less);
        debug_assert_ne!(other_sign, std::cmp::Ordering::Less);
        compare_limbs(&self_magnitude, &other_magnitude)
    }

    fn positive_scaled(&self) -> Scaled {
        let (sign, magnitude) = self.sign_and_magnitude();
        debug_assert_ne!(sign, std::cmp::Ordering::Less);
        debug_assert_ne!(sign, std::cmp::Ordering::Equal);
        scaled_magnitude(&magnitude, EXACT_PRODUCT_BASE_EXPONENT)
    }
}

#[derive(Clone)]
struct ExactTripleSum {
    positive: [u64; EXACT_TRIPLE_ACCUMULATOR_LIMBS],
    negative: [u64; EXACT_TRIPLE_ACCUMULATOR_LIMBS],
}

impl ExactTripleSum {
    fn new() -> Self {
        Self {
            positive: [0; EXACT_TRIPLE_ACCUMULATOR_LIMBS],
            negative: [0; EXACT_TRIPLE_ACCUMULATOR_LIMBS],
        }
    }

    fn add_product3(&mut self, first: f64, second: f64, third: f64, negate: bool, doubled: bool) {
        let (first_negative, first_significand, first_exponent) = exact_f64_parts(first);
        let (second_negative, second_significand, second_exponent) = exact_f64_parts(second);
        let (third_negative, third_significand, third_exponent) = exact_f64_parts(third);
        if first_significand == 0 || second_significand == 0 || third_significand == 0 {
            return;
        }

        let negative = first_negative ^ second_negative ^ third_negative ^ negate;
        let first_two = u128::from(first_significand) * u128::from(second_significand);
        let low_product = u128::from(first_two as u64) * u128::from(third_significand);
        let high_product = (first_two >> u64::BITS) * u128::from(third_significand);
        let middle = (low_product >> u64::BITS) + u128::from(high_product as u64);
        let mut words = [
            low_product as u64,
            middle as u64,
            (high_product >> u64::BITS) as u64 + (middle >> u64::BITS) as u64,
        ];
        if doubled {
            words = [
                words[0] << 1,
                (words[1] << 1) | (words[0] >> 63),
                (words[2] << 1) | (words[1] >> 63),
            ];
        }

        let bit_offset = usize::try_from(
            first_exponent + second_exponent + third_exponent - EXACT_TRIPLE_PRODUCT_BASE_EXPONENT,
        )
        .expect("finite f64 triple-product exponent is within accumulator range");
        let accumulator = if negative {
            &mut self.negative
        } else {
            &mut self.positive
        };
        add_shifted_words(accumulator, &words, bit_offset);
    }

    fn sign_and_magnitude(&self) -> (std::cmp::Ordering, [u64; EXACT_TRIPLE_ACCUMULATOR_LIMBS]) {
        match compare_limbs(&self.positive, &self.negative) {
            std::cmp::Ordering::Equal => (
                std::cmp::Ordering::Equal,
                [0; EXACT_TRIPLE_ACCUMULATOR_LIMBS],
            ),
            std::cmp::Ordering::Greater => (
                std::cmp::Ordering::Greater,
                subtract_limbs(&self.positive, &self.negative),
            ),
            std::cmp::Ordering::Less => (
                std::cmp::Ordering::Less,
                subtract_limbs(&self.negative, &self.positive),
            ),
        }
    }

    fn signed_ratio_to(&self, denominator: &ExactSum) -> f64 {
        let (sign, magnitude) = self.sign_and_magnitude();
        if sign == std::cmp::Ordering::Equal {
            return 0.0;
        }
        let (denominator_sign, denominator_magnitude) = denominator.sign_and_magnitude();
        debug_assert_eq!(denominator_sign, std::cmp::Ordering::Greater);
        let value = rounded_integer_ratio_to_f64(
            &magnitude,
            EXACT_TRIPLE_PRODUCT_BASE_EXPONENT,
            &denominator_magnitude,
            EXACT_PRODUCT_BASE_EXPONENT,
        );
        if sign == std::cmp::Ordering::Less {
            -value
        } else {
            value
        }
    }

    fn add_signed_sum(&mut self, other: &Self, negate: bool) {
        if negate {
            add_wide_limbs(&mut self.positive, &other.negative);
            add_wide_limbs(&mut self.negative, &other.positive);
        } else {
            add_wide_limbs(&mut self.positive, &other.positive);
            add_wide_limbs(&mut self.negative, &other.negative);
        }
    }
}

fn exact_f64_parts(value: f64) -> (bool, u64, i32) {
    let bits = value.to_bits();
    let negative = bits >> 63 != 0;
    let exponent_bits = ((bits >> 52) & 0x7ff) as i32;
    let fraction_bits = bits & ((1_u64 << 52) - 1);
    if exponent_bits == 0 {
        (negative, fraction_bits, -1074)
    } else {
        (
            negative,
            (1_u64 << 52) | fraction_bits,
            exponent_bits - 1023 - 52,
        )
    }
}

fn add_shifted_u128(
    accumulator: &mut [u64; EXACT_ACCUMULATOR_LIMBS],
    value: u128,
    bit_offset: usize,
) {
    let word_offset = bit_offset / u64::BITS as usize;
    let intra_word_offset = bit_offset % u64::BITS as usize;
    let low = value as u64;
    let high = (value >> u64::BITS) as u64;

    if intra_word_offset == 0 {
        add_word(accumulator, word_offset, low);
        add_word(accumulator, word_offset + 1, high);
    } else {
        add_word(accumulator, word_offset, low << intra_word_offset);
        add_word(
            accumulator,
            word_offset + 1,
            (low >> (u64::BITS as usize - intra_word_offset)) | (high << intra_word_offset),
        );
        add_word(
            accumulator,
            word_offset + 2,
            high >> (u64::BITS as usize - intra_word_offset),
        );
    }
}

fn add_word<const LIMBS: usize>(accumulator: &mut [u64; LIMBS], mut word: usize, value: u64) {
    if value == 0 {
        return;
    }
    debug_assert!(word < LIMBS);
    let (sum, mut carry) = accumulator[word].overflowing_add(value);
    accumulator[word] = sum;
    while carry {
        word += 1;
        debug_assert!(word < LIMBS);
        let (sum, next_carry) = accumulator[word].overflowing_add(1);
        accumulator[word] = sum;
        carry = next_carry;
    }
}

fn add_wide_limbs<const LIMBS: usize>(accumulator: &mut [u64; LIMBS], values: &[u64; LIMBS]) {
    let mut carry = false;
    for (accumulator_word, value_word) in accumulator.iter_mut().zip(values) {
        let (partial, first_carry) = accumulator_word.overflowing_add(*value_word);
        let (sum, second_carry) = partial.overflowing_add(u64::from(carry));
        *accumulator_word = sum;
        carry = first_carry || second_carry;
    }
    assert!(
        !carry,
        "exact triple-product accumulator exceeded its range"
    );
}

fn add_shifted_words<const LIMBS: usize, const WORDS: usize>(
    accumulator: &mut [u64; LIMBS],
    values: &[u64; WORDS],
    bit_offset: usize,
) {
    let word_offset = bit_offset / u64::BITS as usize;
    let intra_word_offset = bit_offset % u64::BITS as usize;
    for (index, value) in values.iter().copied().enumerate() {
        if intra_word_offset == 0 {
            add_word(accumulator, word_offset + index, value);
        } else {
            add_word(accumulator, word_offset + index, value << intra_word_offset);
            add_word(
                accumulator,
                word_offset + index + 1,
                value >> (u64::BITS as usize - intra_word_offset),
            );
        }
    }
}

fn compare_limbs<const LIMBS: usize>(lhs: &[u64; LIMBS], rhs: &[u64; LIMBS]) -> std::cmp::Ordering {
    for index in (0..LIMBS).rev() {
        match lhs[index].cmp(&rhs[index]) {
            std::cmp::Ordering::Equal => {}
            ordering => return ordering,
        }
    }
    std::cmp::Ordering::Equal
}

fn subtract_limbs<const LIMBS: usize>(
    larger: &[u64; LIMBS],
    smaller: &[u64; LIMBS],
) -> [u64; LIMBS] {
    let mut difference = [0; LIMBS];
    let mut borrow = false;
    for index in 0..LIMBS {
        let (partial, first_borrow) = larger[index].overflowing_sub(smaller[index]);
        let (result, second_borrow) = partial.overflowing_sub(u64::from(borrow));
        difference[index] = result;
        borrow = first_borrow || second_borrow;
    }
    debug_assert!(!borrow);
    difference
}

fn limb_bit<const LIMBS: usize>(limbs: &[u64; LIMBS], bit_index: usize) -> bool {
    limbs[bit_index / u64::BITS as usize] & (1_u64 << (bit_index % u64::BITS as usize)) != 0
}

fn any_bits_below<const LIMBS: usize>(limbs: &[u64; LIMBS], bit_index: usize) -> bool {
    let complete_words = bit_index / u64::BITS as usize;
    let partial_bits = bit_index % u64::BITS as usize;
    limbs[..complete_words].iter().any(|word| *word != 0)
        || (partial_bits != 0 && limbs[complete_words] & ((1_u64 << partial_bits) - 1) != 0)
}

fn scaled_magnitude<const LIMBS: usize>(magnitude: &[u64; LIMBS], base_exponent: i32) -> Scaled {
    let highest_word = magnitude
        .iter()
        .rposition(|word| *word != 0)
        .expect("positive exact sum has nonzero magnitude");
    let highest_bit = highest_word * u64::BITS as usize
        + (u64::BITS - 1 - magnitude[highest_word].leading_zeros()) as usize;

    // Retain 53 leading bits and round once. Bits below the retained
    // significand are inspected for ties-to-even, so cancellation is exact
    // and only the final normalized magnitude is rounded.
    let mut leading = 0_u64;
    for bit in 0..53 {
        let source_bit = highest_bit.checked_sub(bit);
        leading <<= 1;
        if source_bit.is_some_and(|index| limb_bit(magnitude, index)) {
            leading |= 1;
        }
    }
    let guard_bit = highest_bit.checked_sub(53);
    let sticky = guard_bit.is_some_and(|guard| any_bits_below(magnitude, guard));
    if guard_bit.is_some_and(|guard| limb_bit(magnitude, guard)) && (sticky || leading & 1 == 1) {
        leading += 1;
    }

    let mut exponent = base_exponent + highest_bit as i32 + 1;
    if leading == (1_u64 << 53) {
        leading >>= 1;
        exponent += 1;
    }
    Scaled {
        mantissa: leading as f64 / (1_u64 << 53) as f64,
        exponent,
    }
}

fn rounded_integer_ratio_to_f64<const NUM_LIMBS: usize, const DEN_LIMBS: usize>(
    numerator: &[u64; NUM_LIMBS],
    numerator_exponent: i32,
    denominator: &[u64; DEN_LIMBS],
    denominator_exponent: i32,
) -> f64 {
    let numerator = widen_limbs(numerator);
    let denominator = widen_limbs(denominator);
    let Some(numerator_high_bit) = highest_set_bit(&numerator) else {
        return 0.0;
    };
    let Some(denominator_high_bit) = highest_set_bit(&denominator) else {
        return f64::NAN;
    };

    let numerator_top_exponent = numerator_high_bit as i32 + numerator_exponent;
    let denominator_top_exponent = denominator_high_bit as i32 + denominator_exponent;
    let mut exponent = numerator_top_exponent - denominator_top_exponent;
    let leading_comparison = if numerator_high_bit >= denominator_high_bit {
        compare_limbs(
            &numerator,
            &shift_left_wide(&denominator, numerator_high_bit - denominator_high_bit),
        )
    } else {
        compare_limbs(
            &shift_left_wide(&numerator, denominator_high_bit - numerator_high_bit),
            &denominator,
        )
    };
    if leading_comparison == std::cmp::Ordering::Less {
        exponent -= 1;
    }

    let quotient_shift = if exponent < -1022 {
        numerator_exponent - denominator_exponent + 1074
    } else {
        numerator_exponent - denominator_exponent - exponent + 52
    };
    let (scaled_numerator, scaled_denominator) = if quotient_shift >= 0 {
        (
            shift_left_wide(&numerator, quotient_shift as usize),
            denominator,
        )
    } else {
        (
            numerator,
            shift_left_wide(&denominator, quotient_shift.unsigned_abs() as usize),
        )
    };

    let mut remainder = scaled_numerator;
    let mut quotient = 0_u64;
    for quotient_bit in (0..=53).rev() {
        let shifted_divisor = shift_left_wide(&scaled_denominator, quotient_bit);
        if compare_limbs(&remainder, &shifted_divisor) != std::cmp::Ordering::Less {
            remainder = subtract_limbs(&remainder, &shifted_divisor);
            quotient |= 1_u64 << quotient_bit;
        }
    }

    let doubled_remainder = shift_left_wide(&remainder, 1);
    match compare_limbs(&doubled_remainder, &scaled_denominator) {
        std::cmp::Ordering::Greater => quotient += 1,
        std::cmp::Ordering::Equal if quotient & 1 == 1 => quotient += 1,
        _ => {}
    }

    let result_bits = if exponent < -1022 {
        // A subnormal's integer significand is its count of 2^-1074 units.
        quotient
    } else {
        if quotient == 1_u64 << 53 {
            quotient >>= 1;
            exponent += 1;
        }
        if exponent > 1023 {
            return f64::INFINITY;
        }
        (((exponent + 1023) as u64) << 52) | (quotient & ((1_u64 << 52) - 1))
    };
    f64::from_bits(result_bits)
}

fn widen_limbs<const LIMBS: usize>(values: &[u64; LIMBS]) -> [u64; EXACT_RATIO_LIMBS] {
    assert!(
        LIMBS <= EXACT_RATIO_LIMBS,
        "ratio operand exceeds fixed range"
    );
    let mut widened = [0; EXACT_RATIO_LIMBS];
    widened[..LIMBS].copy_from_slice(values);
    widened
}

fn highest_set_bit<const LIMBS: usize>(values: &[u64; LIMBS]) -> Option<usize> {
    values.iter().rposition(|word| *word != 0).map(|word| {
        word * u64::BITS as usize + (u64::BITS - 1 - values[word].leading_zeros()) as usize
    })
}

fn shift_left_wide(
    values: &[u64; EXACT_RATIO_LIMBS],
    bit_shift: usize,
) -> [u64; EXACT_RATIO_LIMBS] {
    let mut shifted = [0; EXACT_RATIO_LIMBS];
    let word_shift = bit_shift / u64::BITS as usize;
    let intra_word_shift = bit_shift % u64::BITS as usize;
    for (source_word, value) in values.iter().copied().enumerate() {
        if value == 0 {
            continue;
        }
        let destination_word = source_word + word_shift;
        assert!(
            destination_word < EXACT_RATIO_LIMBS,
            "ratio shift exceeds fixed range"
        );
        shifted[destination_word] |= value << intra_word_shift;
        if intra_word_shift != 0 {
            let carry = value >> (u64::BITS as usize - intra_word_shift);
            if carry != 0 {
                assert!(
                    destination_word + 1 < EXACT_RATIO_LIMBS,
                    "ratio shift exceeds fixed range"
                );
                shifted[destination_word + 1] |= carry;
            }
        }
    }
    shifted
}

fn projection_equations(query: Point3, start: Point3, end: Point3) -> (ExactSum, ExactSum) {
    let query_coordinates = [query.x().get(), query.y().get(), query.z().get()];
    let start_coordinates = [start.x().get(), start.y().get(), start.z().get()];
    let end_coordinates = [end.x().get(), end.y().get(), end.z().get()];
    let mut numerator = ExactSum::new();
    let mut denominator = ExactSum::new();

    for axis in 0..3 {
        // Expand (query - start) * (end - start) directly into exact products
        // of the supplied binary64 coordinates. In particular, neither
        // coordinate difference is rounded before near-cancelling products
        // are accumulated.
        numerator.add_product(query_coordinates[axis], end_coordinates[axis], false, false);
        numerator.add_product(
            query_coordinates[axis],
            start_coordinates[axis],
            true,
            false,
        );
        numerator.add_product(start_coordinates[axis], end_coordinates[axis], true, false);
        numerator.add_product(
            start_coordinates[axis],
            start_coordinates[axis],
            false,
            false,
        );

        // |end - start|² = end² - 2(end * start) + start².
        denominator.add_product(end_coordinates[axis], end_coordinates[axis], false, false);
        denominator.add_product(end_coordinates[axis], start_coordinates[axis], true, true);
        denominator.add_product(
            start_coordinates[axis],
            start_coordinates[axis],
            false,
            false,
        );
    }

    (numerator, denominator)
}

fn projection_fraction(numerator: &ExactSum, denominator: &ExactSum) -> Scaled {
    let (numerator_sign, _) = numerator.sign_and_magnitude();
    if numerator_sign != std::cmp::Ordering::Greater {
        return Scaled::ZERO;
    }
    if numerator.nonnegative_cmp(denominator) != std::cmp::Ordering::Less {
        return Scaled::ONE;
    }
    numerator
        .positive_scaled()
        .unit_ratio(denominator.positive_scaled())
}

fn public_fraction(numerator: &ExactSum, denominator: &ExactSum) -> f64 {
    let (numerator_sign, numerator_magnitude) = numerator.sign_and_magnitude();
    if numerator_sign != std::cmp::Ordering::Greater {
        return 0.0;
    }
    if numerator.nonnegative_cmp(denominator) != std::cmp::Ordering::Less {
        return 1.0;
    }
    let (_, denominator_magnitude) = denominator.sign_and_magnitude();
    rounded_integer_ratio_to_f64(
        &numerator_magnitude,
        EXACT_PRODUCT_BASE_EXPONENT,
        &denominator_magnitude,
        EXACT_PRODUCT_BASE_EXPONENT,
    )
}

fn projected_point_and_distance(
    query: Point3,
    start: Point3,
    end: Point3,
    numerator: &ExactSum,
    denominator: &ExactSum,
) -> Result<(Point3, Meters), GeometryError> {
    let (numerator_sign, _) = numerator.sign_and_magnitude();
    if numerator_sign != std::cmp::Ordering::Greater {
        return Ok((start, query.distance_to(start)?));
    }
    if numerator.nonnegative_cmp(denominator) != std::cmp::Ordering::Less {
        return Ok((end, query.distance_to(end)?));
    }

    let query_coordinates = [query.x().get(), query.y().get(), query.z().get()];
    let start_coordinates = [start.x().get(), start.y().get(), start.z().get()];
    let end_coordinates = [end.x().get(), end.y().get(), end.z().get()];
    let mut coordinates = [0.0; 3];
    let mut distance_components = [0.0; 3];
    for coordinate_axis in 0..3 {
        let coordinate_numerator = projected_coordinate_numerator(
            query_coordinates,
            start_coordinates,
            end_coordinates,
            coordinate_axis,
        );
        coordinates[coordinate_axis] = coordinate_numerator.signed_ratio_to(denominator);
        distance_components[coordinate_axis] = projected_residual_component(
            query_coordinates[coordinate_axis],
            &coordinate_numerator,
            start_coordinates,
            end_coordinates,
            denominator,
        );

        let coordinate = coordinates[coordinate_axis];
        let distance_component = distance_components[coordinate_axis];
        if !coordinate.is_finite() {
            return Err(GeometryError::UnrepresentableProjectionCoordinate { coordinate_axis });
        }
        if !distance_component.is_finite() {
            return Err(GeometryError::UnrepresentableDistance);
        }
    }
    let point = Point3::from_meters(coordinates[0], coordinates[1], coordinates[2])?;
    let distance_m = distance_components[0]
        .hypot(distance_components[1])
        .hypot(distance_components[2]);
    let distance = Meters::new(distance_m).map_err(|_| GeometryError::UnrepresentableDistance)?;
    Ok((point, distance))
}

fn projected_coordinate_numerator(
    query: [f64; 3],
    start: [f64; 3],
    end: [f64; 3],
    coordinate_axis: usize,
) -> ExactTripleSum {
    let mut coordinate_numerator = ExactTripleSum::new();
    for axis in 0..3 {
        let axis_start = start[axis];
        let axis_end = end[axis];

        // Accumulate start[k] * D, where each exact norm axis is
        // end[j]^2 - 2 end[j] start[j] + start[j]^2.
        coordinate_numerator.add_product3(start[coordinate_axis], axis_end, axis_end, false, false);
        coordinate_numerator.add_product3(start[coordinate_axis], axis_end, axis_start, true, true);
        coordinate_numerator.add_product3(
            start[coordinate_axis],
            axis_start,
            axis_start,
            false,
            false,
        );

        // Accumulate (end[k] - start[k]) * N. This expands all source
        // coordinate products before summation, so a tiny projection offset
        // is not discarded when the public fraction rounds to 0, 0.5, or 1.
        let dot_terms = [
            (query[axis], axis_end, false),
            (query[axis], axis_start, true),
            (axis_start, axis_end, true),
            (axis_start, axis_start, false),
        ];
        for (lhs, rhs, negative_term) in dot_terms {
            coordinate_numerator.add_product3(end[coordinate_axis], lhs, rhs, negative_term, false);
            coordinate_numerator.add_product3(
                start[coordinate_axis],
                lhs,
                rhs,
                !negative_term,
                false,
            );
        }
    }
    coordinate_numerator
}

fn projected_residual_component(
    query_coordinate: f64,
    projected_coordinate_numerator: &ExactTripleSum,
    start: [f64; 3],
    end: [f64; 3],
    denominator: &ExactSum,
) -> f64 {
    let mut residual_numerator = ExactTripleSum::new();
    for axis in 0..3 {
        // Accumulate query[k] * D, where each exact norm axis is
        // end[j]^2 - 2 end[j] start[j] + start[j]^2.
        residual_numerator.add_product3(query_coordinate, end[axis], end[axis], false, false);
        residual_numerator.add_product3(query_coordinate, end[axis], start[axis], true, true);
        residual_numerator.add_product3(query_coordinate, start[axis], start[axis], false, false);
    }
    // The residual is formed before quotient conversion. This avoids measuring
    // to the rounded display point, which can significantly overstate the
    // distance when large coordinates cancel in the projection.
    residual_numerator.add_signed_sum(projected_coordinate_numerator, true);
    residual_numerator.signed_ratio_to(denominator)
}

/// Invalid coordinates or unrepresentable geometric measurements.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GeometryError {
    InvalidCoordinate(QuantityError),
    TooFewPoints { actual: usize },
    ZeroLengthSegment { segment_index: usize },
    UnrepresentableDistance,
    UnrepresentableProjectionCoordinate { coordinate_axis: usize },
    UnrepresentableTotalLength,
}

impl fmt::Display for GeometryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate(error) => write!(f, "invalid point coordinate: {error}"),
            Self::TooFewPoints { actual } => {
                write!(f, "a 3D polyline needs at least two points, got {actual}")
            }
            Self::ZeroLengthSegment { segment_index } => {
                write!(f, "3D polyline segment {segment_index} has zero length")
            }
            Self::UnrepresentableDistance => {
                write!(f, "3D point distance is not representable as a finite f64")
            }
            Self::UnrepresentableProjectionCoordinate { coordinate_axis } => write!(
                f,
                "nearest point coordinate axis {coordinate_axis} is not representable as a finite f64"
            ),
            Self::UnrepresentableTotalLength => {
                write!(
                    f,
                    "3D polyline total length is not representable as a finite f64"
                )
            }
        }
    }
}

impl std::error::Error for GeometryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidCoordinate(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64, z: f64) -> Point3 {
        Point3::from_meters(x, y, z).unwrap()
    }

    fn close(actual: f64, expected: f64) {
        let tolerance = 8.0 * f64::EPSILON * expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual {actual}, expected {expected}, tolerance {tolerance}"
        );
    }

    #[test]
    fn three_four_twelve_segment_matches_thirteen_meter_reference() {
        let distance = point(0.0, 0.0, 0.0)
            .distance_to(point(3.0, 4.0, 12.0))
            .unwrap();

        // Euclidean distance: sqrt(3² + 4² + 12²) = 13 m. The tolerance is
        // eight f64 epsilons to allow the rounded hypot operations.
        close(distance.get(), 13.0);
    }

    #[test]
    fn polyline_sums_independent_segment_reference_lengths() {
        let path = Polyline3::new(vec![
            point(0.0, 0.0, 0.0),
            point(3.0, 4.0, 0.0),
            point(3.0, 4.0, 12.0),
        ])
        .unwrap();

        // The two segment lengths are 5 m and 12 m, hence 17 m total.
        assert_eq!(path.segment_count(), 2);
        close(path.total_length().get(), 17.0);
    }

    #[test]
    fn distance_is_translation_and_rotation_invariant() {
        let origin = point(0.0, 0.0, 0.0);
        let endpoint = point(3.0, 4.0, 12.0);
        let reference = origin.distance_to(endpoint).unwrap().get();

        // Translation by (100, -50, 7) m preserves the displacement.
        let translated = point(100.0, -50.0, 7.0)
            .distance_to(point(103.0, -46.0, 19.0))
            .unwrap()
            .get();
        // A 90-degree z rotation maps (3, 4, 12) to (-4, 3, 12).
        let rotated = origin.distance_to(point(-4.0, 3.0, 12.0)).unwrap().get();

        close(translated, reference);
        close(rotated, reference);
    }

    #[test]
    fn negative_coordinates_are_valid_and_measure_positive_distance() {
        let start = point(-3.0, -4.0, -12.0);
        let end = point(0.0, 0.0, 0.0);

        assert_eq!(start.x().get(), -3.0);
        close(start.distance_to(end).unwrap().get(), 13.0);
    }

    #[test]
    fn polyline_requires_at_least_two_points() {
        assert_eq!(
            Polyline3::new(Vec::new()).unwrap_err(),
            GeometryError::TooFewPoints { actual: 0 }
        );
        assert_eq!(
            Polyline3::new(vec![point(1.0, 2.0, 3.0)]).unwrap_err(),
            GeometryError::TooFewPoints { actual: 1 }
        );
    }

    #[test]
    fn polyline_rejects_repeated_consecutive_points() {
        let repeated = point(1.0, 2.0, 3.0);
        assert_eq!(
            Polyline3::new(vec![point(0.0, 0.0, 0.0), repeated, repeated]).unwrap_err(),
            GeometryError::ZeroLengthSegment { segment_index: 1 }
        );
    }

    #[test]
    fn point_distance_rejects_overflowing_coordinate_subtraction() {
        assert_eq!(
            point(-f64::MAX, 0.0, 0.0)
                .distance_to(point(f64::MAX, 0.0, 0.0))
                .unwrap_err(),
            GeometryError::UnrepresentableDistance
        );
    }

    #[test]
    fn polyline_rejects_unrepresentable_segment_length() {
        assert_eq!(
            Polyline3::new(vec![
                point(0.0, 0.0, 0.0),
                point(f64::MAX, f64::MAX, f64::MAX),
            ])
            .unwrap_err(),
            GeometryError::UnrepresentableDistance
        );
    }

    #[test]
    fn polyline_rejects_overflowing_total_length() {
        assert_eq!(
            Polyline3::new(vec![
                point(0.0, 0.0, 0.0),
                point(1.0e308, 0.0, 0.0),
                point(1.0e308, 1.0e308, 0.0),
            ])
            .unwrap_err(),
            GeometryError::UnrepresentableTotalLength
        );
    }

    #[test]
    fn point_rejects_non_finite_raw_coordinate() {
        assert!(matches!(
            Point3::from_meters(f64::NAN, 0.0, 0.0),
            Err(GeometryError::InvalidCoordinate(_))
        ));
    }

    #[test]
    fn nearest_point_matches_three_four_twelve_projection_reference() {
        let route = Polyline3::new(vec![point(0.0, 0.0, 0.0), point(4.0, -3.0, 0.0)]).unwrap();
        let nearest = route.nearest_point(point(5.0, 2.5, 12.0)).unwrap();

        // The segment direction (4, -3, 0) is orthogonal to the query offset
        // (3, 4, 12) at t=0.5. That offset has length
        // sqrt(3² + 4² + 12²) = 13 m. Eight f64 epsilons allow the rounded
        // projection/hypot operations while staying far below display units.
        close(nearest.point().x().get(), 2.0);
        close(nearest.point().y().get(), -1.5);
        close(nearest.point().z().get(), 0.0);
        close(nearest.distance().get(), 13.0);
        close(nearest.fraction(), 0.5);
        close(nearest.station().get(), 2.5);
        assert_eq!(nearest.segment_index(), 0);
    }

    #[test]
    fn nearest_point_matches_independent_three_dimensional_rational_reference() {
        let route = Polyline3::new(vec![point(-2.0, 3.0, 5.0), point(6.0, -1.0, 9.0)]).unwrap();
        let nearest = route.nearest_point(point(1.0, 4.0, 6.0)).unwrap();

        // Segment direction (8, -4, 4) is orthogonal to the query offset
        // (1, 2, 0). The projection is the quarter point (0, 2, 6), with
        // perpendicular distance sqrt(5) and route station sqrt(6).
        assert_eq!(nearest.point(), point(0.0, 2.0, 6.0));
        assert_eq!(nearest.fraction(), 0.25);
        close(nearest.distance().get(), 5.0_f64.sqrt());
        close(nearest.station().get(), 6.0_f64.sqrt());
    }

    #[test]
    fn nearest_point_clamps_to_both_segment_endpoints() {
        let route = Polyline3::new(vec![point(0.0, 0.0, 0.0), point(10.0, 0.0, 0.0)]).unwrap();
        let before = route.nearest_point(point(-3.0, 4.0, 0.0)).unwrap();
        let after = route.nearest_point(point(13.0, 4.0, 0.0)).unwrap();

        // Orthogonal projections lie outside the closed segment, so the
        // nearest points clamp to its endpoints; each 3-4-5 offset is 5 m.
        assert_eq!(before.point(), point(0.0, 0.0, 0.0));
        assert_eq!(before.fraction(), 0.0);
        assert_eq!(before.station().get(), 0.0);
        assert_eq!(before.distance().get(), 5.0);
        assert_eq!(after.point(), point(10.0, 0.0, 0.0));
        assert_eq!(after.fraction(), 1.0);
        assert_eq!(after.station().get(), 10.0);
        assert_eq!(after.distance().get(), 5.0);
    }

    #[test]
    fn nearest_point_resolves_near_equal_products_before_clamping() {
        let next_down_one = 1.0_f64.next_down();
        let large_coordinate = 1.0e308_f64;
        let next_down_large = large_coordinate.next_down();
        let route =
            Polyline3::new(vec![point(0.0, 0.0, 0.0), point(next_down_one, 1.0, 0.0)]).unwrap();
        let query = point(large_coordinate, -next_down_large, 0.0);
        let nearest = route.nearest_point(query).unwrap();

        // Exact binary products leave a positive numerator of about
        // 8.856e291 m² after two nearly equal terms cancel. The projection is
        // far beyond the segment endpoint; rounded products previously
        // canceled to zero and incorrectly selected the start. The query to
        // endpoint distance remains finite and the station is the route end.
        assert_eq!(nearest.point(), point(next_down_one, 1.0, 0.0));
        assert_eq!(nearest.fraction(), 1.0);
        assert_eq!(nearest.station(), route.total_length());
        assert!(nearest.distance().get().is_finite());
        assert!(nearest.distance().get() > 1.0e308);
    }

    #[test]
    fn nearest_point_preserves_exact_orthogonal_cancellation() {
        let route = Polyline3::new(vec![point(0.0, 0.0, 0.0), point(1.0, 1.0, 0.0)]).unwrap();
        let nearest = route.nearest_point(point(1.0, -1.0, 0.0)).unwrap();

        // The exact numerator is 1*1 + (-1)*1 = 0. The closed-segment
        // convention clamps a zero dot to its starting endpoint.
        assert_eq!(nearest.point(), point(0.0, 0.0, 0.0));
        assert_eq!(nearest.fraction(), 0.0);
        assert_eq!(nearest.station().get(), 0.0);
        close(nearest.distance().get(), 2.0_f64.sqrt());
    }

    #[test]
    fn nearest_point_retains_a_small_positive_near_cancellation_fraction() {
        let route = Polyline3::new(vec![point(0.0, 0.0, 0.0), point(1.0, 1.0, 0.0)]).unwrap();
        let nearest = route
            .nearest_point(point(1.0, -1.0_f64.next_down(), 0.0))
            .unwrap();

        // The exact dot is 2^-53 and the segment norm squared is 2, giving
        // t=2^-54. The near-canceling positive contribution must not be
        // mistaken for exact orthogonality.
        assert_eq!(nearest.fraction(), 2.0_f64.powi(-54));
        assert_eq!(
            nearest.point(),
            point(2.0_f64.powi(-54), 2.0_f64.powi(-54), 0.0)
        );
        assert!(nearest.station().get() > 0.0);
    }

    #[test]
    fn nearest_point_projection_handles_large_and_subnormal_products() {
        let large_route =
            Polyline3::new(vec![point(0.0, 0.0, 0.0), point(1.0e308, 1.0e308, 0.0)]).unwrap();
        let large = large_route.nearest_point(point(1.0e308, 0.0, 0.0)).unwrap();

        // The exact projection is halfway despite numerator and denominator
        // products exceeding the f64 value range. Its physical segment length
        // and nearest distance are finite.
        close(large.fraction(), 0.5);
        close(
            large.station().get(),
            large_route.total_length().get() * 0.5,
        );
        assert!(large.distance().get().is_finite());

        let smallest_subnormal = f64::from_bits(1);
        let tiny_route = Polyline3::new(vec![
            point(0.0, 0.0, 0.0),
            point(2.0 * smallest_subnormal, 0.0, 0.0),
        ])
        .unwrap();
        let tiny = tiny_route
            .nearest_point(point(smallest_subnormal, 0.0, 0.0))
            .unwrap();

        // The exact norm and dot use products at exponent -2148; their ratio
        // is still exactly one half, with a representable subnormal station.
        assert_eq!(tiny.fraction(), 0.5);
        assert_eq!(tiny.point(), point(smallest_subnormal, 0.0, 0.0));
        assert_eq!(tiny.station().get(), smallest_subnormal);
        assert_eq!(tiny.distance().get(), 0.0);
    }

    #[test]
    fn nearest_point_keeps_scaled_fraction_when_public_value_underflows() {
        let route_end = 2.0_f64.powi(1023);
        let route = Polyline3::new(vec![point(0.0, 0.0, 0.0), point(route_end, 0.0, 0.0)]).unwrap();
        let halfway_query = 2.0_f64.powi(-52);
        let cases = [
            (halfway_query.next_down(), 0_u64),
            (halfway_query, 0_u64),
            (halfway_query.next_up(), 1_u64),
        ];

        for (query_x, expected_fraction_bits) in cases {
            let query = point(query_x, 0.0, 0.0);
            let nearest = route.nearest_point(query).unwrap();

            // Exact t = query_x / 2^1023. At query_x = 2^-52 this is
            // exactly 2^-1075, halfway between zero and the least f64
            // subnormal; ties-to-even makes the public fraction zero. The
            // scaled internal t still recovers the representable nearest
            // point and route station. Adjacent input floats verify rounding
            // immediately below and above that tie.
            assert_eq!(nearest.fraction().to_bits(), expected_fraction_bits);
            assert_eq!(nearest.point(), query);
            assert_eq!(nearest.distance().get(), 0.0);
            assert_eq!(nearest.station().get(), query_x);
        }
    }

    #[test]
    fn nearest_point_keeps_projection_offset_when_public_fraction_rounds_to_one() {
        let route = Polyline3::new(vec![point(-1.0e308, 0.0, 0.0), point(1.0, 0.0, 0.0)]).unwrap();
        let query = point(1.0_f64.next_down(), 0.0, 0.0);
        let nearest = route.nearest_point(query).unwrap();

        // The exact fraction is closer to one than any distinguishable f64
        // step, but the exact coordinate rational still equals this query.
        assert_eq!(nearest.fraction(), 1.0);
        assert_eq!(nearest.point(), query);
        assert_eq!(nearest.distance().get(), 0.0);
    }

    #[test]
    fn nearest_point_resolves_small_midpoint_offset_after_large_cancellation() {
        let route =
            Polyline3::new(vec![point(-8.0e307, 0.0, 0.0), point(8.0e307, 0.0, 0.0)]).unwrap();
        let query = point(1.0, 0.0, 0.0);
        let nearest = route.nearest_point(query).unwrap();

        // Exact t = 0.5 + 6.25e-309 rounds to the public value 0.5. The
        // projected coordinate numerator cancels the large midpoint terms
        // before its f64 conversion, retaining the representable 1 m offset.
        assert_eq!(nearest.fraction(), 0.5);
        assert_eq!(nearest.point(), query);
        assert_eq!(nearest.distance().get(), 0.0);
    }

    #[test]
    fn nearest_point_distance_uses_exact_projection_residual_before_rounding() {
        let x = 5.0e307_f64;
        let y = x.next_up();
        let route =
            Polyline3::new(vec![point(0.0, 0.0, 0.0), point(1.0e308, 1.0e308, 0.0)]).unwrap();
        let nearest = route.nearest_point(point(x, y, 0.0)).unwrap();
        let expected_distance = (y - x) / 2.0_f64.sqrt();

        // The query is one ULP above the diagonal at this scale. The exact
        // perpendicular components are ±(y - x)/2, so the true distance is
        // the coordinate delta divided by sqrt(2). Measuring to the rounded
        // projected Point3 instead reports the full one-ULP coordinate delta.
        close(expected_distance, 7.056_361_085_187_291e291);
        close(nearest.distance().get(), expected_distance);
    }

    #[test]
    fn nearest_point_exactly_on_large_segment_has_zero_residual_distance() {
        let route =
            Polyline3::new(vec![point(-8.0e307, 0.0, 0.0), point(8.0e307, 0.0, 0.0)]).unwrap();
        let nearest = route.nearest_point(point(1.0, 0.0, 0.0)).unwrap();

        // The public fraction rounds to 0.5, but the exact projected
        // coordinate rational preserves the 1 m offset after cancellation.
        assert_eq!(nearest.point(), point(1.0, 0.0, 0.0));
        assert_eq!(nearest.distance().get(), 0.0);
    }

    #[test]
    fn scaled_conversion_handles_f64_extremes_without_double_rounding() {
        let maximum_mantissa = 1.0 - 2.0_f64.powi(-53);
        assert_eq!(
            Scaled {
                mantissa: maximum_mantissa,
                exponent: 1024,
            }
            .to_f64(),
            f64::MAX
        );
        assert_eq!(
            Scaled {
                mantissa: 0.5,
                exponent: -1074,
            }
            .to_f64(),
            0.0
        );
        assert_eq!(
            Scaled {
                mantissa: 0.5_f64.next_up(),
                exponent: -1074,
            }
            .to_f64(),
            f64::from_bits(1)
        );
    }

    #[test]
    fn nearest_point_station_includes_prior_polyline_segments() {
        let route = Polyline3::new(vec![
            point(0.0, 0.0, 0.0),
            point(3.0, 0.0, 0.0),
            point(3.0, 4.0, 0.0),
        ])
        .unwrap();
        let nearest = route.nearest_point(point(2.0, 2.0, 1.0)).unwrap();

        // Segment 1 is closer: its projection is (3, 2, 0), halfway along
        // the 4 m vertical leg. The route station includes the preceding 3 m
        // horizontal leg, so station = 3 + 2 = 5 m; distance = sqrt(2) m.
        assert_eq!(nearest.segment_index(), 1);
        assert_eq!(nearest.point(), point(3.0, 2.0, 0.0));
        close(nearest.fraction(), 0.5);
        close(nearest.station().get(), 5.0);
        close(nearest.distance().get(), 2.0_f64.sqrt());
    }

    #[test]
    fn nearest_point_right_angle_tie_chooses_lowest_segment_index() {
        let route = Polyline3::new(vec![
            point(0.0, 0.0, 0.0),
            point(1.0, 0.0, 0.0),
            point(1.0, 1.0, 0.0),
        ])
        .unwrap();
        let nearest = route.nearest_point(point(0.0, 1.0, 0.0)).unwrap();

        // The query is exactly 1 m from both legs of the right-angle route.
        // Equal computed distances select the first saved segment.
        assert_eq!(nearest.distance().get(), 1.0);
        assert_eq!(nearest.segment_index(), 0);
        assert_eq!(nearest.point(), point(0.0, 0.0, 0.0));
        assert_eq!(nearest.fraction(), 0.0);
        assert_eq!(nearest.station().get(), 0.0);
    }

    #[test]
    fn nearest_point_reversal_preserves_unique_projection_and_updates_station() {
        let forward = Polyline3::new(vec![point(0.0, 0.0, 0.0), point(10.0, 0.0, 0.0)]).unwrap();
        let reverse = Polyline3::new(vec![point(10.0, 0.0, 0.0), point(0.0, 0.0, 0.0)]).unwrap();
        let query = point(3.0, 4.0, 0.0);
        let forward_nearest = forward.nearest_point(query).unwrap();
        let reverse_nearest = reverse.nearest_point(query).unwrap();

        // Reversing the route preserves the geometric projection and 4 m
        // offset. The normalized parameter and route station reverse with the
        // saved path direction.
        close(forward_nearest.point().x().get(), 3.0);
        close(
            reverse_nearest.point().x().get(),
            forward_nearest.point().x().get(),
        );
        assert_eq!(forward_nearest.distance().get(), 4.0);
        assert_eq!(reverse_nearest.distance(), forward_nearest.distance());
        close(forward_nearest.fraction(), 0.3);
        close(reverse_nearest.fraction(), 0.7);
        close(forward_nearest.station().get(), 3.0);
        close(reverse_nearest.station().get(), 7.0);
    }

    #[test]
    fn nearest_point_is_translation_invariant_within_f64_rounding() {
        let route = Polyline3::new(vec![point(0.0, 0.0, 0.0), point(10.0, 0.0, 0.0)]).unwrap();
        let translated_route =
            Polyline3::new(vec![point(100.0, -50.0, 7.0), point(110.0, -50.0, 7.0)]).unwrap();
        let reference = route.nearest_point(point(3.0, 4.0, 12.0)).unwrap();
        let translated = translated_route
            .nearest_point(point(103.0, -46.0, 19.0))
            .unwrap();

        // Translation by (100, -50, 7) m changes only the returned world
        // point. Eight f64 epsilons cover projection/hypot rounding.
        close(
            translated.point().x().get(),
            reference.point().x().get() + 100.0,
        );
        close(
            translated.point().y().get(),
            reference.point().y().get() - 50.0,
        );
        close(
            translated.point().z().get(),
            reference.point().z().get() + 7.0,
        );
        close(translated.distance().get(), reference.distance().get());
        close(translated.station().get(), reference.station().get());
        assert_eq!(translated.segment_index(), reference.segment_index());
        close(translated.fraction(), reference.fraction());
    }

    #[test]
    fn nearest_point_skips_unrepresentable_candidate_when_later_one_is_finite() {
        let route = Polyline3::new(vec![
            point(-f64::MAX, 0.0, 0.0),
            point(-f64::MAX / 2.0, 0.0, 0.0),
            point(0.0, 0.0, 0.0),
        ])
        .unwrap();
        let nearest = route.nearest_point(point(f64::MAX, 0.0, 0.0)).unwrap();

        // The first segment's closest distance exceeds f64::MAX and is
        // unrepresentable. The later segment clamps to the origin at exactly
        // f64::MAX metres, which is representable and is the true nearest
        // candidate on the saved route.
        assert_eq!(nearest.point(), point(0.0, 0.0, 0.0));
        assert_eq!(nearest.segment_index(), 1);
        assert_eq!(nearest.fraction(), 1.0);
        assert_eq!(nearest.distance().get(), f64::MAX);
        assert_eq!(nearest.station().get(), f64::MAX);
    }

    #[test]
    fn nearest_point_rejects_when_no_finite_distance_can_be_reported() {
        let route = Polyline3::new(vec![
            point(-f64::MAX, 0.0, 0.0),
            point(-f64::MAX / 2.0, 0.0, 0.0),
        ])
        .unwrap();
        assert_eq!(
            route.nearest_point(point(f64::MAX, 0.0, 0.0)),
            Err(GeometryError::UnrepresentableDistance)
        );
        assert!(Point3::from_meters(f64::INFINITY, 0.0, 0.0).is_err());
    }
}
