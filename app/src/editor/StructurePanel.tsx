// The song's shape: the form, and each section's key, label, bars and endings. Bars'
// chords are edited in the chart; here they are only added.
import { useRef, useState, type KeyboardEvent } from "react";
import { sectionOrder } from "../chart/layout";
import {
  addEnding,
  addSection,
  appendBar,
  isSectionKey,
  nextSectionKey,
  parseForm,
  removeEnding,
  removeSection,
  renameSectionKey,
} from "../document/edits";
import { useDocument } from "../document/store";
import type { Section, Song } from "../model";

/** Applies on Enter and on blur; Escape puts the value back. */
function commitKeys(apply: () => void, reset: () => void) {
  return (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      apply();
    } else if (e.key === "Escape") {
      reset();
    }
  };
}

function bars(n: number): string {
  return n === 1 ? "1 bar" : `${String(n)} bars`;
}

/** The form as typed text (`A A B A`). Keyed by the form, so undo resets it. */
function FormField({ song }: { song: Song }) {
  const edit = useDocument((s) => s.edit);
  const saved = song.form.join(" ");
  const [text, setText] = useState(saved);
  const [error, setError] = useState<string | null>(null);

  const apply = () => {
    const result = parseForm(text, song);
    if (result.status === "error") {
      const list = result.unknown.join(", ");
      setError(`No section ${list}. Add it below, or check the spelling.`);
      return;
    }
    if (result.form.length === 0) {
      setError("The form needs at least one section.");
      return;
    }
    setError(null);
    if (result.form.join(" ") !== saved) {
      edit("Edit form", (d) => {
        d.form = result.form;
      });
    }
  };

  return (
    <div className="form-field">
      <label>
        Form
        <input
          value={text}
          aria-invalid={error !== null}
          aria-describedby={error ? "form-error" : undefined}
          placeholder="A A B A"
          spellCheck={false}
          onChange={(e) => {
            setText(e.target.value);
          }}
          onBlur={apply}
          onKeyDown={commitKeys(apply, () => {
            setText(saved);
            setError(null);
          })}
        />
      </label>
      {error && (
        <p id="form-error" className="field-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

/** A section's key. Renaming updates the form too. */
function KeyField({ song, sectionKey }: { song: Song; sectionKey: string }) {
  const edit = useDocument((s) => s.edit);
  const [text, setText] = useState(sectionKey);
  const [error, setError] = useState<string | null>(null);

  const apply = () => {
    const key = text.trim();
    if (key === sectionKey) {
      setText(key);
      setError(null);
    } else if (!isSectionKey(key)) {
      setError("A key can’t be empty or contain spaces, “:”, “[” or “]”.");
    } else if (key in song.sections) {
      setError(`There is already a section ${key}.`);
    } else {
      setError(null);
      edit("Rename section", (d) => {
        renameSectionKey(d, sectionKey, key);
      });
    }
  };

  return (
    <>
      <label className="key-field">
        Key
        <input
          value={text}
          size={3}
          aria-invalid={error !== null}
          spellCheck={false}
          onChange={(e) => {
            setText(e.target.value);
          }}
          onBlur={apply}
          onKeyDown={commitKeys(apply, () => {
            setText(sectionKey);
            setError(null);
          })}
        />
      </label>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}

function SectionItem({
  song,
  sectionKey,
  section,
}: {
  song: Song;
  sectionKey: string;
  section: Section;
}) {
  const edit = useDocument((s) => s.edit);
  const focusCount = useRef(0);
  const group = useRef("");
  const plays = song.form.filter((k) => k === sectionKey).length;

  return (
    <li className="section-item" aria-label={`Section ${sectionKey}`}>
      <div className="section-fields">
        <KeyField key={sectionKey} song={song} sectionKey={sectionKey} />
        <label>
          Label
          <input
            value={section.label}
            onFocus={() => {
              focusCount.current += 1;
              group.current = `label.${sectionKey}#${String(focusCount.current)}`;
            }}
            onChange={(e) => {
              const value = e.target.value;
              edit(
                "Edit section label",
                (d) => {
                  const s = d.sections[sectionKey];
                  if (s) s.label = value;
                },
                group.current,
              );
            }}
          />
        </label>
      </div>
      <p className="section-summary">
        {bars(section.bars.length)}
        {plays === 0 ? " · not in the form" : plays > 1 ? ` · played ${String(plays)}×` : ""}
      </p>
      {section.endings.length > 0 && (
        <ol className="endings">
          {section.endings.map((ending, e) => (
            <li key={e}>
              Ending {e + 1}: {bars(ending.bars.length)}
              <button
                type="button"
                onClick={() => {
                  edit("Add bar", (d) => {
                    appendBar(d, { section: sectionKey, ending: e });
                  });
                }}
              >
                Add bar
              </button>
              <button
                type="button"
                className="danger"
                aria-label={`Remove ending ${String(e + 1)} of ${sectionKey}`}
                onClick={() => {
                  edit("Remove ending", (d) => {
                    removeEnding(d, sectionKey, e);
                  });
                }}
              >
                Remove
              </button>
            </li>
          ))}
        </ol>
      )}
      <div className="section-actions">
        <button
          type="button"
          onClick={() => {
            edit("Add bar", (d) => {
              appendBar(d, { section: sectionKey, ending: null });
            });
          }}
        >
          Add bar
        </button>
        <button
          type="button"
          onClick={() => {
            edit("Add ending", (d) => {
              addEnding(d, sectionKey);
            });
          }}
        >
          Add ending
        </button>
        <button
          type="button"
          className="danger"
          aria-label={`Remove section ${sectionKey}`}
          onClick={() => {
            edit("Remove section", (d) => {
              removeSection(d, sectionKey);
            });
          }}
        >
          Remove section
        </button>
      </div>
    </li>
  );
}

/** The form and the sections. Every change is one undo step. */
export function StructurePanel({ song }: { song: Song }) {
  const edit = useDocument((s) => s.edit);
  return (
    <section className="structure" aria-label="Form and sections">
      <h3>Form and sections</h3>
      <FormField key={song.form.join(" ")} song={song} />
      <p className="hint">Sections are drawn in the order the form first plays them.</p>
      <ul className="sections">
        {sectionOrder(song).map((key) => {
          const section = song.sections[key];
          return section ? (
            <SectionItem key={key} song={song} sectionKey={key} section={section} />
          ) : null;
        })}
      </ul>
      <button
        type="button"
        onClick={() => {
          const key = nextSectionKey(song);
          edit("Add section", (d) => {
            addSection(d, key);
          });
        }}
      >
        Add section
      </button>
    </section>
  );
}
