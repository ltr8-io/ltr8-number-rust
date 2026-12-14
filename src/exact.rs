use core::cmp::Ordering;
use core::iter;

use alloc::vec::Vec;
use bigdecimal::num_bigint::BigUint;

/// The digits that a bound or a step may have, and the power of ten beside them either way.
pub(crate) const BOUND_DIGITS: usize = 1024;
pub(crate) const BOUND_EXPONENT: i64 = 8192;

/// The exact value of a text: decimal digits, the first of them not zero, times a power of ten.
///
/// It is judged digit by digit, so that no work grows with its power of ten.
#[derive(Clone)]
pub(crate) struct Exact<D> {
    negative: bool,
    digits: D,
    count: i64,
    power: i64,
}

impl<D: DoubleEndedIterator<Item = u8> + Clone> Exact<D> {
    pub(crate) fn new(
        negative: bool,
        digits: D,
        power: i64,
    ) -> Exact<impl DoubleEndedIterator<Item = u8> + Clone + use<D>> {
        let mut digits = digits.peekable();
        while digits.next_if_eq(&b'0').is_some() {}
        Exact {
            negative,
            count: digits.clone().count() as i64,
            digits,
            power,
        }
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.count == 0
    }

    fn trailing_zeros(&self) -> i64 {
        self.digits.clone().rev().take_while(|&d| d == b'0').count() as i64
    }

    pub(crate) fn is_integer(&self) -> bool {
        self.is_zero() || self.power + self.trailing_zeros() >= 0
    }

    /// How many digits the value has before its point.
    pub(crate) fn integer_digits(&self) -> i64 {
        if self.is_zero() {
            0
        } else {
            (self.count + self.power).max(0)
        }
    }

    /// How many digits the value has written out with no exponent, a zero before its point among
    /// them.
    pub(crate) fn written_digits(&self) -> i64 {
        if self.power < 0 {
            self.count.max(1 - self.power)
        } else {
            self.integer_digits().max(1)
        }
    }

    /// The digits before the point, those that the power of ten adds among them. A caller holds
    /// [`integer_digits`](Self::integer_digits) to a limit first.
    pub(crate) fn integer(&self) -> impl Iterator<Item = u8> + use<'_, D> {
        let digits = self.integer_digits() as usize;
        self.digits.clone().chain(iter::repeat(b'0')).take(digits)
    }

    pub(crate) fn compare<E>(&self, other: &Exact<E>) -> Ordering
    where
        E: DoubleEndedIterator<Item = u8> + Clone,
    {
        let order = self.signum().cmp(&other.signum());
        if order.is_ne() || self.is_zero() {
            return order;
        }
        let order = (self.count + self.power).cmp(&(other.count + other.power));
        let order = order.then_with(|| {
            let length = self.count.max(other.count) as usize;
            let digits = self.digits.clone().chain(iter::repeat(b'0')).take(length);
            digits.cmp(other.digits.clone().chain(iter::repeat(b'0')).take(length))
        });
        if self.negative {
            order.reverse()
        } else {
            order
        }
    }

    fn signum(&self) -> i8 {
        match (self.is_zero(), self.negative) {
            (true, _) => 0,
            (false, true) => -1,
            (false, false) => 1,
        }
    }

    /// Whether this is a whole multiple of `step` times ten to the power of `step_power`.
    pub(crate) fn is_multiple_of(&self, step: &BigUint, step_power: i64) -> bool {
        if self.is_zero() {
            return true;
        }
        // Where the step is of the higher power of ten, the zeros that end the value make up for
        // it.
        let spare = self.power - step_power;
        let dropped = (-spare).max(0);
        if dropped > self.trailing_zeros() {
            return false;
        }
        let digits: Vec<u8> = self
            .digits
            .clone()
            .take((self.count - dropped) as usize)
            .collect();
        let mut rest =
            BigUint::parse_bytes(&digits, 10).expect("a value that is not zero has digits") % step;
        if spare > 0 {
            // Ten to this power is taken modulo the step, and never written out.
            rest = rest * BigUint::from(10u8).modpow(&BigUint::from(spare as u64), step) % step;
        }
        rest == BigUint::default()
    }
}

/// The exact value of a hexadecimal float: a significand times a power of two.
///
/// The power of two may be as far as an exponent is written, so it is written out only where it is
/// near the size of a bound.
pub(crate) struct ExactBinary {
    pub(crate) negative: bool,
    pub(crate) significand: BigUint,
    pub(crate) power: i64,
}

impl ExactBinary {
    /// Compares this with a bound: an integer times ten to the power of `power`.
    pub(crate) fn compare(&self, negative: bool, digits: &BigUint, power: i64) -> Ordering {
        // A bound that is not zero lies between two to the power of this and one over it.
        const FAR: i64 = 4 * (BOUND_DIGITS as i64 + BOUND_EXPONENT);
        let signum = |negative, magnitude: &BigUint| match (magnitude.bits(), negative) {
            (0, _) => 0,
            (_, true) => -1,
            (_, false) => 1,
        };
        let sign: i8 = signum(self.negative, &self.significand);
        let order = sign.cmp(&signum(negative, digits));
        if order.is_ne() || sign == 0 {
            return order;
        }
        let size = self.significand.bits() as i64 + self.power;
        let order = if size > FAR {
            Ordering::Greater
        } else if size < -FAR {
            Ordering::Less
        } else {
            // Each side is multiplied by the powers that the other divides by.
            let value = &self.significand << self.power.max(0);
            let bound = digits << (-self.power).max(0);
            (value * power_of(10, -power)).cmp(&(bound * power_of(10, power)))
        };
        if self.negative {
            order.reverse()
        } else {
            order
        }
    }

    /// Whether this is a whole multiple of `step` times ten to the power of `step_power`.
    ///
    /// It is where the twos of the step divide it and the rest of the step does, since the two have
    /// no factor in common. So the power of two is counted and never written out.
    pub(crate) fn is_multiple_of(&self, step: &BigUint, step_power: i64) -> bool {
        let twos = |of: &BigUint| of.trailing_zeros().unwrap_or(0);
        let (value_twos, step_twos) = (twos(&self.significand), twos(step));
        let value = &self.significand >> value_twos;
        if value == BigUint::default() {
            return true;
        }
        if value_twos as i64 + self.power < step_twos as i64 + step_power {
            return false;
        }
        let step = step >> step_twos;
        if step_power > 0 {
            // A five is more than two bits, so a step of this many fives is past the value.
            if 2 * step_power as u64 > value.bits() {
                return false;
            }
            value % (step * power_of(5, step_power)) == BigUint::default()
        } else {
            value * power_of(5, -step_power) % step == BigUint::default()
        }
    }
}

/// `base` to this power, or one where the power is below zero.
fn power_of(base: u8, power: i64) -> BigUint {
    BigUint::from(base).pow(power.max(0) as u32)
}
