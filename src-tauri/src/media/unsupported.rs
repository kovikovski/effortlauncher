//! На остальных ОС (macOS — позже) плеера пока нет: всегда «ничего не играет»,
//! громкость не меняется, визуализатора нет.

use super::{Control, NowPlaying, Volume};
use crate::error::{AppError, Result};

pub async fn now_playing() -> Result<Option<NowPlaying>> {
    Ok(None)
}

pub async fn control(_control: Control) -> Result<()> {
    Ok(())
}

pub async fn art(_client: &reqwest::Client) -> Result<Option<Vec<u8>>> {
    Ok(None)
}

pub struct Source;

pub fn open() -> Result<Source> {
    Err(AppError::Media(
        "визуализатора на этой ОС пока нет".to_string(),
    ))
}

impl Source {
    pub fn rate(&self) -> u32 {
        44_100
    }

    pub fn channels(&self) -> usize {
        2
    }

    pub fn read(&mut self, _samples: &mut Vec<f32>) -> Result<bool> {
        Ok(false)
    }
}

pub async fn volume() -> Result<Option<Volume>> {
    Ok(None)
}

pub async fn set_volume(_level: f32) -> Result<()> {
    Ok(())
}

pub async fn set_muted(_muted: bool) -> Result<()> {
    Ok(())
}
