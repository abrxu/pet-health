use std::{env, path::Path, time::Duration};

use anyhow::{Context, Result, ensure};
use pethealth_common::{MAX_TRANSCRIPT, OPENAI_AUDIO_LIMIT, audio_format};
use reqwest::{
    Client,
    multipart::{Form, Part},
};
use serde::Deserialize;
use tokio::{fs, process::Command};

const CLEAR_AUDIO: &[u8] = include_bytes!("../../../fixtures/nome-claro.mp3");
const AMBIGUOUS_AUDIO: &[u8] = include_bytes!("../../../fixtures/nome-ambiguo.mp3");

pub enum Backend {
    Demo {
        fail_first: bool,
    },
    OpenAi {
        client: Client,
        key: String,
        model: String,
    },
}

#[derive(Deserialize)]
struct Transcript {
    text: String,
}

impl Backend {
    pub fn from_env() -> Result<Self> {
        match env::var("TRANSCRIPTION_BACKEND").as_deref() {
            Ok("demo") => {
                ensure!(
                    env::var("DEMO_MODE").as_deref() == Ok("true"),
                    "O transcritor de demonstração exige DEMO_MODE=true"
                );
                Ok(Self::Demo {
                    fail_first: env::var("DEMO_FAIL_FIRST").as_deref() == Ok("true"),
                })
            }
            Err(env::VarError::NotPresent) | Ok("openai") => {
                let key = env::var("OPENAI_API_KEY").context("Defina OPENAI_API_KEY")?;
                ensure!(!key.trim().is_empty(), "OPENAI_API_KEY está vazia");
                Ok(Self::OpenAi {
                    client: Client::builder()
                        .timeout(Duration::from_secs(120))
                        .redirect(reqwest::redirect::Policy::none())
                        .build()?,
                    key,
                    model: env::var("OPENAI_TRANSCRIPTION_MODEL")
                        .unwrap_or_else(|_| "gpt-transcribe".into()),
                })
            }
            _ => anyhow::bail!("TRANSCRIPTION_BACKEND deve ser demo ou openai"),
        }
    }

    pub async fn transcribe(&self, mime: &str, payload: Vec<u8>, attempt: i32) -> Result<String> {
        let text = match self {
            Self::Demo { fail_first } => {
                tokio::time::sleep(Duration::from_millis(850)).await;
                if payload == CLEAR_AUDIO {
                    ensure!(!*fail_first || attempt != 1, "Falha simulada");
                    include_str!("../../../fixtures/nome-claro.txt").to_owned()
                } else if payload == AMBIGUOUS_AUDIO {
                    include_str!("../../../fixtures/nome-ambiguo.txt").to_owned()
                } else {
                    anyhow::bail!("O modo demo reconhece os arquivos fornecidos no projeto");
                }
            }
            Self::OpenAi { client, key, model } => {
                let (mime, extension) = audio_format(mime).context("Formato incompatível")?;
                if payload.len() <= OPENAI_AUDIO_LIMIT {
                    send(client, key, model, mime, extension, payload).await?
                } else {
                    let dir = tempfile::tempdir()?;
                    let segments = split(dir.path(), &payload, extension).await?;
                    drop(payload);
                    let mut passages = Vec::new();
                    for segment in segments {
                        passages.push(
                            send(
                                client,
                                key,
                                model,
                                "audio/mpeg",
                                "mp3",
                                fs::read(segment).await?,
                            )
                            .await?,
                        );
                    }
                    passages.join("\n\n")
                }
            }
        };
        let text = text.trim();
        ensure!(
            !text.is_empty() && text.len() <= MAX_TRANSCRIPT && !text.contains('\0'),
            "Texto inválido"
        );
        Ok(text.to_owned())
    }
}

async fn send(
    client: &Client,
    key: &str,
    model: &str,
    mime: &str,
    extension: &str,
    bytes: Vec<u8>,
) -> Result<String> {
    ensure!(
        !bytes.is_empty() && bytes.len() <= OPENAI_AUDIO_LIMIT,
        "Áudio fora do limite da API"
    );
    let part = Part::bytes(bytes)
        .file_name(format!("consulta.{extension}"))
        .mime_str(mime)?;
    let response = client
        .post("https://api.openai.com/v1/audio/transcriptions")
        .bearer_auth(key)
        .multipart(
            Form::new()
                .part("file", part)
                .text("model", model.to_owned())
                .text("language", "pt"),
        )
        .send()
        .await?
        .error_for_status()?
        .json::<Transcript>()
        .await?;
    let text = response.text.trim();
    ensure!(!text.is_empty(), "Resposta vazia");
    Ok(text.to_owned())
}

async fn split(dir: &Path, payload: &[u8], extension: &str) -> Result<Vec<std::path::PathBuf>> {
    let demuxer = match extension {
        "m4a" => "mov",
        "webm" => "matroska",
        format => format,
    };
    let input = dir.join("raw-audio");
    fs::write(&input, payload).await?;
    let status = tokio::time::timeout(
        Duration::from_secs(120),
        Command::new("ffmpeg")
            .kill_on_drop(true)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file",
                "-f",
                demuxer,
                "-i",
            ])
            .arg(&input)
            .args([
                "-map",
                "0:a:0",
                "-map_metadata",
                "-1",
                "-ac",
                "1",
                "-ar",
                "24000",
                "-b:a",
                "48k",
                "-f",
                "segment",
                "-segment_time",
                "600",
                "-reset_timestamps",
                "1",
            ])
            .arg(dir.join("part-%05d.mp3"))
            .status(),
    )
    .await??;
    ensure!(status.success(), "Falha ao converter o áudio");
    let mut paths = Vec::new();
    let mut files = fs::read_dir(dir).await?;
    while let Some(file) = files.next_entry().await? {
        let path = file.path();
        if path.extension().is_some_and(|extension| extension == "mp3") {
            let size = file.metadata().await?.len();
            ensure!(
                size > 0 && size <= OPENAI_AUDIO_LIMIT as u64,
                "Segmento fora do limite"
            );
            paths.push(path);
        }
    }
    ensure!(!paths.is_empty(), "Nenhum segmento de áudio");
    paths.sort_unstable();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fails_once_and_reuses_the_same_fixture() {
        let demo = Backend::Demo { fail_first: true };
        assert!(
            demo.transcribe("audio/mpeg", CLEAR_AUDIO.to_vec(), 1)
                .await
                .is_err()
        );
        let clear = demo
            .transcribe("audio/mpeg", CLEAR_AUDIO.to_vec(), 2)
            .await
            .unwrap();
        assert_eq!(crate::names::suggest(&clear).as_deref(), Some("Luna"));
        let ambiguous = demo
            .transcribe("audio/mpeg", AMBIGUOUS_AUDIO.to_vec(), 1)
            .await
            .unwrap();
        assert_eq!(crate::names::suggest(&ambiguous), None);
    }

    #[tokio::test]
    #[ignore = "requer ffmpeg no PATH"]
    async fn compresses_audio_above_openai_limit() {
        let dir = tempfile::tempdir().unwrap();
        let sample = dir.path().join("sample.wav");
        let status = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=160",
                "-ac",
                "2",
                "-ar",
                "48000",
            ])
            .arg(&sample)
            .status()
            .await
            .unwrap();
        assert!(status.success());
        let payload = fs::read(sample).await.unwrap();
        assert!(payload.len() > OPENAI_AUDIO_LIMIT);
        let parts = split(dir.path(), &payload, "wav").await.unwrap();
        assert!(fs::metadata(&parts[0]).await.unwrap().len() < OPENAI_AUDIO_LIMIT as u64);
    }
}
