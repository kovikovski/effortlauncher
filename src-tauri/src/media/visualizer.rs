//! Визуализатор «как cava»: что звучит в системе → полоски спектра по бокам плеера.
//!
//! Звук берётся с выхода системы (то, что слышно в наушниках), а не с микрофона: на Linux —
//! `parec` с монитора звуковой карты (PulseAudio или PipeWire через pipewire-pulse), на
//! Windows — WASAPI loopback. Дальше всё одинаково и от ОС не зависит (этот файл):
//! окно в 2048 отсчётов → быстрое преобразование Фурье → частоты раскладываются по полоскам
//! в логарифмическом масштабе (как слышит ухо) → громкость подстраивается сама → полоски
//! взлетают сразу, а падают плавно.

use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use super::audio;
use crate::error::{AppError, Result};

/// Сколько полосок на канал можно попросить (слева — левый канал, справа — правый).
/// Интерфейс просит больше, когда окно широкое и полосе есть где растянуться.
pub const BARS: std::ops::RangeInclusive<usize> = 4..=64;
/// Кадров в секунду: чаще глаз не заметит, а интерфейсу лишняя работа.
pub const FPS: u32 = 60;

/// Окно преобразования Фурье: 2048 отсчётов при 44,1–48 кГц — это ~45 мс звука и шаг
/// по частоте ~22 Гц. Меньше — басы сливаются в одну полоску, больше — полоски запаздывают.
const FFT_SIZE: usize = 2048;
/// Что показывать: ниже 50 Гц почти ничего не слышно, выше 12 кГц почти ничего не играет.
const LOW_HZ: f32 = 50.0;
const HIGH_HZ: f32 = 12_000.0;
/// Насколько быстро падают полоски: доля высоты за кадр.
const FALL_PER_FRAME: f32 = 0.035;
/// Автогромкость: «самый громкий уровень» за кадр забывается на эту долю — при 60 кадрах
/// в секунду наполовину за ~1,7 с. Тихая песня после громкой снова «во весь рост» через
/// пару секунд, а один громкий удар не прижимает полоски надолго.
const REFERENCE_DECAY: f32 = 0.993;
/// Ниже этого автогромкость не опускается — иначе в тишине раздувала бы шум до потолка.
const MIN_REFERENCE: f32 = 0.02;

/// Сколько ждать, пока звук системы откроется.
const OPEN_TIMEOUT: Duration = Duration::from_secs(3);

/// Визуализатор, который сейчас слушает звук. Один на всё приложение: интерфейс включает
/// его, пока играет музыка и окно видно, и выключает, когда музыка встала.
#[derive(Clone, Default)]
pub struct Visualizer {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    /// Номер текущего запуска и его флаг «хватит».
    current: Mutex<Option<(u64, Arc<AtomicBool>)>>,
    last_id: AtomicU64,
}

