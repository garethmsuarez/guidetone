//! Reading an unscrambled iReal Pro chart into bars.
//!
//! The chart is a run of cells and markers:
//! - **Bar lines:** `|`; `[` `]` double bars; `{` `}` repeats; `Z` the final bar.
//! - **Cells:** a chord takes one cell, and so does each space or `p` (a slash) after
//!   it, so `C7 F7 ` is two chords of two cells each. `,` separates without taking a
//!   cell. A chord lasts until the next one, and the bar's cells share its beats.
//! - **Bar symbols:** `x` repeats the bar before; `r` repeats the two bars before (the
//!   bar after it is left empty); `n` is N.C.
//! - **Markers** before a bar's chords: `*A` rehearsal mark (`*i` intro, `*V` verse),
//!   `T44` time signature (`T12` is 12/8), `N1` 1st ending.
//! - **Ignored:** `<staff text>` (reported), `S` segno and `Q` coda (reported), `f`
//!   fermata, `Y` spacing, `s`/`l` small and large chords, `U` (end of the player's
//!   chorus), and `(Db7)` alternate chords over a chord.
//!
//! Empty cells only (a bar of spaces) is an empty bar, except straight after a closing
//! bar line (`]`, `}`, `Z`): there it is just layout, such as the gap before a 2nd
//! ending that lines it up under the 1st.

use super::symbol::IRealChord;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Chord(IRealChord),
    /// A space or slash: the chord before goes on.
    Empty,
    RepeatOne,
    RepeatTwo,
    NoChord,
}

/// A bar as written, before repeats and beats are worked out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawBar {
    /// Rehearsal mark starting here: `A`, `i`, `V`.
    pub mark: Option<char>,
    pub repeat_start: bool,
    pub repeat_end: bool,
    /// `N1` → 1. `N0` (an unnumbered ending) counts as the next number.
    pub ending: Option<u32>,
    /// Time signature from here on: `(3, 4)`.
    pub time: Option<(u32, u32)>,
    pub cells: Vec<Cell>,
    /// Staff text in the bar.
    pub texts: Vec<String>,
    /// 1-based, counting bars as written.
    pub number: usize,
}

/// What the chart holds: its bars, and whether it has segno or coda signs.
#[derive(Debug, Default)]
pub struct Chart {
    pub bars: Vec<RawBar>,
    pub signs: bool,
}

pub fn read(chart: &str) -> Chart {
    let chars: Vec<char> = chart.chars().collect();
    let mut r = Reader::default();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '|' => r.close(false, false),
            '[' | '{' => {
                r.close(false, false);
                r.pending.repeat_start |= c == '{';
            }
            ']' | 'Z' => r.close(true, false),
            '}' => r.close(true, true),
            ' ' | 'p' => r.cur.cells.push(Cell::Empty),
            'x' => r.cur.cells.push(Cell::RepeatOne),
            'r' => r.cur.cells.push(Cell::RepeatTwo),
            'n' => r.cur.cells.push(Cell::NoChord),
            '*' => {
                if let Some(&m) = chars.get(i + 1) {
                    r.pending.mark = Some(m);
                    i += 1;
                }
            }
            'T' => {
                if let (Some(a), Some(b)) = (digit(&chars, i + 1), digit(&chars, i + 2)) {
                    r.pending.time = Some(if (a, b) == (1, 2) { (12, 8) } else { (a, b) });
                    i += 2;
                }
            }
            'N' => {
                if let Some(n) = digit(&chars, i + 1) {
                    let n = if n == 0 { r.endings + 1 } else { n };
                    r.endings = n;
                    r.pending.ending = Some(n);
                    i += 1;
                }
            }
            '<' => {
                let end = chars[i..]
                    .iter()
                    .position(|&c| c == '>')
                    .map_or(chars.len(), |p| i + p);
                let text: String = chars[i + 1..end].iter().collect();
                if !text.trim().is_empty() {
                    r.cur.texts.push(text.trim().to_owned());
                }
                i = end;
            }
            'S' | 'Q' => r.signs = true,
            'A'..='G' | 'W' => {
                let (chord, next) = chord(&chars, i);
                r.cur.cells.push(Cell::Chord(chord));
                i = next;
                continue;
            }
            _ => {} // `,` `f` `Y` `U` `s` `l` and anything unknown
        }
        i += 1;
    }
    r.close(true, false);
    Chart {
        bars: r.bars,
        signs: r.signs,
    }
}

fn digit(chars: &[char], i: usize) -> Option<u32> {
    chars.get(i).and_then(|c| c.to_digit(10))
}

