import { useState } from "react";
import { barKey, type BarRef } from "../barRef";
import { SuggestionsPanel } from "../suggest/SuggestionsPanel";
import { VoicingPanel } from "../voicing/VoicingPanel";
import { useDocument, isDirty } from "../document/store";
import { ChartView } from "../chart/ChartView";
import type { Issue } from "../model";
import { ExportPanel } from "./ExportPanel";
import { MetadataPanel } from "./MetadataPanel";
import { StructurePanel } from "./StructurePanel";
import { TextView } from "./TextView";

export type Status =
  | { kind: "idle" }
  | { kind: "saved"; warnings: Issue[] }
  | { kind: "error"; message: string; issues: Issue[] };

interface Props {
  status: Status;
  onSave: () => void;
  onDelete: () => void;
}

/** The open song: toolbar, metadata and the chart. */
export function Editor({ status, onSave, onDelete }: Props) {
  const doc = useDocument((s) => s.doc);
  const dirty = useDocument(isDirty);
  const canUndo = useDocument((s) => s.past.length > 0);
  const canRedo = useDocument((s) => s.future.length > 0);
  const undo = useDocument((s) => s.undo);
  const redo = useDocument((s) => s.redo);
  const [mode, setMode] = useState<"chart" | "text">("chart");
  const [selectedBar, setSelectedBar] = useState<BarRef | null>(null);
  const [exporting, setExporting] = useState(false);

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
        <button
          type="button"
          aria-expanded={exporting}
          onClick={() => {
            setExporting((e) => !e);
          }}
        >
          Export…
        </button>
        <button type="button" className="danger" onClick={onDelete}>
          Delete…
        </button>
      </div>
      {exporting && (
        <ExportPanel
          song={song}
          onClose={() => {
            setExporting(false);
          }}
        />
      )}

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

      <div className="view-switch" role="group" aria-label="View">
        {(["chart", "text"] as const).map((m) => (
          <button
            key={m}
            type="button"
            aria-pressed={mode === m}
            onClick={() => {
              setMode(m);
            }}
          >
            {m === "chart" ? "Chart" : "Text"}
          </button>
        ))}
      </div>

      {mode === "chart" ? (
        <div className="editor-body">
          <ChartView song={song} onSelectBar={setSelectedBar} />
          <div className="editor-side">
            {selectedBar && <VoicingPanel song={song} bar={selectedBar} />}
            {selectedBar && (
              <SuggestionsPanel key={barKey(selectedBar)} song={song} bar={selectedBar} />
            )}
            <StructurePanel song={song} />
          </div>
        </div>
      ) : (
        <TextView song={song} />
      )}
    </section>
  );
}
