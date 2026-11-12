//! На остальных ОС (macOS — позже) плеера пока нет: всегда «ничего не играет».

use super::{Control, NowPlaying};
use crate::error::Result;

pub async fn now_playing() -> Result<Option<NowPlaying>> {
    Ok(None)
}

pub async fn control(_control: Control) -> Result<()> {
    Ok(())
}

pub async fn art(_client: &reqwest::Client) -> Result<Option<Vec<u8>>> {
    Ok(None)
}
