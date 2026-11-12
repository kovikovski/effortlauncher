//! Своя картинка на фоне лаунчера.
//!
//! Картинка копируется в `<data>/backgrounds/` — фон не пропадёт, если оригинал удалят
//! или переместят. Имя файла — по содержимому (`background-<хеш>.<формат>`): новая
//! картинка не затирает старую, пока настройки не переключились на новую.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::error::{AppError, Result};
use crate::net::sha1_hex;
use crate::paths::safe_name;

/// Больше — это уже не обои, а фотография с камеры без сжатия; держать такое в памяти
/// окна ради фона незачем.
pub const MAX_BYTES: usize = 25 * 1024 * 1024;

const PREFIX: &str = "background-";

/// Формат по первым байтам файла: расширению в имени верить нельзя.
pub fn image_format(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else {
        None
    }
}

/// Проверяет картинку, кладёт её в `dir` и возвращает имя файла.
pub fn store(dir: &Path, bytes: &[u8]) -> Result<String> {
    if bytes.len() > MAX_BYTES {
        return Err(AppError::ImageTooLarge {
            max_mb: (MAX_BYTES / (1024 * 1024)) as u32,
        });
    }
    let format = image_format(bytes).ok_or(AppError::NotAnImage)?;
    let name = format!("{PREFIX}{}.{format}", &sha1_hex(bytes)[..12]);
    super::write_atomically(&dir.join(&name), bytes)?;
    Ok(name)
}

pub fn load(dir: &Path, name: &str) -> Result<Vec<u8>> {
    Ok(fs::read(dir.join(checked(name)?))?)
}

/// Удаляет старую картинку. Не вышло — не беда: лишний файл в папке данных.
pub fn remove(dir: &Path, name: &str) {
    let Ok(name) = checked(name) else { return };
    match fs::remove_file(dir.join(name)) {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => eprintln!("не удалось удалить старый фон {name}: {err}"),
    }
}

/// Имя из настроек — только наше, только внутри папки фонов.
fn checked(name: &str) -> Result<&str> {
    let name = safe_name(name)?;
    if name.starts_with(PREFIX) {
        Ok(name)
    } else {
        Err(AppError::Invalid(format!("это не файл фона: {name:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    #[test]
    fn formats_are_recognized_by_content() {
        assert_eq!(image_format(PNG), Some("png"));
        assert_eq!(image_format(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(image_format(b"RIFF\x10\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(image_format(b"GIF89a\x01\0"), Some("gif"));
        for not_image in [
            &b""[..],
            b"hello",
            b"RIFF\0\0\0\0WAVE",
            b"%PDF-1.7",
            b"<svg",
        ] {
            assert_eq!(image_format(not_image), None, "{not_image:?}");
        }
    }

    #[test]
    fn stored_image_can_be_loaded_and_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("backgrounds");

        let name = store(&dir, PNG).unwrap();
        assert!(
            name.starts_with("background-") && name.ends_with(".png"),
            "{name}"
        );
        assert_eq!(load(&dir, &name).unwrap(), PNG);
        // Та же картинка — то же имя: второй раз не плодим копию.
        assert_eq!(store(&dir, PNG).unwrap(), name);

        remove(&dir, &name);
        assert!(load(&dir, &name).is_err());
        remove(&dir, &name); // второй раз — тихо
    }

    #[test]
    fn junk_and_huge_files_are_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(matches!(
            store(tmp.path(), b"just text"),
            Err(AppError::NotAnImage)
        ));

        let mut huge = PNG.to_vec();
        huge.resize(MAX_BYTES + 1, 0);
        assert!(matches!(
            store(tmp.path(), &huge),
            Err(AppError::ImageTooLarge { max_mb: 25 })
        ));
        assert_eq!(
            fs::read_dir(tmp.path()).unwrap().count(),
            0,
            "ничего не записано"
        );
    }

    #[test]
    fn only_our_files_can_be_read() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("secret.txt"), "x").unwrap();
        for name in ["secret.txt", "../settings.json", "/etc/passwd", ""] {
            assert!(load(tmp.path(), name).is_err(), "{name:?}");
        }
    }
}
