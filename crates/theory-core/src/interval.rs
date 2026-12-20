//! Diatonic intervals, as used to describe chord tones.

use std::fmt;

/// An interval named the way chord symbols name tones: a number (1 = root, 3 = third,
/// 9 = ninth, …) plus an alteration relative to the major or perfect interval of that number.
///
/// `Interval::new(3, -1)` is a minor third; `Interval::new(7, -2)` a diminished seventh;
/// `Interval::new(11, 1)` a sharp eleventh. Ordering is by number, then alteration, which
/// is the order chord tones are listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Interval {
    number: u8,
    alteration: i8,
}

impl Interval {
    pub const ROOT: Interval = Interval::new(1, 0);

    /// # Panics
    /// If `number` is 0 (intervals are 1-based).
    pub const fn new(number: u8, alteration: i8) -> Self {
        assert!(number >= 1, "interval numbers start at 1");
        Self { number, alteration }
    }

    pub const fn number(self) -> u8 {
        self.number
    }

    pub const fn alteration(self) -> i8 {
        self.alteration
    }

    /// Size in semitones, e.g. 3 for a minor third, 14 for a ninth.
    pub const fn semitones(self) -> i32 {
        const MAJOR_OR_PERFECT: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
        let steps = (self.number - 1) as usize;
        MAJOR_OR_PERFECT[steps % 7] + 12 * (steps / 7) as i32 + self.alteration as i32
    }
}

/// Chord-symbol style: `3`, `b3`, `#11`, `bb7`.
impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.alteration > 0 { '#' } else { 'b' };
        for _ in 0..self.alteration.unsigned_abs() {
            write!(f, "{sign}")?;
        }
        write!(f, "{}", self.number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semitones() {
        let cases = [
            ((1, 0), 0),
            ((3, -1), 3),
            ((3, 0), 4),
            ((5, -1), 6),
            ((5, 1), 8),
            ((7, -2), 9),
            ((7, -1), 10),
            ((7, 0), 11),
            ((9, -1), 13),
            ((9, 0), 14),
            ((11, 1), 18),
            ((13, -1), 20),
            ((13, 0), 21),
        ];
        for ((n, a), st) in cases {
            assert_eq!(Interval::new(n, a).semitones(), st, "{n}/{a}");
        }
    }

    #[test]
    fn display() {
        assert_eq!(Interval::new(3, -1).to_string(), "b3");
        assert_eq!(Interval::new(7, -2).to_string(), "bb7");
        assert_eq!(Interval::new(11, 1).to_string(), "#11");
        assert_eq!(Interval::ROOT.to_string(), "1");
    }
}