impl Visualizer {
    /// Начинает слушать звук системы: кадры по `bars` полосок на канал уходят в `on_frame`,
    /// пока она возвращает `true`. Предыдущий запуск останавливается. Ждёт, пока звук
    /// откроется (до `OPEN_TIMEOUT`), — звать не из потока окна. Возвращает номер запуска:
    /// им и останавливать.
    pub fn start(
        &self,
        bars: usize,
        on_frame: impl FnMut(&[u8]) -> bool + Send + 'static,
    ) -> Result<u64> {
        if !BARS.contains(&bars) {
            return Err(AppError::Invalid(format!(
                "полосок визуализатора {}–{}, а не {bars}",
                BARS.start(),
                BARS.end()
            )));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (ready, opened) = mpsc::channel();
        let flag = Arc::clone(&stop);
        thread::Builder::new()
            .name("visualizer".to_string())
            .spawn(move || listen(&flag, &ready, bars, on_frame))?;
        let opened = opened
            .recv_timeout(OPEN_TIMEOUT)
            .unwrap_or_else(|_| Err(AppError::Media("звук системы не открылся".to_string())));
        if let Err(err) = opened {
            stop.store(true, Ordering::Relaxed);
            return Err(err);
        }

        let id = self.inner.last_id.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some((_, previous)) = self.lock().replace((id, stop)) {
            previous.store(true, Ordering::Relaxed);
        }
        Ok(id)
    }

    /// Останавливает запуск `id`, если он всё ещё текущий: запоздалая остановка старого
    /// запуска не должна гасить уже новый.
    pub fn stop(&self, id: u64) {
        let mut current = self.lock();
        if current.as_ref().is_some_and(|(running, _)| *running == id)
            && let Some((_, stop)) = current.take()
        {
            stop.store(true, Ordering::Relaxed);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<(u64, Arc<AtomicBool>)>> {
        self.inner
            .current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Поток визуализатора: открыть звук, сообщить, получилось ли, и считать кадры до остановки.
fn listen(
    stop: &AtomicBool,
    ready: &mpsc::Sender<Result<()>>,
    bars: usize,
    mut on_frame: impl FnMut(&[u8]) -> bool,
) {
    let mut source = match audio::open() {
        Ok(source) => source,
        Err(err) => {
            let _ = ready.send(Err(err));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut analyzer = Analyzer::new(source.rate(), bars);
    let channels = source.channels();
    let mut samples = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        samples.clear();
        match source.read(&mut samples) {
            Ok(true) => {}
            Ok(false) => break,
            Err(err) => {
                eprintln!("визуализатор: {err}");
                break;
            }
        }
        if !analyzer.feed(&samples, channels, &mut on_frame) {
            break;
        }
    }
}

/// Считает полоски из потока отсчётов.
pub struct Analyzer {
    /// Каждые сколько отсчётов (на канал) выдавать кадр.
    hop: usize,
    since_frame: usize,
    /// Последние `FFT_SIZE` отсчётов каждого канала по кругу; `write` — куда писать следующий.
    history: [Vec<f32>; 2],
    write: usize,
    window: Vec<f32>,
    /// Повороты для преобразования Фурье: e^(-2πik/N), k < N/2.
    twiddles: Vec<(f32, f32)>,
    /// Какие частоты (номера отсчётов спектра) попадают в каждую полоску, и вес полоски.
    bands: Vec<Band>,
    /// Текущая высота полосок 0–1 по каналам — с плавным падением.
    levels: [Vec<f32>; 2],
    reference: f32,
    re: Vec<f32>,
    im: Vec<f32>,
}

struct Band {
    from: usize,
    to: usize,
    /// В музыке на высоких частотах энергии намного меньше, чем в басах: без поправки
    /// правая половина полосок почти не двигалась бы.
    weight: f32,
}

impl Analyzer {
    pub fn new(sample_rate: u32, bars: usize) -> Self {
        let rate = sample_rate.max(8_000) as f32;
        let hop = (sample_rate / FPS).max(1) as usize;
        let window = (0..FFT_SIZE)
            .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / FFT_SIZE as f32).cos())
            .collect();
        let twiddles = (0..FFT_SIZE / 2)
            .map(|k| {
                let (sin, cos) = (-2.0 * PI * k as f32 / FFT_SIZE as f32).sin_cos();
                (cos, sin)
            })
            .collect();
        Self {
            hop,
            since_frame: 0,
            history: [vec![0.0; FFT_SIZE], vec![0.0; FFT_SIZE]],
            write: 0,
            window,
            twiddles,
            bands: bands(rate, bars),
            levels: [vec![0.0; bars], vec![0.0; bars]],
            reference: MIN_REFERENCE,
            re: vec![0.0; FFT_SIZE],
            im: vec![0.0; FFT_SIZE],
        }
    }

    /// Принимает отсчёты: `channels` каналов вперемешку (L R L R…), от −1 до 1. Берутся
    /// первые два канала (у 5.1 это передние левый и правый); моно идёт в обе стороны.
    /// Каждый готовый кадр отдаётся в `emit`; вернула `false` — дальше не надо.
    pub fn feed(
        &mut self,
        samples: &[f32],
        channels: usize,
        emit: &mut dyn FnMut(&[u8]) -> bool,
    ) -> bool {
        if channels == 0 {
            return true;
        }
        for frame in samples.chunks_exact(channels) {
            let left = frame[0];
            let right = if channels > 1 { frame[1] } else { left };
            self.history[0][self.write] = left;
            self.history[1][self.write] = right;
            self.write = (self.write + 1) % FFT_SIZE;
            self.since_frame += 1;
            if self.since_frame >= self.hop {
                self.since_frame = 0;
                if !emit(&self.frame()) {
                    return false;
                }
            }
        }
        true
    }

    /// Кадр: уровни полосок 0–100, сначала левый канал (басы первыми), потом правый.
    fn frame(&mut self) -> Vec<u8> {
        let bars = self.bands.len();
        let mut raw = [vec![0.0f32; bars], vec![0.0f32; bars]];
        for (channel, out) in raw.iter_mut().enumerate() {
            self.spectrum(channel);
            for (bar, band) in self.bands.iter().enumerate() {
                let peak = (band.from..band.to)
                    .map(|k| self.re[k].hypot(self.im[k]))
                    .fold(0.0f32, f32::max);
                // Амплитуда синусоиды 1.0 даёт в спектре с окном Ханна пик N/4.
                let amplitude = peak * 4.0 / FFT_SIZE as f32;
                // Корень сглаживает разницу громких и тихих мест — как у глаза с яркостью.
                out[bar] = (amplitude * band.weight).sqrt();
            }
        }

        let loudest = raw.iter().flatten().fold(0.0f32, |a, &b| a.max(b));
        self.reference = (self.reference * REFERENCE_DECAY)
            .max(loudest)
            .max(MIN_REFERENCE);

        let mut out = Vec::with_capacity(bars * 2);
        for (levels, raw) in self.levels.iter_mut().zip(raw) {
            for (level, value) in levels.iter_mut().zip(raw) {
                let target = (value / self.reference).min(1.0);
                // Вверх — почти сразу, вниз — с постоянной скоростью, как падают полоски в cava.
                *level = if target > *level {
                    *level + (target - *level) * 0.7
                } else {
                    (*level - FALL_PER_FRAME).max(target)
                };
                out.push((*level * 100.0).round() as u8);
            }
        }
        out
    }

    /// Спектр последних `FFT_SIZE` отсчётов канала — в `re`/`im`.
    fn spectrum(&mut self, channel: usize) {
        let history = &self.history[channel];
        for i in 0..FFT_SIZE {
            // Начиная с самого старого отсчёта: он лежит там, куда будем писать следующий.
            self.re[i] = history[(self.write + i) % FFT_SIZE] * self.window[i];
            self.im[i] = 0.0;
        }
        fft(&mut self.re, &mut self.im, &self.twiddles);
    }
}

/// Границы полосок: от `LOW_HZ` до `HIGH_HZ` равными шагами по логарифму частоты, как на
/// клавиатуре пианино. В каждой полоске хотя бы одна частота спектра, полоски не пересекаются.
/// Когда полосок много, самым низким басам не хватает своих частот — они идут по одной
/// частоте на полоску, а дальше логарифмическая шкала их догоняет.
fn bands(sample_rate: f32, count: usize) -> Vec<Band> {
    let hz_per_bin = sample_rate / FFT_SIZE as f32;
    let high = HIGH_HZ.min(sample_rate / 2.0 * 0.95);
    let edge = |i: usize| LOW_HZ * (high / LOW_HZ).powf(i as f32 / count as f32);
    let mut bands = Vec::with_capacity(count);
    let mut previous = 0;
    for bar in 0..count {
        let from = ((edge(bar) / hz_per_bin) as usize).max(previous).max(1);
        let to = ((edge(bar + 1) / hz_per_bin) as usize)
            .max(from + 1)
            .min(FFT_SIZE / 2);
        let center = (edge(bar) * edge(bar + 1)).sqrt();
        bands.push(Band {
            from: from.min(to - 1),
            to,
            weight: (center / 200.0).sqrt().max(0.5),
        });
        previous = to;
    }
    bands
}

/// Быстрое преобразование Фурье (Кули–Тьюки, по основанию 2) на месте.
fn fft(re: &mut [f32], im: &mut [f32], twiddles: &[(f32, f32)]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && twiddles.len() == n / 2);

    // Перестановка в «бит-реверсном» порядке: дальше половинки собираются попарно.
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2;
    while len <= n {
        let half = len / 2;
        let step = n / len;
        for start in (0..n).step_by(len) {
            for k in 0..half {
                let (w_re, w_im) = twiddles[k * step];
                let (a, b) = (start + k, start + k + half);
                let t_re = re[b] * w_re - im[b] * w_im;
                let t_im = re[b] * w_im + im[b] * w_re;
                re[b] = re[a] - t_re;
                im[b] = im[a] - t_im;
                re[a] += t_re;
                im[a] += t_im;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44_100;
    /// Столько полосок в обычном окне.
    const BARS: usize = 16;

    /// Стерео-синусоида: `left_hz` в левом канале, `right_hz` — в правом (0 — тишина).
    fn tone(left_hz: f32, right_hz: f32, seconds: f32) -> Vec<f32> {
        let count = (RATE as f32 * seconds) as usize;
        let wave = |hz: f32, i: usize| {
            if hz == 0.0 {
                0.0
            } else {
                0.8 * (2.0 * PI * hz * i as f32 / RATE as f32).sin()
            }
        };
        (0..count)
            .flat_map(|i| [wave(left_hz, i), wave(right_hz, i)])
            .collect()
    }

    fn last_frame(analyzer: &mut Analyzer, samples: &[f32]) -> (Vec<u8>, usize) {
        let mut last = Vec::new();
        let mut frames = 0;
        analyzer.feed(samples, 2, &mut |frame| {
            last = frame.to_vec();
            frames += 1;
            true
        });
        (last, frames)
    }

    fn loudest_bar(levels: &[u8]) -> usize {
        (0..levels.len()).max_by_key(|&i| levels[i]).unwrap()
    }

    #[test]
    fn fft_finds_the_frequency_of_a_sine() {
        let twiddles: Vec<_> = (0..32)
            .map(|k| {
                let (sin, cos) = (-2.0 * PI * k as f32 / 64.0).sin_cos();
                (cos, sin)
            })
            .collect();
        // Ровно 5 периодов на 64 отсчёта — весь спектр в 5-й частоте (и зеркально в 59-й).
        let mut re: Vec<f32> = (0..64)
            .map(|i| (2.0 * PI * 5.0 * i as f32 / 64.0).cos())
            .collect();
        let mut im = vec![0.0; 64];
        fft(&mut re, &mut im, &twiddles);
        let magnitude: Vec<f32> = re.iter().zip(&im).map(|(r, i)| r.hypot(*i)).collect();
        assert!((magnitude[5] - 32.0).abs() < 1e-3, "{}", magnitude[5]);
        assert!((magnitude[59] - 32.0).abs() < 1e-3);
        let rest: f32 = (0..64)
            .filter(|k| *k != 5 && *k != 59)
            .map(|k| magnitude[k])
            .sum();
        assert!(rest < 1e-3, "{rest}");
    }

    #[test]
    fn bands_cover_the_range_without_gaps_or_overlaps() {
        for (rate, count) in [
            (44_100.0, BARS),
            (48_000.0, BARS),
            (96_000.0, BARS),
            (22_050.0, BARS),
            (44_100.0, 40),
            (48_000.0, *super::BARS.end()),
        ] {
            let bands = bands(rate, count);
            assert_eq!(bands.len(), count);
            for pair in bands.windows(2) {
                assert!(pair[0].from < pair[0].to);
                assert!(
                    pair[0].to <= pair[1].from,
                    "полоски пересекаются при {rate}"
                );
            }
            assert!(bands.last().unwrap().to <= FFT_SIZE / 2);
        }
    }

    #[test]
    fn wide_window_gets_more_bars() {
        // 40 полосок: кадр вдвое с лишним длиннее, тон по-прежнему в своей части полосы.
        let mut analyzer = Analyzer::new(RATE, 40);
        let (frame, frames) = last_frame(&mut analyzer, &tone(5_000.0, 5_000.0, 0.5));
        assert_eq!(frames, 30);
        assert_eq!(frame.len(), 80);
        let (left, _) = frame.split_at(40);
        assert!(
            loudest_bar(left) > 28,
            "5 кГц — в полоске {}: {left:?}",
            loudest_bar(left)
        );
    }

    #[test]
    fn bar_count_is_checked() {
        let visualizer = Visualizer::default();
        assert!(visualizer.start(0, |_| false).is_err());
        assert!(visualizer.start(1_000, |_| false).is_err());
    }

    #[test]
    fn frames_come_sixty_times_a_second() {
        let mut analyzer = Analyzer::new(RATE, BARS);
        let (frame, frames) = last_frame(&mut analyzer, &tone(440.0, 440.0, 1.0));
        assert_eq!(frames, 60);
        assert_eq!(frame.len(), BARS * 2);
    }

    #[test]
    fn a_tone_lights_up_its_own_bar() {
        // Бас — полоска слева у края, писк — ближе к концу; горят почти во весь рост.
        for (hz, expected) in [(100.0, 0..4), (1_000.0, 6..10), (5_000.0, 11..BARS)] {
            let mut analyzer = Analyzer::new(RATE, BARS);
            let (frame, _) = last_frame(&mut analyzer, &tone(hz, hz, 0.5));
            let (left, right) = frame.split_at(BARS);
            let bar = loudest_bar(left);
            assert!(
                expected.contains(&bar),
                "{hz} Гц — в полоске {bar}: {left:?}"
            );
            assert!(left[bar] > 80, "{hz} Гц: {left:?}");
            assert_eq!(left, right, "одинаковый звук — одинаковые стороны");
        }
    }

    #[test]
    fn channels_stay_apart() {
        // Звук только в левом канале — правая сторона стоит.
        let mut analyzer = Analyzer::new(RATE, BARS);
        let (frame, _) = last_frame(&mut analyzer, &tone(1_000.0, 0.0, 0.5));
        let (left, right) = frame.split_at(BARS);
        assert!(left[loudest_bar(left)] > 80, "{left:?}");
        assert!(right.iter().all(|&level| level == 0), "{right:?}");
    }

    #[test]
    fn silence_shows_nothing_and_bars_fall_smoothly() {
        let mut analyzer = Analyzer::new(RATE, BARS);
        let (silent, _) = last_frame(&mut analyzer, &tone(0.0, 0.0, 0.3));
        assert!(silent.iter().all(|&level| level == 0), "{silent:?}");

        let (loud, _) = last_frame(&mut analyzer, &tone(1_000.0, 1_000.0, 0.3));
        let bar = loudest_bar(&loud);
        // Звук пропал: через 3 кадра полоска ещё видна, через секунду — уже нет.
        let (falling, _) = last_frame(&mut analyzer, &tone(0.0, 0.0, 3.0 / 60.0));
        assert!(
            falling[bar] > 0 && falling[bar] < loud[bar],
            "{} → {}",
            loud[bar],
            falling[bar]
        );
        let (gone, _) = last_frame(&mut analyzer, &tone(0.0, 0.0, 1.0));
        assert!(gone.iter().all(|&level| level == 0), "{gone:?}");
    }

    #[test]
    fn quiet_music_still_moves_the_bars() {
        // Автогромкость: тихая запись после громкой через пару секунд снова «во весь рост».
        let mut analyzer = Analyzer::new(RATE, BARS);
        last_frame(&mut analyzer, &tone(1_000.0, 1_000.0, 0.5));
        let quiet: Vec<f32> = tone(1_000.0, 1_000.0, 4.0)
            .iter()
            .map(|s| s * 0.05)
            .collect();
        let (frame, _) = last_frame(&mut analyzer, &quiet);
        assert!(frame[loudest_bar(&frame)] > 70, "{frame:?}");
    }

    #[test]
    fn mono_goes_to_both_sides_and_stop_is_respected() {
        let mut analyzer = Analyzer::new(RATE, BARS);
        let mono: Vec<f32> = tone(440.0, 0.0, 0.2)
            .chunks(2)
            .map(|pair| pair[0])
            .collect();
        let mut frames = 0;
        let mut last = Vec::new();
        let finished = analyzer.feed(&mono, 1, &mut |frame| {
            frames += 1;
            last = frame.to_vec();
            frames < 3
        });
        assert!(!finished);
        assert_eq!(frames, 3);
        assert_eq!(last[..BARS], last[BARS..]);
    }
}
