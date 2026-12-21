//! iReal Pro's chart obfuscation.
//!
//! An `irealb://` chart is prefixed with `1r34LbKcu7`, then shuffled in 50-character
//! blocks: in each block, characters 0–4 swap with 49–45 and 10–23 with 39–26. A block
//! is shuffled only if at least 2 characters follow it. Then three common runs are
//! abbreviated: `XyQ` for three empty cells, `LZ` for ` |` and `Kcl` for `| x` (a bar
//! that repeats the one before).
//!
//! The shuffle is its own inverse, so [`scramble`] and [`unscramble`] share it.

/// What every obfuscated chart starts with.
pub const PREFIX: &str = "1r34LbKcu7";

/// The readable chart from an obfuscated one (without [`PREFIX`]).
pub fn unscramble(s: &str) -> String {
    expand(&shuffle(s))
}

/// Spells out the abbreviations, for a chart that isn't shuffled (`irealbook://`).
pub fn expand(s: &str) -> String {
    s.replace("XyQ", "   ")
        .replace("LZ", " |")
        .replace("Kcl", "| x")
}

/// The obfuscated chart (without [`PREFIX`]) from one that already uses the
/// abbreviations. Inverse of [`unscramble`] for such text.
pub fn scramble(s: &str) -> String {
    shuffle(s)
}

fn shuffle(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut rest = &chars[..];
    while rest.len() > 51 {
        let (block, tail) = rest.split_at(50);
        let mut swapped = block.to_vec();
        for i in (0..5).chain(10..24) {
            swapped[i] = block[49 - i];
            swapped[49 - i] = block[i];
        }
        out.extend(swapped);
        rest = tail;
    }
    out.extend(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn short_charts_are_not_shuffled() {
        assert_eq!(unscramble("C7XyQ|F7LZ"), "C7   |F7 |");
        assert_eq!(unscramble("Kcl"), "| x");
    }

    #[test]
    fn blocks_swap_their_ends_and_middles() {
        let s: String = ('!'..).take(52).collect();
        let shuffled: Vec<char> = shuffle(&s).chars().collect();
        let original: Vec<char> = s.chars().collect();
        assert_eq!(shuffled[0], original[49]);
        assert_eq!(shuffled[4], original[45]);
        assert_eq!(shuffled[5], original[5], "5–9 stay");
        assert_eq!(shuffled[10], original[39]);
        assert_eq!(shuffled[24], original[24], "24–25 stay");
        assert_eq!(&shuffled[50..], &original[50..], "the tail stays");
        // With only 51 characters there is nothing after the block to justify a shuffle.
        let s51: String = s.chars().take(51).collect();
        assert_eq!(shuffle(&s51), s51);
    }

    proptest! {
        #[test]
        fn shuffle_is_its_own_inverse(s in "[ -~]{0,300}") {
            prop_assert_eq!(scramble(&scramble(&s)), s);
        }
    }
}
