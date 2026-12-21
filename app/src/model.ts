// Names for the generated types (src/generated/bindings.ts). Nothing is redefined
// here: Rust is the source of truth.
//
// Many Rust types come in two shapes: `_Serialize` (what Rust sends, every field
// present) and `_Deserialize` (what Rust accepts, with defaults optional). Data that
// came from Rust, like the open document, uses the `_Serialize` shape; arguments we
// build to send use `_Deserialize`. Unknown fields from newer files aren't in these
// types, but they ride along on the objects and survive copy-on-write edits, so
// saving keeps them.
import type {
  BarCell,
  BarreView,
  ChordDiagram_Serialize,
  ChordVoicings_Serialize,
  Diagram_Serialize,
  GuitarPin_Serialize,
  GuitarView_Serialize,
  PianoPin_Serialize,
  PianoView_Serialize,
  PinnedInfo,
  VoicingPin_Serialize,
  VoicingSettings,
  ChordLabel_Serialize,
  FunctionName,
  Label_Serialize,
  SectionKey,
  SongAnalysis_Serialize,
  UnitKindName,
  UnitView_Serialize,
  SuggestionView,
  EditView,
  NextChordView,
  BarChord,
  Bar_Serialize,
  ChordEvent,
  ChordId,
  CommandError,
  Ending_Serialize,
  Facets,
  Issue,
  LibraryChanged,
  LibraryInfo,
  Meta_Serialize,
  ParsedBar,
  ParsedChord_Serialize,
  Section_Serialize,
  SetlistEntry,
  SetlistFile_Serialize,
  Setlist_Serialize,
  Severity,
  SongFilters_Deserialize,
  SongSummary_Serialize,
  Song_Serialize,
  TextApplied_Serialize,
  BarPlace_Serialize,
  FailedSong,
  ImportSource,
  ImportedFile_Serialize,
  ImportedSong_Serialize,
  Import_Serialize,
  Note_Serialize,
  Export_Serialize,
  ExportFormat,
} from "./generated/bindings";

// The song document.
export type Song = Song_Serialize;
export type Meta = Meta_Serialize;
export type Section = Section_Serialize;
export type Ending = Ending_Serialize;
export type Bar = Bar_Serialize;
export type { ChordEvent, ChordId };

// Pinned voicings (`voicing_overrides`), and voicings for a chord.
export type VoicingPin = VoicingPin_Serialize;
export type PianoPin = PianoPin_Serialize;
export type GuitarPin = GuitarPin_Serialize;
export type ChordVoicings = ChordVoicings_Serialize;
export type ChordDiagram = ChordDiagram_Serialize;
export type Diagram = Diagram_Serialize;
export type PianoView = PianoView_Serialize;
export type GuitarView = GuitarView_Serialize;
export type { BarreView, PinnedInfo, VoicingSettings };

// Harmonic analysis: section keys, roman numerals and functions, ii–V units.
export type SongAnalysis = SongAnalysis_Serialize;
export type ChordLabel = ChordLabel_Serialize;
export type Label = Label_Serialize;
export type UnitView = UnitView_Serialize;
export type { FunctionName, SectionKey, UnitKindName };

// Reharmonization suggestions for a selection; accepting one is an app edit.
export type { EditView, NextChordView, SuggestionView };

// Reading what the user types: one bar (`Cm7(3) F7`) and chord symbols.
export type ParsedChord = ParsedChord_Serialize;
export type { BarCell, BarChord, ParsedBar };
export type TextApplied = TextApplied_Serialize;

// Validation.
export type { Issue, Severity };

// The library.
export type SongSummary = SongSummary_Serialize;
export type SongFilters = SongFilters_Deserialize;
export type Setlist = Setlist_Serialize;
export type SetlistFile = SetlistFile_Serialize;
export type { CommandError, Facets, LibraryChanged, LibraryInfo, SetlistEntry };

// Importing from other apps: what was read (with a report per song), then what was saved.
export type Import = Import_Serialize;
export type ImportedSong = ImportedSong_Serialize;
export type ImportNote = Note_Serialize;
export type BarPlace = BarPlace_Serialize;

export type ImportedFile = ImportedFile_Serialize;
export type { FailedSong, ImportSource };

// Exporting to other apps: the text, and what the format couldn't hold.
export type Export = Export_Serialize;
export type { ExportFormat };

/** A sentence for the user describing a failed command. */
export function errorMessage(error: CommandError): string {
  return error.kind === "no_library" ? "No library folder is open." : error.message;
}
