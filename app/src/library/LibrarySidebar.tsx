import { useEffect, useState, type SubmitEvent } from "react";
import { commands } from "../generated/bindings";
import {
  errorMessage,
  type Facets,
  type SetlistFile,
  type SongFilters,
  type SongSummary,
} from "../model";
import { ImportDialog } from "./ImportDialog";
import { fileName } from "./paths";
import { useLibraryRevision } from "./useLibraryRevision";

const NO_FACETS: Facets = { keys: [], styles: [], tags: [] };

interface Props {
  root: string;
  /** Path of the open song, highlighted in the list. */
  currentPath: string | null;
  /** Bumped by the parent after it saves, creates or deletes a song. */
  refreshKey: number;
  onOpen: (path: string) => void;
  onCreate: (title: string) => void;
  onChangeFolder: () => void;
}

/**
 * The library: search and filters over the song index, the song list, and setlists.
 * Re-queries when the folder changes on disk.
 */
export function LibrarySidebar({
  root,
  currentPath,
  refreshKey,
  onOpen,
  onCreate,
  onChangeFolder,
}: Props) {
  const [query, setQuery] = useState("");
  const [key, setKey] = useState("");
  const [tag, setTag] = useState("");
  const [songs, setSongs] = useState<SongSummary[] | null>(null);
  const [allSongs, setAllSongs] = useState<SongSummary[]>([]);
  const [facets, setFacets] = useState<Facets>(NO_FACETS);
  const [setlists, setSetlists] = useState<SetlistFile[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [newTitle, setNewTitle] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);
  // Bumped after an import, so the lists re-query at once.
  const [imported, setImported] = useState(0);
  const revision = useLibraryRevision();

  useEffect(() => {
    let stale = false;
    const filters: SongFilters = { key: key || null, tags: tag ? [tag] : [] };
    Promise.all([commands.listSongs(query, filters), commands.libraryFacets()])
      .then(([listed, found]) => {
        if (stale) return;
        if (listed.status === "error") {
          setError(errorMessage(listed.error));
          return;
        }
        setError(null);
        setSongs(listed.data);
        if (found.status === "ok") setFacets(found.data);
      })
      .catch((err: unknown) => {
        if (!stale) setError(String(err));
      });
    return () => {
      stale = true;
    };
  }, [root, query, key, tag, revision, refreshKey, imported]);

  // Setlists, and every song (unfiltered) to resolve their entries.
  useEffect(() => {
    let stale = false;
    Promise.all([commands.listSetlists(), commands.listSongs("", {})])
      .then(([lists, everything]) => {
        if (stale) return;
        if (lists.status === "ok") setSetlists(lists.data);
        if (everything.status === "ok") setAllSongs(everything.data);
      })
      .catch((err: unknown) => {
        if (!stale) setError(String(err));
      });
    return () => {
      stale = true;
    };
  }, [root, revision, refreshKey, imported]);

  const create = (e: SubmitEvent<HTMLFormElement>) => {
    e.preventDefault();
    onCreate(newTitle ?? "");
    setNewTitle(null);
  };

  const byId = new Map(allSongs.flatMap((s) => (s.song_id ? [[s.song_id, s] as const] : [])));

  return (
    <aside className="sidebar" aria-label="Library">
      <div className="folder">
        <span title={root}>{fileName(root) || root}</span>
        <button type="button" onClick={onChangeFolder}>
          Change…
        </button>
      </div>

      {newTitle === null ? (
        <div className="library-actions">
          <button
            type="button"
            onClick={() => {
              setNewTitle("");
            }}
          >
            New song
          </button>
          <button
            type="button"
            onClick={() => {
              setImporting(true);
            }}
          >
            Import…
          </button>
        </div>
      ) : (
        <form className="new-song" onSubmit={create}>
          <input
            aria-label="New song title"
            placeholder="Title"
            autoFocus
            value={newTitle}
            onChange={(e) => {
              setNewTitle(e.target.value);
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") setNewTitle(null);
            }}
          />
          <button type="submit">Create</button>
        </form>
      )}

      <input
        type="search"
        aria-label="Search songs"
        placeholder="Search title, composer, key, tag"
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
        }}
      />
      <div className="filters">
        <select
          aria-label="Key"
          value={key}
          onChange={(e) => {
            setKey(e.target.value);
          }}
        >
          <option value="">Any key</option>
          {facets.keys.map((k) => (
            <option key={k}>{k}</option>
          ))}
        </select>
        <select
          aria-label="Tag"
          value={tag}
          onChange={(e) => {
            setTag(e.target.value);
          }}
        >
          <option value="">Any tag</option>
          {facets.tags.map((t) => (
            <option key={t}>{t}</option>
          ))}
        </select>
      </div>

      {error && <p role="alert">{error}</p>}
      {songs === null && !error && <p>Loading songs…</p>}
      {songs?.length === 0 && <p>No songs match.</p>}
      {songs && songs.length > 0 && (
        <ul className="song-list" aria-label="Songs">
          {songs.map((song) => (
            <li key={song.path}>
              <button
                type="button"
                aria-current={song.path === currentPath ? "true" : undefined}
                className={song.error ? "broken" : undefined}
                title={song.error ?? song.path}
                onClick={() => {
                  onOpen(song.path);
                }}
              >
                <span className="title">
                  {song.error ? fileName(song.path) : song.title || "(untitled)"}
                </span>
                <span className="detail">{song.error ? "can’t read" : song.key}</span>
              </button>
            </li>
          ))}
        </ul>
      )}

      {setlists.length > 0 && (
        <section aria-label="Setlists">
          <h2>Setlists</h2>
          {setlists.map((file) => (
            <details key={file.path}>
              <summary title={file.error ?? file.path}>
                {file.setlist?.name ?? fileName(file.path)}
                {file.error && " (can’t read)"}
              </summary>
              <ol>
                {file.setlist?.songs.map((entry, i) => {
                  const song = byId.get(entry.song_id);
                  return (
                    <li key={`${String(i)}-${entry.song_id}`}>
                      {song ? (
                        <button
                          type="button"
                          onClick={() => {
                            onOpen(song.path);
                          }}
                        >
                          {song.title || "(untitled)"}
                        </button>
                      ) : (
                        <span className="missing">(song not in library)</span>
                      )}
                    </li>
                  );
                })}
              </ol>
            </details>
          ))}
        </section>
      )}
      {importing && (
        <ImportDialog
          existingTitles={new Set(allSongs.map((s) => s.title.toLowerCase()))}
          onClose={() => {
            setImporting(false);
          }}
          onImported={() => {
            setImported((n) => n + 1);
          }}
        />
      )}
    </aside>
  );
}
