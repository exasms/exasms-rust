//! Money in satang.

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, Sub};

use serde::{Deserialize, Serialize};

/// An amount of money in satang: `100` is 1 THB.
///
/// ExaSMS never uses fractions of a satang, so an `i64` is exact. Keep money
/// in this type and convert to baht only to show it.
///
/// ```
/// use exasms::Satang;
///
/// let price = Satang(35);
/// assert_eq!((price + Satang(150_000)).to_string(), "1500.35");
/// assert_eq!(Satang::from_baht(12), Satang(1200));
/// assert_eq!(Satang(-5).as_baht_string(), "-0.05");
/// ```
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Satang(pub i64);

impl Satang {
    /// Zero.
    pub const ZERO: Satang = Satang(0);

    /// Whole baht in satang.
    pub const fn from_baht(baht: i64) -> Satang {
        Satang(baht * 100)
    }

    /// The amount in baht with two decimals, without a currency sign or
    /// thousands separators, for example `1500.35`.
    pub fn as_baht_string(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        format!("{sign}{}.{:02}", abs / 100, abs % 100)
    }
}

impl fmt::Display for Satang {
    /// Prints [`Satang::as_baht_string`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.as_baht_string())
    }
}

impl Add for Satang {
    type Output = Satang;
    fn add(self, rhs: Satang) -> Satang {
        Satang(self.0 + rhs.0)
    }
}

impl Sub for Satang {
    type Output = Satang;
    fn sub(self, rhs: Satang) -> Satang {
        Satang(self.0 - rhs.0)
    }
}

impl Sum for Satang {
    fn sum<I: Iterator<Item = Satang>>(iter: I) -> Satang {
        Satang(iter.map(|s| s.0).sum())
    }
}

impl From<i64> for Satang {
    fn from(value: i64) -> Satang {
        Satang(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_baht_with_two_decimals() {
        assert_eq!(Satang(0).to_string(), "0.00");
        assert_eq!(Satang(5).to_string(), "0.05");
        assert_eq!(Satang(150_000).to_string(), "1500.00");
        assert_eq!(Satang(-150).to_string(), "-1.50");
        assert_eq!(Satang(i64::MIN).as_baht_string(), "-92233720368547758.08");
        assert_eq!(format!("{:>8}", Satang(35)), "    0.35");
    }

    #[test]
    fn is_a_plain_integer_on_the_wire() {
        assert_eq!(serde_json::to_string(&Satang(35)).unwrap(), "35");
        assert_eq!(
            serde_json::from_str::<Satang>("150000").unwrap(),
            Satang(150_000)
        );
        assert!(serde_json::from_str::<Satang>("1.5").is_err());
    }

    #[test]
    fn adds_and_sums() {
        assert_eq!(
            [Satang(1), Satang(2), Satang(3)]
                .into_iter()
                .sum::<Satang>(),
            Satang(6)
        );
        assert_eq!(Satang(10) - Satang(15), Satang(-5));
    }
}
