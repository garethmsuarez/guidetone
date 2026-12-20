//! Chord-event ids.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Stable id of a chord event, unique within its song: 8 characters from `[a-z0-9]`,
/// e.g. `k3f9x2qa`. Other ids are accepted on load (see [`is_well_formed`](Self::is_well_formed))
/// so a hand-edited file still opens; validation reports them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(transparent)]
pub struct ChordId(String);

const ALPHABET: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";

impl ChordId {
    pub const LEN: usize = 8;

    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Builds a well-formed id from 8 random bytes. The caller supplies the entropy
    /// (`getrandom`, `crypto.getRandomValues`, …), which keeps this crate wasm-clean.
    /// About 2.8e12 possible ids, so collisions within one song are negligible.
    pub fn from_random_bytes(bytes: [u8; Self::LEN]) -> Self {
        Self(
            bytes
                .iter()
                .map(|b| char::from(ALPHABET[usize::from(b % 36)]))
                .collect(),
        )
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// True for the generated form: exactly 8 chars of `[a-z0-9]`.
    pub fn is_well_formed(&self) -> bool {
        self.0.len() == Self::LEN && self.0.bytes().all(|b| ALPHABET.contains(&b))
    }
}

impl fmt::Display for ChordId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_are_well_formed() {
        for seed in 0..=255u8 {
            let id = ChordId::from_random_bytes([seed; 8].map(|b| b.wrapping_mul(37)));
            assert!(id.is_well_formed(), "{id}");
        }
        assert_eq!(
            ChordId::from_random_bytes([0, 1, 25, 26, 35, 36, 255, 7]).as_str(),
            "abz09adh"
        );
    }

    #[test]
    fn well_formedness() {
        assert!(ChordId::new("k3f9x2qa").is_well_formed());
        assert!(!ChordId::new("K3F9X2QA").is_well_formed());
        assert!(!ChordId::new("short").is_well_formed());
        assert!(!ChordId::new("").is_well_formed());
        assert!(!ChordId::new("k3f9x2q-").is_well_formed());
    }
}
