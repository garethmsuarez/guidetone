// Reharmonization suggestions for the selected bar: grouped by rule, each with a preview
// of the bars it changes, Accept (one undoable edit) and Dismiss. An empty bar gets
// next-chord ideas instead. Rust finds them, in the
// context of where the bar is played; they are derived data until accepted.
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { describeBar, type BarRef } from "../barRef";
import { applySuggestion, barAt } from "../document/edits";
import { useDocument } from "../document/store";
import { commands } from "../generated/bindings";
import type { Song, SuggestionView } from "../model";
import { NextChords } from "./NextChords";
import { previewBars } from "./preview";

interface Props {
  song: Song;
  bar: BarRef;
}

type Answer = { kind: "ok"; suggestions: SuggestionView[] } | { kind: "error"; message: string };

export function SuggestionsPanel({ song, bar }: Props) {
  const edit = useDocument((s) => s.edit);
  const ids = useMemo(() => (barAt(song, bar)?.chords ?? []).map((c) => c.id), [song, bar]);
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [dismissed, setDismissed] = useState<Set<string>>(new Set());

  useEffect(() => {
    if (ids.length === 0) return;
    let stale = false;
    commands
      .suggestSubstitutions(song, ids)
      .then((suggestions) => {
        if (!stale) setAnswer({ kind: "ok", suggestions });
      })
      .catch((err: unknown) => {
        if (!stale) setAnswer({ kind: "error", message: String(err) });
      });
    return () => {
      stale = true;
    };
  }, [song, ids]);

  const accept = (s: SuggestionView) => {
    const result = { applied: false };
    edit(s.title, (d) => {
      result.applied = applySuggestion(d, s);
    });
    if (result.applied) setOpen(null);
  };
  const dismiss = (s: SuggestionView) => {
    setDismissed((d) => new Set(d).add(s.title));
    if (open === s.title) setOpen(null);
  };

  let body: ReactNode;
  if (ids.length === 0) {
    body = (
      <>
        <p className="hint">This bar has no chords.</p>
        <NextChords song={song} bar={bar} />
      </>
    );
  } else if (!answer) {
    body = <p className="hint">Looking for suggestions…</p>;
  } else if (answer.kind === "error") {
    body = <p className="voicing-error">{answer.message}</p>;
  } else {
    const shown = answer.suggestions.filter((s) => !dismissed.has(s.title));
    const groups = groupByRule(shown);
    body =
      shown.length === 0 ? (
        <p className="hint">No suggestions for this bar.</p>
      ) : (
        <>
          {groups
            .filter((g) => !g.advanced)
            .map((g) => (
              <RuleGroup
                key={g.rule}
                group={g}
                song={song}
                open={open}
                onToggle={setOpen}
                onAccept={accept}
                onDismiss={dismiss}
              />
            ))}
          {groups.some((g) => g.advanced) && (
            <details className="advanced">
              <summary>Advanced</summary>
              {groups
                .filter((g) => g.advanced)
                .map((g) => (
                  <RuleGroup
                    key={g.rule}
                    group={g}
                    song={song}
                    open={open}
                    onToggle={setOpen}
                    onAccept={accept}
                    onDismiss={dismiss}
                  />
                ))}
            </details>
          )}
        </>
      );
  }

  return (
    <section className="suggestions-panel" aria-label="Suggestions">
      <h3>Suggestions · {describeBar(bar)}</h3>
      {body}
    </section>
  );
}

interface Group {
  rule: string;
  name: string;
  description: string;
  advanced: boolean;
  suggestions: SuggestionView[];
}

function groupByRule(suggestions: SuggestionView[]): Group[] {
  const groups: Group[] = [];
  for (const s of suggestions) {
    let group = groups.find((g) => g.rule === s.rule);
    if (!group) {
      group = {
        rule: s.rule,
        name: s.rule_name,
        description: s.description,
        advanced: s.advanced,
        suggestions: [],
      };
      groups.push(group);
    }
    group.suggestions.push(s);
  }
  return groups;
}

interface GroupProps {
  group: Group;
  song: Song;
  open: string | null;
  onToggle: (title: string | null) => void;
  onAccept: (s: SuggestionView) => void;
  onDismiss: (s: SuggestionView) => void;
}

function RuleGroup({ group, song, open, onToggle, onAccept, onDismiss }: GroupProps) {
  return (
    <div className="suggestion-group" role="group" aria-label={group.name}>
      <h4 title={group.description}>{group.name}</h4>
      <ul>
        {group.suggestions.map((s) => {
          const isOpen = open === s.title;
          return (
            <li key={s.title}>
              <button
                type="button"
                className="suggestion-title"
                aria-expanded={isOpen}
                onClick={() => {
                  onToggle(isOpen ? null : s.title);
                }}
              >
                {s.title}
              </button>
              {isOpen && (
                <div className="suggestion-preview">
                  <table aria-label={`Preview: ${s.title}`}>
                    <tbody>
                      {previewBars(song, s).map((row) => (
                        <tr key={describeBar(row.bar)}>
                          <th scope="row">{describeBar(row.bar)}</th>
                          <td className="before">{row.before}</td>
                          <td aria-hidden="true">→</td>
                          <td className="after">{row.after}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  <div className="suggestion-actions">
                    <button
                      type="button"
                      onClick={() => {
                        onAccept(s);
                      }}
                    >
                      Accept
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        onDismiss(s);
                      }}
                    >
                      Dismiss
                    </button>
                  </div>
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
