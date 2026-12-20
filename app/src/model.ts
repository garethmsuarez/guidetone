// Names for the generated song-model types (src/generated/bindings.ts). Nothing is
// redefined here: Rust is the source of truth.
//
// Rust sends every field (the `_Serialize` shape) and accepts a document with defaults
// left out (`_Deserialize`). The open document is always what Rust sent, so app code uses
// the `_Serialize` shapes. Unknown fields from newer files are not in these types, but
// they ride along on the objects and survive copy-on-write edits, so saving keeps them.
import type {
  Bar_Serialize,
  ChordEvent,
  ChordId,
  Ending_Serialize,
  JsonValue,
  Meta_Serialize,
  Section_Serialize,
  Song_Serialize,
} from "./generated/bindings";

export type Song = Song_Serialize;
export type Meta = Meta_Serialize;
export type Section = Section_Serialize;
export type Ending = Ending_Serialize;
export type Bar = Bar_Serialize;
export type { ChordEvent, ChordId, JsonValue };
