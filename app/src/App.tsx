import { useEffect, useState } from "react";
import { commands } from "./generated/bindings";
import { LibraryView } from "./LibraryView";
import { errorMessage, type LibraryInfo } from "./model";
import { Versions } from "./Versions";
import "./App.css";

function App() {
  // `undefined` while asking Rust which folder (if any) is open.
  const [library, setLibrary] = useState<LibraryInfo | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);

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
    const result = await commands.chooseLibraryFolder();
    if (result.status === "error") {
      setError(errorMessage(result.error));
    } else if (result.data) {
      setError(null);
      setLibrary(result.data);
    }
  };

  return (
    <main className="container">
      <header>
        <h1>Guidetone</h1>
        <div className="folder">
          {library && <span title={library.root}>{library.root}</span>}
          <button type="button" onClick={() => void chooseFolder()}>
            {library ? "Change folder…" : "Choose folder…"}
          </button>
        </div>
      </header>
      {error && <p role="alert">{error}</p>}
      {library === null && <p>Choose the folder that holds your .jchart songs to get started.</p>}
      {library && <LibraryView key={library.root} root={library.root} />}
      <footer>
        <details>
          <summary>About</summary>
          <Versions />
        </details>
      </footer>
    </main>
  );
}

export default App;
