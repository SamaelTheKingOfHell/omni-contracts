use core::cmp::Ordering;

use crate::CurveError;

pub(crate) fn u64_checked(value: u128) -> Result<u64, CurveError> {
    u64::try_from(value).map_err(|_| CurveError::Overflow)
}

pub(crate) fn ceil_div(numerator: u128, denominator: u128) -> Result<u128, CurveError> {
    if denominator == 0 {
        return Err(CurveError::DivisionByZero);
    }
    let quotient = numerator / denominator;
    quotient
        .checked_add(u128::from(numerator % denominator != 0))
        .ok_or(CurveError::Overflow)
}

// Both operands are below modulus. Subtraction before addition prevents overflow
// even when modulus is close to u128::MAX.
fn add_mod(a: u128, b: u128, modulus: u128) -> (u128, u128) {
    let distance = modulus - b;
    if a >= distance {
        (a - distance, 1)
    } else {
        (a + b, 0)
    }
}

/// Exact division of a potentially 192-bit product using only checked u128
/// arithmetic. The fallback consumes at most 64 multiplier bits.
pub(crate) fn mul_ratio(
    multiplier: u64,
    numerator: u128,
    denominator: u128,
) -> Result<(u128, u128), CurveError> {
    if denominator == 0 {
        return Err(CurveError::DivisionByZero);
    }
    if let Some(product) = u128::from(multiplier).checked_mul(numerator) {
        return Ok((product / denominator, product % denominator));
    }
    let whole = numerator / denominator;
    let fractional = numerator % denominator;
    let mut quotient = 0_u128;
    let mut remainder = 0_u128;
    for bit in (0..(64 - multiplier.leading_zeros())).rev() {
        quotient = quotient.checked_mul(2).ok_or(CurveError::Overflow)?;
        let (next, carry) = add_mod(remainder, remainder, denominator);
        remainder = next;
        quotient = quotient.checked_add(carry).ok_or(CurveError::Overflow)?;
        if (multiplier >> bit) & 1 == 1 {
            let (next, carry) = add_mod(remainder, fractional, denominator);
            remainder = next;
            quotient = quotient
                .checked_add(whole)
                .and_then(|value| value.checked_add(carry))
                .ok_or(CurveError::Overflow)?;
        }
    }
    Ok((quotient, remainder))
}

// Continued fractions compare rationals exactly without cross multiplication.
fn compare_fractions(mut a: u128, mut b: u128, mut c: u128, mut d: u128) -> Ordering {
    let mut reverse = false;
    loop {
        let order = (a / b).cmp(&(c / d));
        if order != Ordering::Equal {
            return if reverse { order.reverse() } else { order };
        }
        let left = a % b;
        let right = c % d;
        if left == 0 || right == 0 {
            let order = left.cmp(&right);
            return if reverse { order.reverse() } else { order };
        }
        a = b;
        b = left;
        c = d;
        d = right;
        reverse = !reverse;
    }
}

pub(crate) fn sum_rounded(
    first: (u128, u128),
    first_denominator: u128,
    second: (u128, u128),
    second_denominator: u128,
) -> Result<(u64, u64), CurveError> {
    let whole = first.0.checked_add(second.0).ok_or(CurveError::Overflow)?;
    let order = if second.1 == 0 {
        Ordering::Less
    } else {
        compare_fractions(
            first.1,
            first_denominator,
            second_denominator - second.1,
            second_denominator,
        )
    };
    let carry = u128::from(order != Ordering::Less);
    let remainder = if carry == 0 {
        first.1 != 0 || second.1 != 0
    } else {
        order != Ordering::Equal
    };
    let floor = whole.checked_add(carry).ok_or(CurveError::Overflow)?;
    let ceil = floor
        .checked_add(u128::from(remainder))
        .ok_or(CurveError::Overflow)?;
    Ok((u64_checked(floor)?, u64_checked(ceil)?))
}
