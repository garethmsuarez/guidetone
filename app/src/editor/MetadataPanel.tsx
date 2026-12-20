import { useRef } from "react";
import { useDocument } from "../document/store";
import type { Meta } from "../model";

type TextField = "title" | "composer" | "key" | "style" | "time_signature";

const TEXT_FIELDS: readonly { field: TextField; label: string }[] = [
  { field: "title", label: "Title" },
  { field: "composer", label: "Composer" },
  { field: "key", label: "Key" },
  { field: "style", label: "Style" },
  { field: "time_signature", label: "Time" },
];

const TIME_SIGNATURE = /^\d+\/\d+$/;

/**
 * Song metadata. Typing in one field is one undo step: each focus starts a new
 * coalescing group.
 */
export function MetadataPanel({ meta }: { meta: Meta }) {
  const edit = useDocument((s) => s.edit);
  const focusCount = useRef(0);
  const group = useRef("");
  const startGroup = (field: string) => () => {
    focusCount.current += 1;
    group.current = `meta.${field}#${String(focusCount.current)}`;
  };

  return (
    <fieldset className="metadata">
      <legend>Song</legend>
      {TEXT_FIELDS.map(({ field, label }) => (
        <label key={field}>
          {label}
          <input
            value={meta[field]}
            aria-invalid={field === "time_signature" && !TIME_SIGNATURE.test(meta[field])}
            onFocus={startGroup(field)}
            onChange={(e) => {
              const value = e.target.value;
              edit(
                `Edit ${label.toLowerCase()}`,
                (s) => {
                  s.meta[field] = value;
                },
                group.current,
              );
            }}
          />
        </label>
      ))}
      <label>
        Tempo
        <input
          type="number"
          min={1}
          value={meta.tempo ?? ""}
          onFocus={startGroup("tempo")}
          onChange={(e) => {
            const n = Number.parseInt(e.target.value, 10);
            edit(
              "Edit tempo",
              (s) => {
                if (Number.isFinite(n) && n > 0) s.meta.tempo = n;
                else delete s.meta.tempo;
              },
              group.current,
            );
          }}
        />
      </label>
      <label className="wide">
        Tags
        <input
          placeholder="comma-separated"
          defaultValue={meta.tags.join(", ")}
          key={meta.tags.join("\u0000")}
          onFocus={startGroup("tags")}
          onBlur={(e) => {
            const tags = e.target.value
              .split(",")
              .map((t) => t.trim())
              .filter((t) => t !== "");
            edit("Edit tags", (s) => {
              s.meta.tags = tags;
            });
          }}
        />
      </label>
    </fieldset>
  );
}
