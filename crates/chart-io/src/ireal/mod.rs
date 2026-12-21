//! iReal Pro: `irealb://` and `irealbook://` links, alone or in an exported HTML
//! playlist.
//!
//! A link holds one song, or a playlist: songs separated by `===`, then the playlist's
//! name. Its text is percent-encoded. Each song is `=`-separated fields:
//!
//! - `irealb://` (current): title, composer, (blank), style, key, (blank), chart,
//!   accompaniment style, tempo, repeats. The chart starts `1r34LbKcu7` and is
//!   obfuscated ([`obfuscation`]).
//! - `irealbook://` (older): title, composer, style, key, (`n`), chart, not shuffled.
//!
//! Conventions iReal uses that we undo: composers are "Last First" (`Kosma Joseph`;
//! two words are swapped back), titles put a leading article last (`Girl From Ipanema,
//! The`), and keys are `C` or `A-` (minor). How the chart becomes bars and sections:
//! [`chart`] and [`structure`]. Exporting writes the same format back ([`export`]).

pub mod obfuscation;

mod chart;
mod export;
mod structure;
mod symbol;

use guidetone_chart_model::Song;

use crate::{
    Export, Exporter, FailedSong, Ids, Import, ImportError, ImportedSong, Importer, Note,
    chord_notes,
};

/// The iReal Pro importer.
#[derive(Debug, Clone, Copy, Default)]
pub struct IReal;

const SCHEMES: [&str; 2] = ["irealb://", "irealbook://"];

/// What iReal Pro writes when a song has no composer.
const NO_COMPOSER: &str = "Composer Unknown";

impl Importer for IReal {
    fn name(&self) -> &'static str {
        "iReal Pro"
    }

    fn detects(&self, input: &str) -> bool {
        SCHEMES.iter().any(|s| input.contains(s))
    }

    fn import(&self, input: &str, ids: &mut dyn Ids) -> Result<Import, ImportError> {
        let links = links(input);
        if links.is_empty() {
            return Err(ImportError::NotThisFormat {
                format: Importer::name(self),
            });
        }
        let mut import = Import {
            collection: None,
            songs: Vec::new(),
            failed: Vec::new(),
        };
        for (current, body) in links {
            let text = percent_decode(&unescape_html(body));
            let mut parts: Vec<&str> = text.split("===").collect();
            if parts.len() > 1 && parts.last().is_some_and(|p| !p.contains('=')) {
                let name = parts.pop().unwrap_or_default().trim();
                if import.collection.is_none() && !name.is_empty() {
                    import.collection = Some(name.to_owned());
                }
            }
            for part in parts.into_iter().filter(|p| !p.trim().is_empty()) {
                match song(part, current, ids) {
                    Ok(song) => import.songs.push(song),
                    Err(failed) => import.failed.push(failed),
                }
            }
        }
        Ok(import)
    }
}

impl Exporter for IReal {
    fn name(&self) -> &'static str {
        "iReal Pro"
    }

    fn export(&self, song: &Song) -> Export {
        export::link(song)
    }
}

/// A page holding iReal Pro links, like the app's own HTML export: opening a link on a
/// device with iReal Pro adds the song. Each entry is (link, text shown).
pub fn html_page(title: &str, links: &[(String, String)]) -> String {
    let escape = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let mut out = format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\"/>\n<title>{}</title>\n</head>\n<body>\n",
        escape(title)
    );
    for (link, text) in links {
        out.push_str(&format!(
            "<p><a href=\"{}\">{}</a></p>\n",
            escape(link),
            escape(text)
        ));
    }
    out.push_str("</body>\n</html>\n");
    out
}

/// Every iReal link in `input`, as (is `irealb://`, text after the scheme).
fn links(input: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut rest = input;
    while let Some((at, scheme)) = SCHEMES
        .iter()
        .filter_map(|s| rest.find(s).map(|i| (i, *s)))
        .min()
    {
        let body = &rest[at + scheme.len()..];
        let end = body
            .find(|c: char| c == '"' || c == '\'' || c == '<' || c == '>' || c.is_whitespace())
            .unwrap_or(body.len());
        out.push((scheme == "irealb://", &body[..end]));
        rest = &body[end..];
    }
    out
}

