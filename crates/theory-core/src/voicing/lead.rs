//! Voice leading: how far the hands move between two voicings.

/// How far the notes move from `from` to `to`, in semitones: each note's distance to the
/// nearest note of the other voicing, summed both ways and halved. Moving one voice by
/// a step costs about 1-2; adding or dropping a voice costs its distance to the nearest
/// remaining note. Zero for the same voicing.
pub fn voice_leading_distance(from: &[u8], to: &[u8]) -> u32 {
    fn nearest(note: u8, others: &[u8]) -> u32 {
        others
            .iter()
            .map(|&o| u32::from(note.abs_diff(o)))
            .min()
            .unwrap_or(0)
    }
    if from.is_empty() || to.is_empty() {
        return 0;
    }
    let there: u32 = to.iter().map(|&n| nearest(n, from)).sum();
    let back: u32 = from.iter().map(|&n| nearest(n, to)).sum();
    (there + back).div_ceil(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances() {
        assert_eq!(voice_leading_distance(&[60, 64, 67], &[60, 64, 67]), 0);
        // Dm7 (F A C E) to G7 (F A B E): one voice down a half step.
        assert_eq!(
            voice_leading_distance(&[53, 57, 60, 64], &[53, 57, 59, 64]),
            1
        );
        // The same chord an octave up is far.
        assert!(voice_leading_distance(&[48, 52, 55], &[60, 64, 67]) >= 18);
        assert_eq!(voice_leading_distance(&[], &[60]), 0);
    }
}
