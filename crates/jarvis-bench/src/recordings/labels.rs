//! A recording session's `labels.jsonl`, as the recording page writes it:
//! one line per session start (the microphone and its settings), then one
//! per WAV file, with what was said in it.
//!
//! ```text
//! {"type":"session","session":"…","speaker":"…","device":"…",…}
//! {"audio":"moi/serie/bloc01/bloc.wav","section":"serie","text":"Jarvis","cues_s":[1.5,4.0,…],…}
//! {"audio":"moi/serie/bloc01/bloc01-01.wav","section":"serie-clip","text":"Jarvis","block":"bloc01","cue":1}
//! {"audio":"moi/pieges/piege-001.wav","section":"piege","text":"Gervais","problems":[…]}
//! {"audio":"ambiance/ambiance-01.wav","section":"ambient","duration_s":301.5}
//! ```

use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

/// What a recording holds, from its `section`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum Section {
    /// The name said alone again and again, one cue per time it is said.
    #[serde(rename = "serie")]
    Series,
    /// One name of a series, cut out around its cue.
    #[serde(rename = "serie-clip")]
    SeriesClip,
    /// A word or a sentence near the name, or speaking of Jarvis: a trap
    /// for the wake.
    #[serde(rename = "piege")]
    Trap,
    /// The room with nobody speaking to Jarvis.
    #[serde(rename = "ambient")]
    Ambient,
}

/// A session start: kept to be refused if malformed, never read.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "read to check the line; the bench reports no device detail"
)]
struct SessionLine {
    r#type: SessionType,
    session: String,
    speaker: String,
    device: String,
    browser_rate: u32,
    settings: serde_json::Map<String, serde_json::Value>,
    #[serde(rename = "userAgent")]
    user_agent: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SessionType {
    Session,
}

/// A recording's line: every field is checked, some are not reported.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "the speaker, the note and the clip's place in its series are not measured"
)]
struct ClipLine {
    audio: String,
    speaker: String,
    section: Section,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    cues_s: Option<Vec<f64>>,
    #[serde(default)]
    problems: Option<Vec<String>>,
    #[serde(default)]
    block: Option<String>,
    #[serde(default)]
    cue: Option<u32>,
    #[serde(default)]
    duration_s: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Line {
    Session(#[expect(dead_code, reason = "checked, never read")] SessionLine),
    Clip(ClipLine),
}

/// One recording to replay.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// The WAV file.
    pub path: PathBuf,
    /// What it holds.
    pub section: Section,
    /// What was said, if anything.
    pub text: Option<String>,
    /// When each name of a series starts, in seconds.
    pub cues: Vec<f64>,
    /// Whether the recording page flagged a problem with it (speech cut,
    /// noise).
    pub flagged: bool,
}

/// An unreadable `labels.jsonl`.
#[derive(Debug, thiserror::Error)]
pub enum LabelsError {
    /// The file cannot be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// A line is not a session or a recording.
    #[error("line {line} of {path}: {reason}")]
    Line {
        /// The file.
        path: PathBuf,
        /// The line, from 1.
        line: usize,
        /// Why, without the line's content.
        reason: String,
    },
}

/// The recordings listed in `dir/labels.jsonl`, in their order.
///
/// # Errors
///
/// [`LabelsError`] for a file that cannot be read, a line that is neither a
/// session nor a recording, or an audio path that leaves `dir`.
pub fn read(dir: &Path) -> Result<Vec<Clip>, LabelsError> {
    let path = dir.join("labels.jsonl");
    let content = std::fs::read_to_string(&path).map_err(|source| LabelsError::Read {
        path: path.clone(),
        source,
    })?;
    parse(dir, &path, &content)
}

fn parse(dir: &Path, path: &Path, content: &str) -> Result<Vec<Clip>, LabelsError> {
    let mut clips = Vec::new();
    for (index, raw) in content.lines().enumerate() {
        if raw.trim().is_empty() {
            continue;
        }
        let refuse = |reason: String| LabelsError::Line {
            path: path.to_owned(),
            line: index + 1,
            reason,
        };
        // The category only: serde's message may quote the line, which is
        // what was said.
        let line: Line = serde_json::from_str(raw).map_err(|error| {
            refuse(format!(
                "not a session or a recording ({:?})",
                error.classify()
            ))
        })?;
        let Line::Clip(clip) = line else {
            continue;
        };
        let audio = Path::new(&clip.audio);
        if !audio
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
        {
            return Err(refuse("audio path outside the session's folder".to_owned()));
        }
        clips.push(Clip {
            path: dir.join(audio),
            section: clip.section,
            text: clip.text,
            cues: clip.cues_s.unwrap_or_default(),
            flagged: clip.problems.is_some_and(|problems| !problems.is_empty()),
        });
    }
    Ok(clips)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{LabelsError, Section, parse};

    const SESSION: &str = r#"{"type":"session","session":"2026-01-01T00:00:00Z","speaker":"a","device":"mic","browser_rate":48000,"settings":{"sampleRate":48000},"userAgent":"x"}"#;

    #[test]
    fn each_section_is_read_and_sessions_are_skipped() {
        let content = [
            SESSION,
            r#"{"audio":"moi/serie/bloc01/bloc.wav","speaker":"a","section":"serie","text":"Jarvis","note":"","cues_s":[1.5,4.0],"problems":[]}"#,
            r#"{"audio":"moi/serie/bloc01/bloc01-01.wav","speaker":"a","section":"serie-clip","text":"Jarvis","note":"","block":"bloc01","cue":1}"#,
            r#"{"audio":"moi/pieges/piege-001.wav","speaker":"a","section":"piege","text":"Gervais","note":"","problems":["parole coupée"]}"#,
            r#"{"audio":"ambiance/ambiance-01.wav","speaker":"a","section":"ambient","duration_s":3.5}"#,
        ]
        .join("\n");
        let clips = parse(Path::new("s"), Path::new("s/labels.jsonl"), &content).expect("valid");
        let sections: Vec<Section> = clips.iter().map(|clip| clip.section).collect();
        assert_eq!(
            sections,
            [
                Section::Series,
                Section::SeriesClip,
                Section::Trap,
                Section::Ambient
            ]
        );
        assert_eq!(clips[0].cues, [1.5, 4.0]);
        assert!(!clips[0].flagged);
        assert!(clips[2].flagged);
        assert_eq!(clips[3].text, None);
        assert_eq!(clips[1].path, Path::new("s/moi/serie/bloc01/bloc01-01.wav"));
    }

    #[test]
    fn an_unknown_field_is_refused_without_quoting_the_line() {
        let content =
            r#"{"audio":"a.wav","speaker":"a","section":"piege","text":"secret words","extra":1}"#;
        let error =
            parse(Path::new("s"), Path::new("s/labels.jsonl"), content).expect_err("unknown field");
        assert!(matches!(error, LabelsError::Line { line: 1, .. }));
        assert!(!error.to_string().contains("secret"));
    }

    #[test]
    fn an_audio_path_leaving_the_folder_is_refused() {
        for audio in ["../a.wav", "/etc/a.wav"] {
            let content =
                format!(r#"{{"audio":"{audio}","speaker":"a","section":"piege","text":"x"}}"#);
            assert!(
                parse(Path::new("s"), Path::new("s/labels.jsonl"), &content).is_err(),
                "{audio}"
            );
        }
    }
}