fn unescape_html(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// `%XX` escapes to bytes, read as UTF-8. `+` stays `+` (it is the augmented sign).
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && let (Some(h), Some(l)) = (
                bytes.get(i + 1).copied().and_then(hex),
                bytes.get(i + 2).copied().and_then(hex),
            )
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// One song's fields.
fn song(text: &str, current: bool, ids: &mut dyn Ids) -> Result<ImportedSong, FailedSong> {
    let fields: Vec<&str> = text.split('=').collect();
    let (title, composer, style, key, chart, tempo) = if current {
        let at = fields
            .iter()
            .position(|f| f.starts_with(obfuscation::PREFIX))
            .ok_or_else(|| FailedSong {
                title: fix_title(fields[0]),
                message: "no chart found".into(),
            })?;
        let field = |i: usize| fields.get(i).copied().filter(|_| i < at).unwrap_or("");
        (
            field(0),
            field(1),
            field(3),
            field(4),
            obfuscation::unscramble(&fields[at][obfuscation::PREFIX.len()..]),
            fields.get(at + 2).and_then(|t| t.trim().parse().ok()),
        )
    } else {
        let fields: Vec<&str> = fields.into_iter().filter(|f| !f.is_empty()).collect();
        if fields.len() < 5 {
            return Err(FailedSong {
                title: fix_title(fields.first().copied().unwrap_or("")),
                message: "too few fields for an irealbook:// song".into(),
            });
        }
        let chart = obfuscation::expand(fields[fields.len() - 1]);
        (fields[0], fields[1], fields[2], fields[3], chart, None)
    };

    let chart = chart::read(&chart);
    if chart.bars.is_empty() {
        return Err(FailedSong {
            title: fix_title(fields_title(text)),
            message: "the chart has no bars".into(),
        });
    }
    let mut song = Song::new(ids.song_id());
    song.meta.title = fix_title(title);
    song.meta.composer = composer_name(composer);
    song.meta.style = style.trim().to_owned();
    song.meta.key = key_name(key);
    song.meta.tempo = tempo.filter(|&t: &u32| t > 0);
    if let Some((beats, unit)) = chart.bars.iter().find_map(|b| b.time) {
        song.meta.time_signature = format!("{beats}/{unit}");
    }
    let mut notes = Vec::new();
    if chart.signs {
        notes.push(Note {
            bar: None,
            message: "Segno and coda signs aren’t imported: the form plays the bars as written."
                .into(),
        });
    }
    structure::build(&mut song, &chart.bars, ids, &mut notes);
    notes.extend(chord_notes(&song));
    Ok(ImportedSong { song, notes })
}

fn fields_title(text: &str) -> &str {
    text.split('=').next().unwrap_or("")
}

/// `Girl From Ipanema, The` → `The Girl From Ipanema`.
fn fix_title(t: &str) -> String {
    let t = t.trim();
    for article in ["The", "A", "An"] {
        if let Some(rest) = t.strip_suffix(&format!(", {article}")) {
            return format!("{article} {rest}");
        }
    }
    t.to_owned()
}

/// `Kosma Joseph` → `Joseph Kosma`. Anything but two words is left as written;
/// `Composer Unknown` is no composer.
fn composer_name(c: &str) -> String {
    if c.trim() == NO_COMPOSER {
        return String::new();
    }
    let words: Vec<&str> = c.split_whitespace().collect();
    match words[..] {
        [last, first] => format!("{first} {last}"),
        _ => words.join(" "),
    }
}

/// `G-` → `G minor`, `Bb` → `Bb major`.
fn key_name(k: &str) -> String {
    let k = k.trim();
    match k.strip_suffix('-') {
        _ if k.is_empty() => String::new(),
        Some(root) => format!("{root} minor"),
        None => format!("{k} major"),
    }
}

#[cfg(test)]
mod tests;
