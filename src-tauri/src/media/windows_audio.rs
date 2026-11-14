//! Windows: звук системы для визуализатора и громкость.
//!
//! - Визуализатор — WASAPI loopback: Windows отдаёт копию того, что играет на выходе по
//!   умолчанию (как «запись с динамиков»). Никаких драйверов и «стерео микшеров» не нужно.
//! - Громкость — `IAudioEndpointVolume` того же выхода: тот же ползунок, что в трее.
//!
//! Всё это COM: объект живёт в потоке, где создан. Источник звука создаётся и читается в
//! потоке визуализатора, громкость — в потоке пула (`spawn_blocking`).

use std::time::Duration;

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::core::GUID;

use super::Volume;
use crate::error::{AppError, Result};

const WAVE_FORMAT_PCM: u16 = 1;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
/// Подтипы формата WAVE_FORMAT_EXTENSIBLE (KSDATAFORMAT_SUBTYPE_*): целые и с плавающей точкой.
const SUBTYPE_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
const SUBTYPE_IEEE_FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
/// Сколько звука Windows копит для нас, в единицах по 100 нс: 0,2 с.
const BUFFER_100NS: i64 = 2_000_000;
/// Windows отдаёт звук пакетами по ~10 мс — забираем примерно с той же частотой.
const POLL: Duration = Duration::from_millis(10);

#[derive(Clone, Copy)]
enum SampleFormat {
    F32,
    I16,
}

/// Поток звука с выхода системы.
pub struct Source {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    rate: u32,
    channels: usize,
    format: SampleFormat,
}

fn media_error(err: windows::core::Error) -> AppError {
    AppError::Media(err.to_string())
}

/// В потоке пула COM ещё не включён. Повторный вызов в том же потоке безвреден.
fn init_com() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn default_output() -> windows::core::Result<IMMDevice> {
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
    unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
}

pub fn open() -> Result<Source> {
    init_com();
    open_loopback().map_err(media_error)?
}

fn open_loopback() -> windows::core::Result<Result<Source>> {
    let device = default_output()?;
    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }?;
    // Формат, в котором Windows сама смешивает звук: в нём loopback и отдаёт данные.
    let mix = unsafe { client.GetMixFormat() }?;
    let format = sample_format(mix);
    let header = unsafe { *mix };
    let started = unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            BUFFER_100NS,
            0,
            mix,
            None,
        )
    };
    unsafe { CoTaskMemFree(Some(mix as *const _)) };
    started?;

    let Some(format) = format else {
        return Ok(Err(AppError::Media(
            "звук системы в формате, который визуализатор не понимает".to_string(),
        )));
    };
    let capture: IAudioCaptureClient = unsafe { client.GetService() }?;
    unsafe { client.Start() }?;
    Ok(Ok(Source {
        client,
        capture,
        rate: header.nSamplesPerSec,
        channels: usize::from(header.nChannels),
        format,
    }))
}

/// 32-битные дробные или 16-битные целые — в общем режиме Windows почти всегда отдаёт первые.
fn sample_format(mix: *const WAVEFORMATEX) -> Option<SampleFormat> {
    let header = unsafe { *mix };
    let (tag, bits) = (header.wFormatTag, header.wBitsPerSample);
    let subtype = if tag == WAVE_FORMAT_EXTENSIBLE {
        let extensible = unsafe { *(mix as *const WAVEFORMATEXTENSIBLE) };
        Some(extensible.SubFormat)
    } else {
        None
    };
    let float = tag == WAVE_FORMAT_IEEE_FLOAT || subtype == Some(SUBTYPE_IEEE_FLOAT);
    let integer = tag == WAVE_FORMAT_PCM || subtype == Some(SUBTYPE_PCM);
    match bits {
        32 if float => Some(SampleFormat::F32),
        16 if integer => Some(SampleFormat::I16),
        _ => None,
    }
}

impl Source {
    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Забирает накопившийся звук в `samples`. Когда ничего не играет, Windows не присылает
    /// ничего — тогда возвращаемся с пустыми руками, а полоски в интерфейсе опускаются сами.
    pub fn read(&mut self, samples: &mut Vec<f32>) -> Result<bool> {
        std::thread::sleep(POLL);
        self.drain(samples).map_err(media_error)?;
        Ok(true)
    }

    fn drain(&mut self, samples: &mut Vec<f32>) -> windows::core::Result<()> {
        while unsafe { self.capture.GetNextPacketSize() }? > 0 {
            let mut data = std::ptr::null_mut();
            let mut frames = 0u32;
            let mut flags = 0u32;
            unsafe {
                self.capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
            }?;
            let count = frames as usize * self.channels;
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            if silent || data.is_null() {
                samples.extend(std::iter::repeat_n(0.0, count));
            } else {
                match self.format {
                    SampleFormat::F32 => samples.extend_from_slice(unsafe {
                        std::slice::from_raw_parts(data as *const f32, count)
                    }),
                    SampleFormat::I16 => samples.extend(
                        unsafe { std::slice::from_raw_parts(data as *const i16, count) }
                            .iter()
                            .map(|&sample| f32::from(sample) / 32_768.0),
                    ),
                }
            }
            unsafe { self.capture.ReleaseBuffer(frames) }?;
        }
        Ok(())
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

/// Делает что-то с громкостью выхода по умолчанию в потоке пула.
async fn with_endpoint<T, F>(work: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce(&IAudioEndpointVolume) -> windows::core::Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        init_com();
        let endpoint: IAudioEndpointVolume =
            unsafe { default_output()?.Activate(CLSCTX_ALL, None) }?;
        work(&endpoint)
    })
    .await
    .map_err(|err| AppError::Media(err.to_string()))?
    .map_err(media_error)
}

pub async fn volume() -> Result<Option<Volume>> {
    with_endpoint(|endpoint| {
        Ok(Volume {
            level: unsafe { endpoint.GetMasterVolumeLevelScalar() }?,
            muted: unsafe { endpoint.GetMute() }?.as_bool(),
        })
    })
    .await
    .map(Some)
}

pub async fn set_volume(level: f32) -> Result<()> {
    with_endpoint(move |endpoint| unsafe {
        endpoint.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null())
    })
    .await
}

pub async fn set_muted(muted: bool) -> Result<()> {
    with_endpoint(move |endpoint| unsafe { endpoint.SetMute(muted, std::ptr::null()) }).await
}
