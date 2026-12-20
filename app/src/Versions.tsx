import { useEffect, useState } from "react";
import { commands, type PingResponse } from "./generated/bindings";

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

/** The version of every linked crate, from the `ping` health check. */
export function Versions() {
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

  if (ping.status === "loading") return <p>Connecting to core…</p>;
  if (ping.status === "error") return <p role="alert">Core unavailable: {ping.message}</p>;
  return (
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
  );
}
