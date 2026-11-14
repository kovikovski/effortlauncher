//! Linux: звук системы для визуализатора и громкость.
//!
//! Своих звуковых библиотек не тянем — работаем через стандартные программы, которые есть
//! почти в любом дистрибутиве и одинаково работают на PulseAudio и PipeWire:
//! - `parec` (pulseaudio-utils / libpulse) записывает «монитор» выхода — то, что слышно;
//!   на PipeWire он ходит через pipewire-pulse;
//! - громкость — `wpctl` (PipeWire), а если его нет — `pactl` (PulseAudio).
//!
//! Нет программы — нет визуализатора или громкости, остальное работает.

use std::io::{ErrorKind, Read};
use std::process::{Child, ChildStdout, Command, Stdio};

use super::Volume;
use crate::error::{AppError, Result};

const RATE: u32 = 44_100;
const CHANNELS: usize = 2;
/// Устройство `parec`: монитор выхода по умолчанию — и у PulseAudio, и у pipewire-pulse.
const MONITOR: &str = "@DEFAULT_MONITOR@";

/// Поток звука с выхода системы.
pub struct Source {
    child: Child,
    stdout: ChildStdout,
    /// Хвост из прошлого чтения, если отсчёт пришёл не целиком.
    leftover: Vec<u8>,
    bytes: Vec<u8>,
}

pub fn open() -> Result<Source> {
    let mut child = Command::new("parec")
        .args([
            "--device",
            MONITOR,
            "--format=float32le",
            &format!("--rate={RATE}"),
            &format!("--channels={CHANNELS}"),
            // Без этого parec копит звук большими кусками и полоски запаздывают.
            "--latency-msec=15",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| match err.kind() {
            ErrorKind::NotFound => AppError::Media("нет программы parec".to_string()),
            _ => AppError::Media(format!("parec не запустился: {err}")),
        })?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AppError::Media("parec без вывода".to_string()))?;
    Ok(Source {
        child,
        stdout,
        leftover: Vec::new(),
        bytes: vec![0; 4096],
    })
}

impl Source {
    pub fn rate(&self) -> u32 {
        RATE
    }

    pub fn channels(&self) -> usize {
        CHANNELS
    }

