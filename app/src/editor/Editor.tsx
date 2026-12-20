import { useDocument, isDirty } from "../document/store";
import type { Issue, Song } from "../model";
import { MetadataPanel } from "./MetadataPanel";

export type Status =
  | { kind: "idle" }
  | { kind: "saved"; warnings: Issue[] }
  | { kind: "error"; message: string; issues: Issue[] };

interface Props {
  status: Status;
  onSave: () => void;
  onDelete: () => void;
}

function barCount(song: Song, key: string): number {
  const section = song.sections[key];
  return section ? section.bars.length : 0;
}

/** The open song: toolbar, metadata and (for now) a summary of its sections. */
export function Editor({ status, onSave, onDelete }: Props) {
  const doc = useDocument((s) => s.doc);
  const dirty = useDocument(isDirty);
  const canUndo = useDocument((s) => s.past.length > 0);
  const canRedo = useDocument((s) => s.future.length > 0);
  const undo = useDocument((s) => s.undo);
  const redo = useDocument((s) => s.redo);

  if (!doc) {
    return (
      <section className="editor empty">
        <p>Open a song from the library, or create a new one.</p>
      </section>
    );
  }
  const { song } = doc;
  const issues =
    status.kind === "idle" ? [] : status.kind === "saved" ? status.warnings : status.issues;

  return (
    <section className="editor" aria-label="Editor">
      <div className="toolbar">
        <h2>
          {song.meta.title || "Untitled"}
          {dirty && (
            <span
              className="dirty"
              role="status"
              aria-label="Unsaved changes"
              title="Unsaved changes"
            >
              ●
            </span>
          )}
        </h2>
        <button type="button" onClick={undo} disabled={!canUndo} title="Undo (Ctrl/Cmd+Z)">
          Undo
        </button>
        <button type="button" onClick={redo} disabled={!canRedo} title="Redo (Shift+Ctrl/Cmd+Z)">
          Redo
        </button>
        <button type="button" onClick={onSave} disabled={!dirty} title="Save (Ctrl/Cmd+S)">
          Save
        </button>
        <button type="button" className="danger" onClick={onDelete}>
          Delete…
        </button>
      </div>

      {status.kind === "error" && <p role="alert">{status.message}</p>}
      {issues.length > 0 && (
        <ul className="issues" aria-label="Problems">
          {issues.map((issue) => (
            <li key={`${issue.path}:${issue.message}`} className={issue.severity}>
              <code>{issue.path}</code> {issue.message}
            </li>
          ))}
        </ul>
      )}

      <MetadataPanel meta={song.meta} />

      <section aria-label="Form" className="form-summary">
        <h3>Form</h3>
        <p>{song.form.length > 0 ? song.form.join(" ") : "(no form yet)"}</p>
        <ul>
          {Object.entries(song.sections).map(([key, section]) => (
            <li key={key}>
              <strong>{section.label || key}</strong> — {barCount(song, key)} bars
              {section.endings.length > 0 && `, ${String(section.endings.length)} endings`}
            </li>
          ))}
        </ul>
      </section>
    </section>
  );
}
