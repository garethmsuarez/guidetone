import { useCallback, useEffect, useState } from "react";
import {
  confirmLeave,
  createSong,
  deleteCurrent,
  openSong,
  saveCurrent,
  type Outcome,
} from "./document/actions";
import { useDocument } from "./document/store";
import { Editor, type Status } from "./editor/Editor";
import { commands } from "./generated/bindings";
import { LibrarySidebar } from "./library/LibrarySidebar";
import { errorMessage, type LibraryInfo } from "./model";
import { useCloseGuard } from "./useCloseGuard";
import { useShortcuts } from "./useShortcuts";
import { Versions } from "./Versions";
import "./App.css";

function App() {
  // `undefined` while asking Rust which folder (if any) is open.
  const [library, setLibrary] = useState<LibraryInfo | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<Status>({ kind: "idle" });
  // Bumped after our own saves/creates/deletes so the sidebar re-queries at once.
  const [refreshKey, setRefreshKey] = useState(0);
  const currentPath = useDocument((s) => s.doc?.path ?? null);

  const report = useCallback((outcome: Outcome, after: "saved" | "other") => {
    if (outcome.status === "error") {
      setStatus({ kind: "error", message: outcome.message, issues: outcome.issues });
    } else if (outcome.status === "ok") {
      setStatus(
        after === "saved" ? { kind: "saved", warnings: outcome.warnings } : { kind: "idle" },
      );
      setRefreshKey((k) => k + 1);
    }
  }, []);

  const onSaved = useCallback(
    (outcome: Outcome) => {
      report(outcome, "saved");
    },
    [report],
  );
  useShortcuts(onSaved);
  useCloseGuard();

  useEffect(() => {
    let cancelled = false;
    commands
      .currentLibrary()
      .then((info) => {
        if (!cancelled) setLibrary(info);
      })
      .catch((err: unknown) => {
        if (!cancelled) setError(String(err));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const chooseFolder = async () => {
    if (!(await confirmLeave())) return;
    const result = await commands.chooseLibraryFolder();
    if (result.status === "error") {
      setError(errorMessage(result.error));
    } else if (result.data) {
      setError(null);
      useDocument.getState().close();
      setLibrary(result.data);
    }
  };

  if (library === undefined && !error) return <main className="container">Loading…</main>;

  if (!library) {
    return (
      <main className="container onboarding">
        <h1>Guidetone</h1>
        {error && <p role="alert">{error}</p>}
        <p>Choose the folder that holds your .jchart songs to get started.</p>
        <button type="button" onClick={() => void chooseFolder()}>
          Choose folder…
        </button>
        <footer>
          <details>
            <summary>About</summary>
            <Versions />
          </details>
        </footer>
      </main>
    );
  }

  return (
    <div className="app">
      <LibrarySidebar
        root={library.root}
        currentPath={currentPath}
        refreshKey={refreshKey}
        onOpen={(path) => {
          void openSong(path).then((o) => {
            report(o, "other");
          });
        }}
        onCreate={(title) => {
          void createSong(title).then((o) => {
            report(o, "other");
          });
        }}
        onChangeFolder={() => void chooseFolder()}
      />
      <main className="main">
        {error && <p role="alert">{error}</p>}
        <Editor
          status={status}
          onSave={() => {
            void saveCurrent().then(onSaved);
          }}
          onDelete={() => {
            void deleteCurrent().then((o) => {
              report(o, "other");
            });
          }}
        />
        <footer>
          <details>
            <summary>About</summary>
            <Versions />
          </details>
        </footer>
      </main>
    </div>
  );
}

export default App;
