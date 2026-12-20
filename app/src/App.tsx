import { useEffect, useState } from "react";
import { commands, type PingResponse } from "./generated/bindings";
import "./App.css";

type PingState =
  | { status: "loading" }
  | { status: "ok"; data: PingResponse }
  | { status: "error"; message: string };

const ROWS: readonly { key: keyof PingResponse; label: string }[] = [
  { key: "app", label: "guidetone-app" },
  { key: "theory_core", label: "guidetone-theory-core" },
  { key: "chart_model", label: "guidetone-chart-model" },
  { key: "chart_io", label: "guidetone-chart-io" },
  { key: "library", label: "guidetone-library" },
];

function App() {
  const [ping, setPing] = useState<PingState>({ status: "loading" });

  useEffect(() => {
    let cancelled = false;
    commands
      .ping()
      .then((data) => {
        if (!cancelled) setPing({ status: "ok", data });
      })
      .catch((err: unknown) => {
        if (!cancelled) setPing({ status: "error", message: String(err) });
      });
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <main className="container">
      <h1>Guidetone</h1>
      {ping.status === "loading" && <p>Connecting to core…</p>}
      {ping.status === "error" && <p role="alert">Core unavailable: {ping.message}</p>}
      {ping.status === "ok" && (
        <table aria-label="Crate versions">
          <tbody>
            {ROWS.map(({ key, label }) => (
              <tr key={key}>
                <th scope="row">{label}</th>
                <td>{ping.data[key]}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </main>
  );
}

export default App;
