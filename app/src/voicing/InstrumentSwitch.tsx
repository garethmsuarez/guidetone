import { useVoicingSettings, type Instrument } from "./settings";

/** Piano or guitar, and the capo for guitar: shared by the panel and the chart diagrams. */
export function InstrumentSwitch() {
  const instrument = useVoicingSettings((s) => s.instrument);
  const setInstrument = useVoicingSettings((s) => s.setInstrument);
  const capo = useVoicingSettings((s) => s.capo);
  const setCapo = useVoicingSettings((s) => s.setCapo);
  return (
    <div className="instrument-row">
      <div className="view-switch" role="group" aria-label="Instrument">
        {(["piano", "guitar"] as const satisfies readonly Instrument[]).map((i) => (
          <button
            key={i}
            type="button"
            aria-pressed={instrument === i}
            onClick={() => {
              setInstrument(i);
            }}
          >
            {i === "piano" ? "Piano" : "Guitar"}
          </button>
        ))}
      </div>
      {instrument === "guitar" && (
        <label>
          Capo
          <select
            value={capo}
            onChange={(e) => {
              setCapo(Number(e.target.value));
            }}
          >
            {Array.from({ length: 10 }, (_, n) => (
              <option key={n} value={n}>
                {n === 0 ? "none" : String(n)}
              </option>
            ))}
          </select>
        </label>
      )}
    </div>
  );
}
