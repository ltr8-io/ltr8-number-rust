use core::cmp::Ordering;
use core::iter;

use alloc::vec::Vec;
use bigdecimal::num_bigint::BigUint;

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
