// Voicings for a chord of the selected bar: a keyboard or chord box, previous/next, and
// pinning (into the song's `voicing_overrides`, one undo step). Rust ranks the voicings,
// leading from the chord before in playing order, and checks the pin against the chord.
import { useEffect, useState, type KeyboardEvent } from "react";
import { describeBar, type BarRef } from "../barRef";
import { barAt, pinVoicing, unpinVoicing } from "../document/edits";
import { useDocument } from "../document/store";
import { commands } from "../generated/bindings";
import type { ChordVoicings, GuitarView, PianoView, Song } from "../model";
import { ChordBox } from "./ChordBox";
import { Keyboard } from "./Keyboard";
import { useVoicingSettings, voicingSettings, type Instrument } from "./settings";

type View = PianoView | GuitarView;

/** What identifies a voicing across re-ranking (the list changes as the song does). */
function identity(view: View): string {
  return "frets" in view
    ? `${view.label}|${view.tuning.join(",")}|${String(view.capo)}`
    : view.notes.join(",");
}

interface Props {
  song: Song;
  bar: BarRef;
}

export function VoicingPanel({ song, bar }: Props) {
  const chords = barAt(song, bar)?.chords ?? [];
  const [chordIndex, setChordIndex] = useState(0);
  const chord = chords[Math.min(chordIndex, chords.length - 1)];

  return (
    <section className="voicing-panel" aria-label="Voicings">
      <h3>Voicings · {describeBar(bar)}</h3>
      {chords.length > 1 && (
        <div className="chord-tabs" role="group" aria-label="Chord">
          {chords.map((c, i) => (
            <button
              key={c.id}
              type="button"
              aria-pressed={c.id === chord?.id}
              onClick={() => {
                setChordIndex(i);
              }}
            >
              {c.symbol}
            </button>
          ))}
        </div>
      )}
      {chord ? (
        <ChordVoicingsView key={chord.id} song={song} chordId={chord.id} />
      ) : (
        <p className="hint">This bar has no chords.</p>
      )}
    </section>
  );
}

function InstrumentSwitch() {
  const instrument = useVoicingSettings((s) => s.instrument);
  const setInstrument = useVoicingSettings((s) => s.setInstrument);
  const capo = useVoicingSettings((s) => s.capo);
  const setCapo = useVoicingSettings((s) => s.setCapo);
  return (
    <div className="instrument-row">
      <div className="view-switch" role="group" aria-label="Instrument">
        {(["piano", "guitar"] as const satisfies readonly Instrument[]).map((i) => (
          <button
            key={i}
            type="button"
            aria-pressed={instrument === i}
            onClick={() => {
              setInstrument(i);
            }}
          >
            {i === "piano" ? "Piano" : "Guitar"}
          </button>
        ))}
      </div>
      {instrument === "guitar" && (
        <label>
          Capo
          <select
            value={capo}
            onChange={(e) => {
              setCapo(Number(e.target.value));
            }}
          >
            {Array.from({ length: 10 }, (_, n) => (
              <option key={n} value={n}>
                {n === 0 ? "none" : String(n)}
              </option>
            ))}
          </select>
        </label>
      )}
    </div>
  );
}

