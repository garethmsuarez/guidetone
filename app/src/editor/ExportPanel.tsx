// Exporting the open song (as it stands, unsaved edits included) as an iReal Pro link
// or ChordPro text: copy it or save it as a file, with notes on what the format can't
// hold.
import { useEffect, useState } from "react";
import { describeBar } from "../barRef";
import { commands } from "../generated/bindings";
import { errorMessage, type Export, type ExportFormat, type Song } from "../model";

interface Props {
  song: Song;
  onClose: () => void;
}

const FORMATS: { format: ExportFormat; name: string; hint: string }[] = [
  {
    format: "ireal",
    name: "iReal Pro",
    hint: "Open the link (or the saved page) on a device with iReal Pro to add the song.",
  },
  {
    format: "chordpro",
    name: "ChordPro",
    hint: "Chord grids, for ChordPro apps and songbook tools.",
  },
];

type Status = { kind: "idle" } | { kind: "done"; message: string };

export function ExportPanel({ song, onClose }: Props) {
  const [format, setFormat] = useState<ExportFormat>("ireal");
  const [exported, setExported] = useState<{ format: ExportFormat; result: Export } | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [status, setStatus] = useState<Status>({ kind: "idle" });

  useEffect(() => {
    let stale = false;
    commands
      .exportSong(song, format)
      .then((result) => {
        if (!stale) setExported({ format, result });
      })
      .catch((err: unknown) => {
        if (!stale) setFailed(String(err));
      });
    return () => {
      stale = true;
    };
  }, [song, format]);

  const current = exported?.format === format ? exported.result : null;
  const info = FORMATS.find((f) => f.format === format) ?? FORMATS[0];

  const copy = (text: string) => {
    navigator.clipboard.writeText(text).then(
      () => {
        setStatus({ kind: "done", message: "Copied." });
      },
      () => {
        setStatus({ kind: "done", message: "Couldn’t copy: select the text and copy it." });
      },
    );
  };

  const save = async () => {
    const result = await commands.saveExport(song, format);
    if (result.status === "error") {
      setStatus({ kind: "done", message: errorMessage(result.error) });
    } else if (result.data) {
      setStatus({ kind: "done", message: `Saved ${result.data}.` });
    }
  };

  return (
    <section className="export-panel" aria-label="Export">
      <h3>Export</h3>
      <label className="export-format">
        Format
        <select
          value={format}
          onChange={(e) => {
            setFormat(e.target.value === "chordpro" ? "chordpro" : "ireal");
            setStatus({ kind: "idle" });
          }}
        >
          {FORMATS.map((f) => (
            <option key={f.format} value={f.format}>
              {f.name}
            </option>
          ))}
        </select>
      </label>
      {failed && <p role="alert">{failed}</p>}
      {!current && !failed && <p className="hint">Writing…</p>}
      {current && (
        <>
          <textarea
            aria-label={format === "ireal" ? "iReal Pro link" : "ChordPro text"}
            readOnly
            rows={format === "ireal" ? 4 : 12}
            value={current.text}
            onFocus={(e) => {
              e.target.select();
            }}
          />
          <div className="export-actions">
            <button
              type="button"
              onClick={() => {
                copy(current.text);
              }}
            >
              {format === "ireal" ? "Copy link" : "Copy text"}
            </button>
            <button type="button" onClick={() => void save()}>
              Save…
            </button>
            {status.kind === "done" && <span role="status">{status.message}</span>}
          </div>
          {info && <p className="hint">{info.hint}</p>}
          {current.notes.length > 0 && (
            <ul className="export-notes" aria-label="Not exported exactly">
              {current.notes.map((n, i) => (
                <li key={i}>{n.bar ? `${describeBar(n.bar)}: ${n.message}` : n.message}</li>
              ))}
            </ul>
          )}
        </>
      )}
      <div className="export-actions">
        <button type="button" onClick={onClose}>
          Close
        </button>
      </div>
    </section>
  );
}
