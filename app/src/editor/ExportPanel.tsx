// Exporting the open song (as it stands, unsaved edits included) as an iReal Pro link,
// to copy and send to a phone or paste into iReal Pro, with notes on what iReal can't
// hold.
import { useEffect, useState } from "react";
import { describeBar } from "../barRef";
import { commands } from "../generated/bindings";
import type { Export, Song } from "../model";

interface Props {
  song: Song;
  onClose: () => void;
}

type Copy = "idle" | "copied" | "failed";

export function ExportPanel({ song, onClose }: Props) {
  const [exported, setExported] = useState<Export | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [copy, setCopy] = useState<Copy>("idle");

  useEffect(() => {
    let stale = false;
    commands
      .exportIreal(song)
      .then((result) => {
        if (!stale) setExported(result);
      })
      .catch((err: unknown) => {
        if (!stale) setFailed(String(err));
      });
    return () => {
      stale = true;
    };
  }, [song]);

  const copyLink = (text: string) => {
    navigator.clipboard.writeText(text).then(
      () => {
        setCopy("copied");
      },
      () => {
        setCopy("failed");
      },
    );
  };

  return (
    <section className="export-panel" aria-label="Export">
      <h3>Export to iReal Pro</h3>
      {failed && <p role="alert">{failed}</p>}
      {!exported && !failed && <p className="hint">Writing the link…</p>}
      {exported && (
        <>
          <textarea
            aria-label="iReal Pro link"
            readOnly
            rows={4}
            value={exported.text}
            onFocus={(e) => {
              e.target.select();
            }}
          />
          <div className="export-actions">
            <button
              type="button"
              onClick={() => {
                copyLink(exported.text);
              }}
            >
              Copy link
            </button>
            {copy === "copied" && <span role="status">Copied.</span>}
            {copy === "failed" && (
              <span role="status">Couldn’t copy: select the link and copy it.</span>
            )}
          </div>
          <p className="hint">Open the link on a device with iReal Pro to add the song.</p>
          {exported.notes.length > 0 && (
            <ul className="export-notes" aria-label="Not exported exactly">
              {exported.notes.map((n, i) => (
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
