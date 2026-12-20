import { useEffect, useState } from "react";
import { commands, events } from "./generated/bindings";
import { errorMessage, type Facets, type SongFilters, type SongSummary } from "./model";

const NO_FACETS: Facets = { keys: [], styles: [], tags: [] };

/** File name without folders, for songs that couldn't be read. */
function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/**
 * The songs in the open library folder, with search and filters. Re-queries when the
 * folder changes on disk (the `library-changed` event).
 */
export function LibraryView({ root }: { root: string }) {
  const [query, setQuery] = useState("");
  const [key, setKey] = useState("");
  const [tag, setTag] = useState("");
  const [songs, setSongs] = useState<SongSummary[] | null>(null);
  const [facets, setFacets] = useState<Facets>(NO_FACETS);
  const [error, setError] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void events.libraryChanged
      .listen(() => {
        setRevision((r) => r + 1);
      })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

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
  }, [root, query, key, tag, revision]);

  return (
    <section className="library" aria-label="Songs">
      <div className="toolbar">
        <input
          type="search"
          aria-label="Search songs"
          placeholder="Search title, composer, key, style, tag"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
          }}
        />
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
        <table aria-label="Song list">
          <thead>
            <tr>
              <th scope="col">Title</th>
              <th scope="col">Composer</th>
              <th scope="col">Key</th>
              <th scope="col">Style</th>
              <th scope="col">Tags</th>
            </tr>
          </thead>
          <tbody>
            {songs.map((song) =>
              song.error ? (
                <tr key={song.path} className="broken">
                  <td>{fileName(song.path)}</td>
                  <td colSpan={4}>Can’t read this file: {song.error}</td>
                </tr>
              ) : (
                <tr key={song.path}>
                  <td>{song.title || "(untitled)"}</td>
                  <td>{song.composer}</td>
                  <td>{song.key}</td>
                  <td>{song.style}</td>
                  <td>{song.tags.join(", ")}</td>
                </tr>
              ),
            )}
          </tbody>
        </table>
      )}
    </section>
  );
}
