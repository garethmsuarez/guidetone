# kord evaluation

> **Decision (2026-12-19): write our own parser, using kord as a reference.** kord is not a
> dependency. The parser lives in `crates/theory-core/src/chord/`, and the §2 grammar table
> is its acceptance test (`chord::parse::tests::grammar_table`).

**Question:** should `guidetone-theory-core` depend on [`kord`](https://github.com/twitchax/kord)
for chord parsing, or write its own parser using kord as a reference?

**Recommendation: write our own parser. Keep kord as a reference and a cross-check, not as a
dependency.** The rest of this document gives the reasons.

Evaluated: 2026-12-19, kord `0.8.1` (latest on crates.io), repo HEAD `ac38b68`
(2026-11-30), with rustc 1.100.0 stable.

## 1. Does it build on stable?

**No.** The crate root enables three nightly features no matter which Cargo features are
selected:

```rust
// kord/src/lib.rs
#![feature(generic_const_exprs)]
#![feature(specialization)]
#![feature(coverage_attribute)]
```

The repo pins `nightly-2026-11-18` in `rust-toolchain.toml`. A stable build of the library
alone (`--no-default-features --lib`) fails at once:

```
error[E0554]: `#![feature]` may not be used on the stable release channel
  --> kord/src/lib.rs:80:1
80 | #![feature(generic_const_exprs)]
```

**The nightly dependency is shallow.** I made a scratch copy, deleted the three `#![feature]`
lines and the `#[coverage(off)]` attributes (about 10 files), and the chord core then built on
stable. It also built for `wasm32-unknown-unknown`. The core doesn't use `specialization` or
`generic_const_exprs`. Even so, depending on it would mean either running nightly, which
CLAUDE.md rules out, or maintaining a patched fork. The upstream pin also tracks recent
nightlies, so the gap won't close by itself.

**Dependency weight.** With `default-features = false`, the dependencies are `pest`,
`pest_derive`, `anyhow`, `paste` and `serde_json`, which is light. The defaults pull in a
CLI, audio (`rodio`, `cpal`, `symphonia`) and ML (`burn`). Those are all behind features we
would turn off.

## 2. Parser coverage against the CLAUDE.md grammar

The grammar is a PEG in `kord/chord.pest`, roughly:
`note (maj7|m|-|+|o|dim|ø)? (maj7|7|9|11|13)? ("("* modifier ")"*)* ("/" note)? ("@" octave)? ("^" inversion)? "!"?`
where a modifier is one of `sus2 sus4 add2 add4 add6 6 b5 #5 add9 b9 #9 add11 b11 #11 add13 b13 #13`.

I ran 55 sample symbols through `Chord::parse` (stable-patched build).

| CLAUDE.md grammar item | kord | Evidence |
|---|---|---|
| Root + `#`/`b`, double accidentals | ✅ | `Bb7`, `F♯m7`; `𝄪`/`𝄫` too |
| `maj` as a quality | ❌ only the literal `maj7` | `Cmaj` ✗, **`Cmaj9` ✗**, `Cmaj7` ✓ |
| `m` / `-` minor | ✅ | `Cm7`, `C-7` |
| `min`, `mi` | ❌ | `Cmin7` ✗, `Cmi7` ✗ |
| `dim` / `o` | ✅ | `Cdim7`, `Co7` (but named `Cdim`) |
| `aug` | ❌ only `+` | `Caug` ✗, `C+`, `C+7`, `C7#5` ✓ |
| `ø` | ✅ | `Cø`, `Cø7`, `Cm7b5` → C E♭ G♭ B♭ |
| `sus` | ⚠️ `sus2`/`sus4` only | `Csus` ✗, `C7sus4` ✓, `C9sus4` ✓ |
| 6 / 7 / 9 / 11 / 13 | ⚠️ | `C6`, `C9`, `C11`, `C13`, `Cm9` ✓. **`C69` ✗, `C6/9` ✗** |
| Minor-major 7 | ❌ | `CmMaj7` ✗, `Cm(maj7)` ✗. The quality exists internally |
| Alterations b5 #5 b9 #9 #11 b13 | ✅ | `C7b9`, `C7#9b13`, `Ebmaj7#11` (→ A♮, spelled right) |
| `add` | ✅ | `Cadd9`, `Cmadd9` |
| `alt` | ❌ | `C7alt` ✗ |
| Parenthesized lists | ⚠️ one item per paren | `C7(b9)(#11)` ✓, **`C7(b9,#11)` ✗** |
| Slash bass | ✅ | `C/E`, `Dbmaj7/F` |
| Unicode ♭ ♯ | ✅ | `B♭7` |
| Unicode Δ | ❌ | `CΔ7` ✗, `CΔ` ✗ |
| Unicode ° | ❌ | `C°7` ✗ |
| Unicode ø | ✅ | |

The ❌ rows are everyday lead-sheet and iReal Pro spellings: `Δ`, `maj9`, `6/9`, `alt`,
`°7`, `-Δ7`, `(b9,#11)`. iReal Pro import alone would hit most of them.

**Semantic problems I saw** (separate from grammar gaps):

- `C13(#11)` → `C E G B♭ D F F♯ A`. The natural 11 isn't removed when #11 is added.
- `Co7`/`Cdim7` print back as `Cdim`, even though the pitches are the dim7 chord. Symbols
  don't round-trip.
- `C/E` → `E C E G`. The bass note is duplicated in the pitch list.
- Parse errors are just a pest position (`--> 1:3`), with no message saying what was
  expected. We'll want useful errors in the chart editor.
- Errors are `anyhow`. CLAUDE.md requires typed `thiserror` errors at our crate boundary.

**What kord does well**, and is worth borrowing:

- Correct enharmonic spelling from intervals: `Co7` → `B𝄫`, `Ebmaj7#11` → `A`,
  `C7#9` → `D♯`. That is the "spelled notes" requirement in CLAUDE.md.
- An interval-based chord model (`known_chord.rs`, `interval.rs`, `note.rs`). Its
  `KnownChord` categories (Dominant, HalfDiminished, DominantFlat9, …) are close to the
  "extensions by function" we need.
- Scales and modes (melodic and harmonic minor modes, altered, diminished), useful later for
  chord-scale suggestions.
- `^n` inversion syntax, which is a nice idea for the text format later.

## 3. License

**MIT** (`LICENSE`, © 2022 Aaron Roney; `Cargo.toml` `license = "MIT"`). It is compatible
with whatever license we choose. We can depend on it, copy or adapt code (for example the
interval and spelling tables), or port its tests, as long as we keep the copyright notice and
licence text for any substantial portion we copy. If we adapt code, add a `THIRD_PARTY.md` or
a header attribution in the files concerned.

## 4. Maintenance

The project is active. There are 77 commits in 2026, and the last commit was on 2026-11-30.
Most recent work is on the web front end (`kord-web`) and the ML/audio pipeline, not the
chord grammar. Upstream gives no sign that it will move to stable.

## Recommendation

**Write our own chord parser and pitch model in `guidetone-theory-core`, and use kord as a
reference.**

Reasons:

1. **Stable-only is a project rule.** Using kord means nightly or a fork we maintain. The
   patch is trivial today, but it is permanent upkeep on a crate whose upstream targets
   nightly.
2. **The grammar is the core of the product, and kord's has the wrong shape for jazz charts.**
   About a third of my sample symbols failed, and they were common jazz spellings. Adding
   them means rewriting the PEG and the rule-to-chord mapping, which is most of a parser.
3. **We need properties kord doesn't aim for:** symbols stored as written, with a
   round-trippable canonical form; good error messages; typed errors; and a `Chord` model
   free of playback concerns (kord's `Chord` carries octave, inversion and a "crunchy" flag).
   Those belong in our voicing layer, which CLAUDE.md keeps separate from harmony.
4. **What kord does well is small and easy to learn from.** Interval arithmetic and
   enharmonic spelling are a few hundred lines. We can reimplement them with kord's tests as
   a guide, citing kord (MIT) where we adapt code.

Proposed approach if you agree:

- A hand-written recursive-descent parser (no pest). It gives better error messages and no
  proc-macro, and it is easy to keep wasm-clean. It produces `ChordSymbol { root, quality,
  extensions, alterations, adds, omits, bass, as_written }`.
- Make the grammar table in §2 the parser's acceptance test list: every ✅ and ❌ row becomes
  a test case, plus `proptest` round-trip (`parse(print(c)) == c`).
- Spelling: interval-based, as kord does it. Port its spelling cases as tests.
- Optional, dev-only: a throwaway differential test against a patched kord on the overlap
  of the grammars, to catch pitch-set mistakes early. It would not go in the workspace
  dependency graph.

**Alternative, if you'd rather move faster:** depend on a fork of kord with the nightly
attributes removed and `default-features = false`, and put our own pre-normalizer in front
of it (`Δ`→`maj7`, `°`→`o`, `alt`→`7#9b13`, comma lists → separate parens, …). It is quicker
to a first demo, but we would inherit the semantic bugs above and the fork upkeep, and the
normalizer would grow into a second parser anyway. I don't recommend it.

_Waiting for your decision before writing any theory-core code._
