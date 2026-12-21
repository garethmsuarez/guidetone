// Importing songs from iReal Pro or ChordPro: read a file, or a pasted link or text, preview every song with
// its report (chords that couldn't be read, what was left out), choose which to keep,
// then save them as new files, by default in a folder named after the playlist.
import { useState, type ReactNode } from "react";
import { describeBar } from "../barRef";
import { commands } from "../generated/bindings";
import {
  errorMessage,
  type Import,
  type ImportedFile,
  type ImportedSong,
  type ImportNote,
} from "../model";

interface Props {
  /** Titles already in the library (any case): those songs start unticked. */
  existingTitles: Set<string>;
  onClose: () => void;
  /** After songs are saved, so the library list refreshes. */
  onImported: () => void;
}

type Stage =
  | { kind: "source"; error: string | null }
  | { kind: "reading" }
  | { kind: "preview"; import: Import; source: string }
  | { kind: "saving" }
  | { kind: "done"; files: ImportedFile[]; folder: string };

export function ImportDialog({ existingTitles, onClose, onImported }: Props) {
  const [stage, setStage] = useState<Stage>({ kind: "source", error: null });
  const [link, setLink] = useState("");
  const [chosen, setChosen] = useState<Set<number>>(new Set());
  const [folder, setFolder] = useState("");

  const known = (s: ImportedSong) => existingTitles.has(s.song.meta.title.toLowerCase());

  const read = async (text: string, source: string) => {
    setStage({ kind: "reading" });
    const result = await commands.previewImport(text);
    if (result.status === "error") {
      setStage({ kind: "source", error: errorMessage(result.error) });
      return;
    }
    const found = result.data;
    if (found.songs.length === 0 && found.failed.length === 0) {
      setStage({ kind: "source", error: "No songs found." });
      return;
    }
    setChosen(new Set(found.songs.flatMap((s, i) => (known(s) ? [] : [i]))));
    setFolder(found.collection ?? "");
    setStage({ kind: "preview", import: found, source });
  };

  const chooseFile = async () => {
    const picked = await commands.readImportFile();
    if (picked.status === "error") {
      setStage({ kind: "source", error: errorMessage(picked.error) });
    } else if (picked.data) {
      await read(picked.data.text, picked.data.name);
    }
  };

  const save = async (found: Import) => {
    const songs = found.songs.filter((_, i) => chosen.has(i)).map((s) => s.song);
    setStage({ kind: "saving" });
    const result = await commands.importSongs(songs, folder.trim() || null);
    if (result.status === "error") {
      setStage({ kind: "source", error: errorMessage(result.error) });
      return;
    }
    setStage({ kind: "done", files: result.data, folder: folder.trim() });
    onImported();
  };

  let body: ReactNode;
  switch (stage.kind) {
    case "source":
      body = (
        <>
          <p>Import an iReal Pro playlist (Share → HTML) or irealb:// link, or a ChordPro file.</p>
          <button type="button" onClick={() => void chooseFile()}>
            Choose file…
          </button>
          <form
            className="import-link"
            onSubmit={(e) => {
              e.preventDefault();
              void read(link, "Pasted");
            }}
          >
            <textarea
              aria-label="Link or ChordPro text"
              placeholder="or paste an irealb:// link or ChordPro text"
              rows={3}
              value={link}
              onChange={(e) => {
                setLink(e.target.value);
              }}
            />
            <button type="submit" disabled={!link.trim()}>
              Read
            </button>
          </form>
          {stage.error && <p role="alert">{stage.error}</p>}
        </>
      );
      break;
    case "reading":
      body = <p>Reading…</p>;
      break;
    case "saving":
      body = <p>Saving…</p>;
      break;
    case "preview": {
      const found = stage.import;
      const all = found.songs.length;
      body = (
        <>
          <h3>{found.collection ?? stage.source}</h3>
          <p>
            {all} {all === 1 ? "song" : "songs"}
            {found.failed.length > 0 && `, ${String(found.failed.length)} couldn’t be read`}
          </p>
          <label className="import-folder">
            Save into folder
            <input
              value={folder}
              placeholder="(the library folder)"
              onChange={(e) => {
                setFolder(e.target.value);
              }}
            />
          </label>
          <div className="import-select">
            <button
              type="button"
              onClick={() => {
                setChosen(new Set(found.songs.map((_, i) => i)));
              }}
            >
              Select all
            </button>
            <button
              type="button"
              onClick={() => {
                setChosen(new Set());
              }}
            >
              Select none
            </button>
          </div>
          <ul className="import-songs" aria-label="Songs to import">
            {found.songs.map((s, i) => (
              <SongRow
                key={i}
                imported={s}
                known={known(s)}
                checked={chosen.has(i)}
                onToggle={(on) => {
                  setChosen((c) => {
                    const next = new Set(c);
                    if (on) next.add(i);
                    else next.delete(i);
                    return next;
                  });
                }}
              />
            ))}
          </ul>
          {found.failed.length > 0 && (
            <section aria-label="Couldn’t read">
              <h4>Couldn’t read</h4>
              <ul>
                {found.failed.map((f, i) => (
                  <li key={i}>
                    {f.title || "(untitled)"}: {f.message}
                  </li>
                ))}
              </ul>
            </section>
          )}
          <div className="import-actions">
            <button type="button" disabled={chosen.size === 0} onClick={() => void save(found)}>
              Import {chosen.size} {chosen.size === 1 ? "song" : "songs"}
            </button>
            <button
              type="button"
              onClick={() => {
                setStage({ kind: "source", error: null });
              }}
            >
              Back
            </button>
          </div>
        </>
      );
      break;
    }
    case "done": {
      const saved = stage.files.filter((f) => f.path);
      const failed = stage.files.filter((f) => f.error);
      body = (
        <>
          <p role="status">
            Imported {saved.length} {saved.length === 1 ? "song" : "songs"}
            {stage.folder ? ` into “${stage.folder}”` : ""}.
          </p>
          {failed.length > 0 && (
            <ul aria-label="Not saved">
              {failed.map((f, i) => (
                <li key={i}>
                  {f.title || "(untitled)"}: {f.error}
                </li>
              ))}
            </ul>
          )}
        </>
      );
      break;
    }
  }

  return (
    <div className="import-dialog" role="dialog" aria-modal="true" aria-label="Import songs">
      <h2>Import songs</h2>
      {body}
      <div className="import-close">
        <button type="button" onClick={onClose}>
          {stage.kind === "done" ? "Done" : "Cancel"}
        </button>
      </div>
    </div>
  );
}

function SongRow({
  imported,
  known,
  checked,
  onToggle,
}: {
  imported: ImportedSong;
  known: boolean;
  checked: boolean;
  onToggle: (on: boolean) => void;
}) {
  const { meta } = imported.song;
  const detail = [meta.composer, meta.key, meta.style].filter(Boolean).join(" · ");
  const notes = imported.notes;
  return (
    <li>
      <label>
        <input
          type="checkbox"
          checked={checked}
          onChange={(e) => {
            onToggle(e.target.checked);
          }}
        />
        <span className="title">{meta.title || "(untitled)"}</span>
        {known && <span className="known"> already in your library</span>}
      </label>
      {detail && <span className="detail">{detail}</span>}
      {notes.length > 0 && (
        <details>
          <summary>
            {notes.length} {notes.length === 1 ? "note" : "notes"}
          </summary>
          <ul>
            {notes.map((n, i) => (
              <li key={i}>{noteText(n)}</li>
            ))}
          </ul>
        </details>
      )}
    </li>
  );
}

/** "Bar 3 of A: Can’t read “C7susadd3”…", or the message alone for the whole song. */
function noteText(note: ImportNote): string {
  return note.bar ? `${describeBar(note.bar)}: ${note.message}` : note.message;
}