    /// Ждёт следующую порцию звука и дописывает её в `samples`. `false` — звук кончился.
    /// parec шлёт данные непрерывно (в тишине — нули), поэтому чтение не зависает.
    pub fn read(&mut self, samples: &mut Vec<f32>) -> Result<bool> {
        let count = loop {
            match self.stdout.read(&mut self.bytes) {
                Ok(count) => break count,
                Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                Err(err) => return Err(err.into()),
            }
        };
        if count == 0 {
            return Ok(false);
        }
        self.leftover.extend_from_slice(&self.bytes[..count]);
        let (whole, _) = self.leftover.as_chunks::<4>();
        samples.extend(whole.iter().map(|bytes| f32::from_le_bytes(*bytes)));
        let used = whole.len() * 4;
        self.leftover.drain(..used);
        Ok(true)
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Громкость выхода по умолчанию. `None` — ни wpctl, ни pactl нет.
pub async fn volume() -> Result<Option<Volume>> {
    if let Some(output) = run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).await? {
        return Ok(parse_wpctl(&output));
    }
    let Some(level) = run("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]).await? else {
        return Ok(None);
    };
    let muted = run("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]).await?;
    Ok(parse_pactl_volume(&level).map(|level| Volume {
        level,
        muted: muted.as_deref().is_some_and(parse_pactl_mute),
    }))
}

pub async fn set_volume(level: f32) -> Result<()> {
    let level = level.clamp(0.0, 1.0);
    let wpctl = format!("{level:.2}");
    if run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &wpctl])
        .await?
        .is_some()
    {
        return Ok(());
    }
    let pactl = format!("{}%", (level * 100.0).round());
    run("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &pactl])
        .await?
        .map(drop)
        .ok_or_else(no_mixer)
}

pub async fn set_muted(muted: bool) -> Result<()> {
    let flag = if muted { "1" } else { "0" };
    if run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", flag])
        .await?
        .is_some()
    {
        return Ok(());
    }
    run("pactl", &["set-sink-mute", "@DEFAULT_SINK@", flag])
        .await?
        .map(drop)
        .ok_or_else(no_mixer)
}

fn no_mixer() -> AppError {
    AppError::Media("нет ни wpctl, ни pactl".to_string())
}

/// Запускает программу и возвращает её вывод. `None` — такой программы нет.
async fn run(program: &str, args: &[&str]) -> Result<Option<String>> {
    let output = match tokio::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .await
    {
        Ok(output) => output,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(AppError::Media(format!("{program}: {err}"))),
    };
    if !output.status.success() {
        return Err(AppError::Media(format!(
            "{program}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned()))
}

/// `Volume: 0.52` или `Volume: 0.52 [MUTED]` (wpctl). Больше 100% не показываем.
fn parse_wpctl(output: &str) -> Option<Volume> {
    let rest = output.trim().strip_prefix("Volume:")?.trim();
    let level: f32 = rest.split_whitespace().next()?.parse().ok()?;
    Some(Volume {
        level: level.clamp(0.0, 1.0),
        muted: rest.contains("[MUTED]"),
    })
}

/// `Volume: front-left: 34284 /  52% / -16.88 dB,   front-right: …` (pactl) — первый процент.
fn parse_pactl_volume(output: &str) -> Option<f32> {
    let percent = output.split('%').next()?;
    let number = percent.rsplit(|c: char| !c.is_ascii_digit()).next()?;
    let value: f32 = number.parse().ok()?;
    Some((value / 100.0).clamp(0.0, 1.0))
}

/// `Mute: yes` / `Mute: no` (pactl; слово переводится, но «yes» есть почти всегда).
fn parse_pactl_mute(output: &str) -> bool {
    output.trim().strip_prefix("Mute:").map(str::trim) == Some("yes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "нужны parec и звуковой сервер (PulseAudio или PipeWire)"]
    fn system_sound_is_captured() {
        let mut source = open().unwrap();
        let mut samples = Vec::new();
        let started = std::time::Instant::now();
        while started.elapsed() < std::time::Duration::from_millis(300) {
            assert!(source.read(&mut samples).unwrap());
        }
        // За 0,3 с — примерно 0,3 × 44100 × 2 отсчётов (parec шлёт и тишину).
        let expected = RATE as usize * CHANNELS * 3 / 10;
        assert!(
            samples.len() > expected / 2,
            "{} из ~{expected}",
            samples.len()
        );
    }

    #[tokio::test]
    #[ignore = "нужны wpctl или pactl и звуковой сервер"]
    async fn system_volume_is_read() {
        let volume = volume().await.unwrap().expect("громкость");
        assert!((0.0..=1.0).contains(&volume.level));
    }

    #[test]
    fn wpctl_output_is_understood() {
        assert_eq!(
            parse_wpctl("Volume: 0.52\n"),
            Some(Volume {
                level: 0.52,
                muted: false
            })
        );
        assert_eq!(
            parse_wpctl("Volume: 0.30 [MUTED]\n"),
            Some(Volume {
                level: 0.3,
                muted: true
            })
        );
        assert_eq!(parse_wpctl("Volume: 1.40").map(|v| v.level), Some(1.0));
        assert_eq!(parse_wpctl("что-то другое"), None);
    }

    #[test]
    fn pactl_output_is_understood() {
        let volume = "Volume: front-left: 34284 /  52% / -16.88 dB,   front-right: 34284 /  52% / -16.88 dB\n        balance 0.00\n";
        assert_eq!(parse_pactl_volume(volume), Some(0.52));
        assert_eq!(
            parse_pactl_volume("Volume: mono: 65536 / 100% / 0.00 dB"),
            Some(1.0)
        );
        assert_eq!(parse_pactl_volume("ничего"), None);
        assert!(parse_pactl_mute("Mute: yes\n"));
        assert!(!parse_pactl_mute("Mute: no\n"));
    }
}
