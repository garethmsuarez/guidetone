//! The rules, one per file, each with its before/after tests.

mod backdoor;
mod chromatic_approach;
mod coltrane;
mod extensions;
mod passing_diminished;
mod related_ii;
mod tritone_sub;

pub use backdoor::Backdoor;
pub use chromatic_approach::ChromaticApproach;
pub use coltrane::Coltrane;
pub use extensions::Extensions;
pub use passing_diminished::PassingDiminished;
pub use related_ii::RelatedIi;
pub use tritone_sub::TritoneSub;

use crate::analysis::{IiVUnit, UnitKind};

use super::Context;

/// ii–V–I units into a major chord that touch the selection.
pub(crate) fn selected_major_cadences<'a>(
    cx: &'a Context<'_>,
) -> impl Iterator<Item = (&'a IiVUnit, usize)> + 'a {
    cx.analysis.units.iter().filter_map(move |u| {
        let i = u.i?;
        let touched = u.ii.into_iter().chain(u.v.iter().copied()).chain([i]);
        let selected = touched.into_iter().any(|x| cx.is_selected(x));
        (u.kind == UnitKind::Standard && selected && cx.family(i).is_stable_major())
            .then_some((u, i))
    })
}

/// The ii a dominant would have: a 5th above its root, half-diminished before a minor
/// target.
pub(crate) fn ii_suffix(minor_target: bool) -> &'static str {
    if minor_target { "m7b5" } else { "m7" }
}

/// Whether the chord before `index` is already the ii of the dominant at `index`.
pub(crate) fn has_ii(cx: &Context<'_>, index: usize) -> bool {
    cx.previous(index).is_some_and(|p| {
        cx.family(p).is_ii()
            && crate::analysis::key::semitones_above(
                cx.symbol(p).root,
                cx.symbol(index).root.pitch_class(),
            ) == 5
    })
}