function ChordVoicingsView({ song, chordId }: { song: Song; chordId: string }) {
  const edit = useDocument((s) => s.edit);
  const instrument = useVoicingSettings((s) => s.instrument);
  const pianoRange = useVoicingSettings((s) => s.pianoRange);
  const capo = useVoicingSettings((s) => s.capo);
  const [answer, setAnswer] = useState<ChordVoicings | null>(null);
  /** The voicing being shown, by identity; null: the pin, else the best. */
  const [chosen, setChosen] = useState<string | null>(null);

  useEffect(() => {
    let stale = false;
    const settings = voicingSettings({ instrument, pianoRange, capo });
    commands
      .chordVoicings(song, chordId, settings)
      .then((result) => {
        if (!stale) setAnswer(result);
      })
      .catch((err: unknown) => {
        if (!stale) setAnswer({ kind: "error", message: String(err) });
      });
    return () => {
      stale = true;
    };
  }, [song, chordId, instrument, pianoRange, capo]);

  if (!answer) return <InstrumentSwitch />;
  if (answer.kind === "error") {
    return (
      <>
        <InstrumentSwitch />
        <p className="voicing-error">{answer.message}</p>
      </>
    );
  }

  const views: View[] = answer.voicings;
  const pinnedIndex = answer.pinned?.index ?? null;
  const found = chosen === null ? -1 : views.findIndex((v) => identity(v) === chosen);
  const index = found >= 0 ? found : (pinnedIndex ?? 0);
  const view = views[index];
  const isPinned = pinnedIndex === index;
  const problems = answer.pinned?.problems ?? [];

  const go = (delta: number) => {
    const next = views[(index + delta + views.length) % views.length];
    if (next) setChosen(identity(next));
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.target instanceof HTMLSelectElement) return;
    if (e.key === "ArrowLeft") go(-1);
    else if (e.key === "ArrowRight") go(1);
  };

  const pin = () => {
    if (!view) return;
    setChosen(identity(view));
    edit("Pin voicing", (d) => {
      if ("frets" in view) {
        pinVoicing(d, chordId, {
          guitar: { frets: view.frets, tuning: view.tuning, capo: view.capo },
        });
      } else {
        pinVoicing(d, chordId, {
          piano: view.template
            ? { notes: view.notes, template: view.template }
            : { notes: view.notes },
        });
      }
    });
  };
  const unpin = () => {
    edit("Unpin voicing", (d) => {
      unpinVoicing(d, chordId, answer.kind);
    });
  };

  const name = `${answer.symbol}${view ? `, ${view.label}` : ""}`;
  return (
    // The panel takes ←/→ while focus is inside it (not in the chart or text).
    <div className="voicing-view" onKeyDown={onKeyDown}>
      <InstrumentSwitch />
      <p className="voicing-context">
        <strong>{answer.symbol}</strong>
        {answer.previous && <span> · leading from {answer.previous}</span>}
      </p>
      {problems.length > 0 && (
        <div className="pin-problem" role="alert">
          The pinned voicing doesn’t fit {answer.symbol}: {problems.join("; ")}.{" "}
          <button type="button" onClick={unpin}>
            Unpin
          </button>
        </div>
      )}
      {view ? (
        <>
          <div className="voicing-nav">
            <button
              type="button"
              aria-label="Previous voicing"
              onClick={() => {
                go(-1);
              }}
            >
              ‹
            </button>
            <span className="voicing-count">
              {index + 1} of {views.length}
            </span>
            <button
              type="button"
              aria-label="Next voicing"
              onClick={() => {
                go(1);
              }}
            >
              ›
            </button>
            <span className="voicing-label">{view.label}</span>
          </div>
          {"frets" in view ? (
            <ChordBox
              label={`Guitar: ${name}`}
              frets={view.frets}
              fingers={view.fingers}
              barre={view.barre}
              position={view.position}
              tuning={view.tuning}
              capo={view.capo}
              notes={view.notes}
              degrees={view.degrees}
            />
          ) : (
            <Keyboard
              label={`Piano: ${name}`}
              notes={view.notes}
              names={view.names}
              degrees={view.degrees}
            />
          )}
          <div className="pin-row">
            {isPinned ? (
              <>
                <span className="pinned">Pinned</span>
                <button type="button" onClick={unpin}>
                  Unpin
                </button>
              </>
            ) : (
              <>
                <button type="button" onClick={pin}>
                  Pin this voicing
                </button>
                {pinnedIndex !== null && (
                  <button
                    type="button"
                    onClick={() => {
                      const p = views[pinnedIndex];
                      if (p) setChosen(identity(p));
                    }}
                  >
                    Show pinned
                  </button>
                )}
              </>
            )}
          </div>
        </>
      ) : (
        <p className="hint">No voicing found in this range.</p>
      )}
    </div>
  );
}
