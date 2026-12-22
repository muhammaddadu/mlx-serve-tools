use crate::{Job, node, queue};
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

/// Queue up to 32 named files. Use short unique names visible in the queue.
/// Each group is optional. Processing order is shots, narration, sounds, then music.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    #[serde(default)]
    shots: Vec<Shot>,
    #[serde(default)]
    narration: Vec<Take>,
    #[serde(default)]
    sounds: Vec<Sound>,
    #[serde(default)]
    music: Vec<Track>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Shot {
    name: String,
    /// Describe one continuous shot.
    prompt: String,
    /// preview, standard (default), or hd.
    quality: Option<String>,
    seed: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Take {
    name: String,
    /// Full script for one continuous take, up to 1500 characters.
    text: String,
    /// emma (default), cove, george, vivian, ryan, serena, aiden or design.
    voice: Option<String>,
    /// Accent and performance for design (default with direction) or delivery for vivian, ryan, serena or aiden.
    direction: Option<String>,
    /// Saved name from mlx_voices. Omit voice and direction when using a reference.
    reference: Option<String>,
    seed: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Sound {
    name: String,
    /// Describe one standalone sound layer, such as ambience, foley or a transition.
    prompt: String,
    #[schemars(range(min = 1, max = 30))]
    seconds: Option<u32>,
    seed: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Track {
    name: String,
    /// Describe the style, instruments, mood and tempo for ACE-Music V1 Flash.
    prompt: String,
    /// Optional sung words. Omit for an instrumental.
    #[schemars(length(min = 1, max = 10000))]
    lyrics: Option<String>,
    /// Target length in seconds. Defaults to 30.
    #[schemars(range(min = 5, max = 600))]
    seconds: Option<u32>,
    seed: Option<u32>,
}

impl Batch {
    pub fn generate(self) -> Result<Value> {
        let count = self.shots.len() + self.narration.len() + self.sounds.len() + self.music.len();
        ensure!((1..=32).contains(&count), "Provide 1 to 32 jobs per batch");
        let mut names = HashSet::new();
        let mut items = Vec::with_capacity(count);
        let mut add = |name: String, job: Job| -> Result<()> {
            let name = name.trim();
            ensure!(
                (1..=48).contains(&name.chars().count()) && !name.chars().any(char::is_control),
                "Use a single line of 1 to 48 characters for each name"
            );
            ensure!(
                names.insert(name.to_lowercase()),
                "Duplicate job name: {name}"
            );
            job.validate()
                .with_context(|| format!("Invalid job {name}"))?;
            items.push((name.to_owned(), job));
            Ok(())
        };
        for shot in self.shots {
            add(
                shot.name,
                Job {
                    kind: "video".into(),
                    input: shot.prompt,
                    quality: shot.quality,
                    seed: shot.seed,
                    ..Job::default()
                },
            )?;
        }
        for take in self.narration {
            let voice = take
                .voice
                .or_else(|| take.direction.as_ref().map(|_| "design".into()));
            add(
                take.name,
                Job {
                    kind: "voice".into(),
                    input: take.text,
                    voice,
                    instructions: take.direction,
                    reference: take.reference,
                    seed: take.seed,
                    ..Job::default()
                },
            )?;
        }
        for sound in self.sounds {
            add(
                sound.name,
                Job {
                    kind: "sound".into(),
                    input: sound.prompt,
                    seconds: sound.seconds,
                    seed: sound.seed,
                    ..Job::default()
                },
            )?;
        }
        for track in self.music {
            add(
                track.name,
                Job {
                    kind: "music".into(),
                    input: track.prompt,
                    lyrics: track.lyrics,
                    seconds: track.seconds,
                    seed: track.seed,
                    ..Job::default()
                },
            )?;
        }
        node()?;
        queue::submit_batch(items)
    }
}
