//! Note names, pitch classes and pitch-class sets.

use std::fmt;

use crate::interval::Interval;

/// A natural note letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Letter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl Letter {
    /// All letters in scale order from C.
    pub const ALL: [Letter; 7] = [
        Letter::C,
        Letter::D,
        Letter::E,
        Letter::F,
        Letter::G,
        Letter::A,
        Letter::B,
    ];

    /// Position in the C-based letter cycle (C = 0 … B = 6).
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// The letter at `index` steps above C, wrapping every 7.
    pub const fn from_index(index: u8) -> Letter {
        Self::ALL[(index % 7) as usize]
    }

    /// Pitch class of the natural (unaltered) letter.
    pub const fn natural_pitch_class(self) -> u8 {
        match self {
            Letter::C => 0,
            Letter::D => 2,
            Letter::E => 4,
            Letter::F => 5,
            Letter::G => 7,
            Letter::A => 9,
            Letter::B => 11,
        }
    }

    /// Parses an upper-case letter `A`–`G`.
    pub const fn from_char(c: char) -> Option<Letter> {
        match c {
            'C' => Some(Letter::C),
            'D' => Some(Letter::D),
            'E' => Some(Letter::E),
            'F' => Some(Letter::F),
            'G' => Some(Letter::G),
            'A' => Some(Letter::A),
            'B' => Some(Letter::B),
            _ => None,
        }
    }

    /// The upper-case character for this letter.
    pub const fn as_char(self) -> char {
        match self {
            Letter::C => 'C',
            Letter::D => 'D',
            Letter::E => 'E',
            Letter::F => 'F',
            Letter::G => 'G',
            Letter::A => 'A',
            Letter::B => 'B',
        }
    }
}

/// One of the 12 pitch classes, `0` = C … `11` = B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PitchClass(u8);

impl PitchClass {
    /// The pitch class `semitones` above C (any integer; wraps mod 12).
    pub const fn new(semitones: i32) -> Self {
        Self(semitones.rem_euclid(12) as u8)
    }

    /// The value in `0..12`.
    pub const fn value(self) -> u8 {
        self.0
    }
}

/// A spelled note: a letter plus an accidental (`-1` = ♭, `+1` = ♯, `±2` = double).
///
/// Spelling matters: `D#` and `Eb` share a pitch class but are different names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteName {
    pub letter: Letter,
    pub accidental: i8,
}

impl NoteName {
    pub const fn new(letter: Letter, accidental: i8) -> Self {
        Self { letter, accidental }
    }

    pub const fn pitch_class(self) -> PitchClass {
        PitchClass::new(self.letter.natural_pitch_class() as i32 + self.accidental as i32)
    }

    /// The note `interval` above this one, spelled by interval: the letter moves by the
    /// interval's number, the accidental makes up the semitones. So a minor 7th above C is
    /// `Bb` (never `A#`) and a diminished 7th above C is `Bbb`.
    pub fn transpose(self, interval: Interval) -> NoteName {
        let letter = Letter::from_index(self.letter.index() + (interval.number() - 1) % 7);
        let target = self.pitch_class().value() as i32 + interval.semitones();
        let mut accidental = (target - letter.natural_pitch_class() as i32).rem_euclid(12);
        if accidental > 6 {
            accidental -= 12;
        }
        NoteName::new(letter, accidental as i8)
    }
}

/// ASCII spelling: `C`, `F#`, `Bb`, `G##`, `Bbb`.
impl fmt::Display for NoteName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.letter.as_char())?;
        let sign = if self.accidental > 0 { '#' } else { 'b' };
        for _ in 0..self.accidental.unsigned_abs() {
            write!(f, "{sign}")?;
        }
        Ok(())
    }
}

/// A set of pitch classes, stored as a 12-bit mask (bit 0 = C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PitchClassSet(u16);

impl PitchClassSet {
    pub const fn new() -> Self {
        Self(0)
    }

    /// The raw 12-bit mask (bit `n` set = pitch class `n` present).
    pub const fn bits(self) -> u16 {
        self.0
    }

    pub fn insert(&mut self, pc: PitchClass) {
        self.0 |= 1 << pc.value();
    }

    pub const fn contains(self, pc: PitchClass) -> bool {
        self.0 & (1 << pc.value()) != 0
    }

    pub const fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Pitch classes in ascending order from C.
    pub fn iter(self) -> impl Iterator<Item = PitchClass> {
        (0..12)
            .map(PitchClass::new)
            .filter(move |&pc| self.contains(pc))
    }
}

impl FromIterator<PitchClass> for PitchClassSet {
    fn from_iter<I: IntoIterator<Item = PitchClass>>(iter: I) -> Self {
        let mut set = Self::new();
        for pc in iter {
            set.insert(pc);
        }
        set
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: NoteName = NoteName::new(Letter::C, 0);

    #[test]
    fn pitch_classes_wrap() {
        assert_eq!(NoteName::new(Letter::C, -1).pitch_class().value(), 11);
        assert_eq!(NoteName::new(Letter::B, 1).pitch_class().value(), 0);
        assert_eq!(NoteName::new(Letter::E, 1).pitch_class().value(), 5);
    }

    #[test]
    fn transpose_spells_by_interval() {
        let cases = [
            (C, Interval::new(3, -1), "Eb"),
            (C, Interval::new(7, -2), "Bbb"),
            (C, Interval::new(9, 1), "D#"),
            (C, Interval::new(11, 1), "F#"),
            (C, Interval::new(13, -1), "Ab"),
            (NoteName::new(Letter::F, 1), Interval::new(9, 1), "G##"),
            (NoteName::new(Letter::B, -1), Interval::new(7, -1), "Ab"),
            (NoteName::new(Letter::E, -1), Interval::new(11, 1), "A"),
            (NoteName::new(Letter::D, -1), Interval::new(3, 0), "F"),
        ];
        for (root, interval, expected) in cases {
            assert_eq!(
                root.transpose(interval).to_string(),
                expected,
                "{root} + {interval}"
            );
        }
    }

    #[test]
    fn set_operations() {
        let set: PitchClassSet = [0, 4, 7, 12].into_iter().map(PitchClass::new).collect();
        assert_eq!(set.len(), 3);
        assert!(set.contains(PitchClass::new(4)));
        assert!(!set.contains(PitchClass::new(5)));
        assert_eq!(set.bits(), 0b1001_0001);
        assert_eq!(
            set.iter().map(PitchClass::value).collect::<Vec<_>>(),
            [0, 4, 7]
        );
    }
}