/// Reads the chord starting at `i`; returns it and the index after it.
fn chord(chars: &[char], i: usize) -> (IRealChord, usize) {
    let at = |j: usize| chars.get(j).copied();
    let word = |j: usize, w: &str| w.chars().enumerate().all(|(k, c)| at(j + k) == Some(c));
    let mut j = i + 1;
    let mut root = chars[i].to_string();
    if let Some(a @ ('b' | '#')) = at(j) {
        root.push(a);
        j += 1;
    }
    let start = j;
    loop {
        match at(j) {
            Some(c) if c.is_ascii_digit() || "^-hob#+".contains(c) => j += 1,
            _ if word(j, "sus") || word(j, "add") || word(j, "alt") => j += 3,
            _ => break,
        }
    }
    let quality: String = chars[start..j].iter().collect();
    let mut bass = None;
    if at(j) == Some('/') && matches!(at(j + 1), Some('A'..='G')) {
        let mut b = chars[j + 1].to_string();
        j += 2;
        if let Some(a @ ('b' | '#')) = at(j) {
            b.push(a);
            j += 1;
        }
        bass = Some(b);
    }
    if at(j) == Some('(') {
        // An alternate chord, drawn small above: not part of the harmony.
        j = chars[j..]
            .iter()
            .position(|&c| c == ')')
            .map_or(chars.len(), |p| j + p + 1);
    }
    (
        IRealChord {
            root,
            quality,
            bass,
        },
        j,
    )
}

#[derive(Default)]
struct Reader {
    bars: Vec<RawBar>,
    /// The bar being read.
    cur: RawBar,
    /// Markers waiting for the next bar with something in it.
    pending: RawBar,
    /// The last bar line closed a passage (`]`, `}`, `Z`), so spaces after it are layout.
    after_close: bool,
    /// Endings numbered so far, for `N0`.
    endings: u32,
    signs: bool,
}

impl Reader {
    fn close(&mut self, closing: bool, repeat_end: bool) {
        let cur = std::mem::take(&mut self.cur);
        let content = cur.cells.iter().any(|c| *c != Cell::Empty);
        let blank = !cur.cells.is_empty() && !content;
        if content || (blank && !self.after_close) {
            let pending = std::mem::take(&mut self.pending);
            let mut texts = pending.texts;
            texts.extend(cur.texts);
            self.bars.push(RawBar {
                mark: pending.mark,
                repeat_start: pending.repeat_start,
                repeat_end,
                ending: pending.ending,
                time: pending.time,
                cells: cur.cells,
                texts,
                number: self.bars.len() + 1,
            });
            self.after_close = closing;
        } else {
            self.pending.texts.extend(cur.texts);
            if repeat_end && let Some(last) = self.bars.last_mut() {
                // `}` after a bar line, closing nothing new: the repeat ends at that bar.
                last.repeat_end = true;
            }
            self.after_close |= closing;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbols(bar: &RawBar) -> Vec<String> {
        bar.cells
            .iter()
            .map(|c| match c {
                Cell::Chord(c) => c.symbol(),
                Cell::Empty => "_".into(),
                Cell::RepeatOne => "x".into(),
                Cell::RepeatTwo => "r".into(),
                Cell::NoChord => "n".into(),
            })
            .collect()
    }

    fn bars(chart: &str) -> Vec<Vec<String>> {
        read(chart).bars.iter().map(symbols).collect()
    }

    #[test]
    fn cells_and_bar_lines() {
        assert_eq!(
            bars("[T44C^7   |D-7 G7 |Bh7,E7b9,A-7,D7/F# | x |n   Z"),
            [
                &["Cmaj7", "_", "_", "_"][..],
                &["Dm7", "_", "G7", "_"],
                &["Bm7b5", "E7b9", "Am7", "D7/F#", "_"],
                &["_", "x", "_"],
                &["n", "_", "_", "_"],
            ]
        );
    }

    #[test]
    fn chord_words_alternates_and_size_marks() {
        assert_eq!(
            bars("|C7sus G13susadd9 |F7alt(Db7) sBb-^7/A lW/G|"),
            [
                &["C7sus", "_", "G13susadd9", "_"][..],
                &["F7alt", "_", "BbmMaj7/A", "_", "W/G"]
            ]
        );
    }

    #[test]
    fn markers_go_to_the_next_bar_with_something_in_it() {
        let chart = read("*A{T34C7   |F7   }    |N2*B[G7 <Fine>  ]Q");
        let b = &chart.bars;
        assert_eq!(b.len(), 3, "the spaces after `}}` are layout, not a bar");
        assert_eq!(
            (b[0].mark, b[0].repeat_start, b[0].time),
            (Some('A'), true, Some((3, 4)))
        );
        assert!(b[1].repeat_end);
        assert_eq!((b[2].mark, b[2].ending), (Some('B'), Some(2)));
        assert_eq!(b[2].texts, ["Fine"]);
        assert_eq!(b.iter().map(|b| b.number).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(chart.signs);
        assert_eq!(read("T12C7").bars[0].time, Some((12, 8)));
    }

    #[test]
    fn blank_bars() {
        // Between plain bar lines, spaces are an empty bar; `|}` ends the repeat on the
        // bar before.
        let chart = read("{C7   |   |F7   |}");
        assert_eq!(chart.bars.len(), 3);
        assert_eq!(chart.bars[1].cells, [Cell::Empty, Cell::Empty, Cell::Empty]);
        assert!(chart.bars[2].repeat_end);
    }

    #[test]
    fn unnumbered_endings_count_on() {
        let chart = read("{C7 |N1F7 }|N0G7 ]");
        assert_eq!(chart.bars[1].ending, Some(1));
        assert_eq!(chart.bars[2].ending, Some(2));
    }
}
