//! Порядок в папке игры: служебные файлы игры не мешают видеть свои миры, моды и скриншоты.
//!
//! Ничего нужного не удаляется и не переезжает — игра и моды ищут всё там же, где всегда:
//! - Старые логи. При каждом запуске игра сжимает прошлый `logs/latest.log` в
//!   `logs/<дата>-<n>.log.gz` (Forge и NeoForge — ещё `debug-<n>.log.gz`) и не удаляет их
//!   никогда. Оставляем [`KEEP_LOG_ARCHIVES`] самых свежих.
//! - Служебное прячется от файлового менеджера, но лежит на месте. Linux и другие unix —
//!   файл `.hidden` в папке игры: список имён, который понимают GIO (Thunar, Nautilus, Nemo)
//!   и Dolphin; показать спрятанное — Ctrl+H. Windows — атрибут «скрытый», и только у папок:
//!   файл со скрытым атрибутом Java на Windows перезаписать не может (CreateFile с
//!   CREATE_ALWAYS отвечает «доступ запрещён»), и игра перестала бы сохранять options.txt.
//! - `authlib-injector.log` агент больше не пишет (его строки и так в логе лаунчера);
//!   оставшийся от прошлых запусков — удаляем.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

/// Сколько сжатых логов прошлых запусков оставлять.
pub const KEEP_LOG_ARCHIVES: usize = 10;

/// Служебные папки игры и загрузчиков. Миры, моды, ресурспаки, шейдеры, скриншоты и
/// config (его правят руками) остаются на виду.
const SERVICE_DIRS: [&str; 5] = [
    "logs",
    "crash-reports",
    "defaultconfigs",
    "downloads",
    "debug",
];

/// Служебные файлы игры: её настройки, кэши, список серверов. Прячутся только на unix.
#[cfg_attr(windows, allow(dead_code))]
const SERVICE_FILES: [&str; 8] = [
    "options.txt",
    "servers.dat",
    "servers.dat_old",
    "usercache.json",
    "usernamecache.json",
    "command_history.txt",
    "realms_persistence.json",
    "hotbar.nbt",
];

/// Лог authlib-injector — от прошлых запусков, когда агент ещё писал его в папку игры.
const INJECTOR_LOG: &str = "authlib-injector.log";

/// Наводит порядок (`on`) или убирает всё, что прятал раньше (`!on`). Порядок — удобство,
/// а не условие запуска: ошибки только печатаются, игре они не мешают.
pub fn apply(game_dir: &Path, on: bool) {
    if let Err(err) = try_apply(game_dir, on) {
        eprintln!(
            "не удалось навести порядок в папке игры {}: {err}",
            game_dir.display()
        );
    }
}

fn try_apply(game_dir: &Path, on: bool) -> io::Result<()> {
    if !game_dir.is_dir() {
        return Ok(());
    }
    remove_if_exists(&game_dir.join(INJECTOR_LOG))?;
    if on {
        prune_log_archives(&game_dir.join("logs"), KEEP_LOG_ARCHIVES)?;
    }
    set_hidden(game_dir, on)
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() != ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

/// Оставляет `keep` самых свежих `*.log.gz` в папке логов, остальные удаляет.
fn prune_log_archives(logs: &Path, keep: usize) -> io::Result<()> {
    let entries = match fs::read_dir(logs) {
        Ok(entries) => entries,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err),
    };
    let mut archives = Vec::new();
    for entry in entries {
        let entry = entry?;
        let is_archive = entry.file_name().to_string_lossy().ends_with(".log.gz");
        let meta = entry.metadata()?;
        if is_archive && meta.is_file() {
            archives.push((meta.modified()?, entry.path()));
        }
    }
    // Свежие — первыми.
    archives.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    for (_, path) in archives.into_iter().skip(keep) {
        remove_if_exists(&path)?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn set_hidden(game_dir: &Path, on: bool) -> io::Result<()> {
    let path = game_dir.join(".hidden");
    let existing = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => String::new(),
        Err(err) => return Err(err),
    };
    let next = hidden_list(&existing, on);
    if next == existing {
        Ok(())
    } else if next.is_empty() {
        remove_if_exists(&path)
    } else {
        crate::settings::write_atomically(&path, next.as_bytes())
            .map_err(|err| io::Error::other(err.to_string()))
    }
}

/// Новое содержимое `.hidden`: строки, которые человек вписал сам, остаются; наши имена
/// добавляются (`on`) или убираются.
#[cfg(any(not(windows), test))]
fn hidden_list(existing: &str, on: bool) -> String {
    let ours: Vec<&str> = SERVICE_DIRS.iter().chain(&SERVICE_FILES).copied().collect();
    let mut lines: Vec<&str> = existing
        .lines()
        .filter(|line| !line.is_empty() && !ours.contains(line))
        .collect();
    if on {
        lines.extend(&ours);
    }
    if lines.is_empty() {
        String::new()
    } else {
        lines.join("\n") + "\n"
    }
}

#[cfg(windows)]
fn set_hidden(game_dir: &Path, on: bool) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL, FILE_FLAGS_AND_ATTRIBUTES, SetFileAttributesW,
    };
    use windows::core::PCWSTR;

    // Атрибуты, которые SetFileAttributesW умеет ставить: только для чтения, скрытый,
    // системный, архивный, временный, автономный, не индексировать.
    const SETTABLE: u32 = 0x1 | 0x2 | 0x4 | 0x20 | 0x100 | 0x1000 | 0x2000;

    for name in SERVICE_DIRS {
        let path = game_dir.join(name);
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let current = meta.file_attributes() & SETTABLE;
        let wanted = if on {
            current | FILE_ATTRIBUTE_HIDDEN.0
        } else {
            current & !FILE_ATTRIBUTE_HIDDEN.0
        };
        if wanted == current {
            continue;
        }
        let wanted = if wanted == 0 {
            FILE_ATTRIBUTE_NORMAL
        } else {
            FILE_FLAGS_AND_ATTRIBUTES(wanted)
        };
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: строка — путь в UTF-16 с нулём на конце, живёт до конца вызова.
        unsafe { SetFileAttributesW(PCWSTR(wide.as_ptr()), wanted) }.map_err(io::Error::other)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    #[test]
    fn only_the_freshest_log_archives_stay() {
        let tmp = tempfile::tempdir().unwrap();
        let logs = tmp.path().join("logs");
        fs::create_dir_all(&logs).unwrap();
        let start = SystemTime::now() - Duration::from_secs(3600);
        for i in 0..14 {
            let path = logs.join(format!("2026-11-14-{i}.log.gz"));
            fs::write(&path, "x").unwrap();
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(start + Duration::from_secs(i * 60))
                .unwrap();
        }
        fs::write(logs.join("latest.log"), "сейчас").unwrap();

        prune_log_archives(&logs, 10).unwrap();

        let mut left: Vec<String> = fs::read_dir(&logs)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left.len(), 11, "{left:?}");
        assert!(
            left.contains(&"latest.log".to_string()),
            "текущий лог не трогаем"
        );
        for old in 0..4 {
            assert!(
                !left.contains(&format!("2026-11-14-{old}.log.gz")),
                "{left:?}"
            );
        }
    }

    #[test]
    fn own_hidden_lines_survive_and_ours_come_and_go() {
        let on = hidden_list("мой-секрет\n", true);
        assert!(on.starts_with("мой-секрет\n"));
        assert!(on.lines().any(|line| line == "options.txt"));
        assert!(on.lines().any(|line| line == "logs"));
        // Повторно — то же самое, без дублей.
        assert_eq!(hidden_list(&on, true), on);
        assert_eq!(hidden_list(&on, false), "мой-секрет\n");
        assert_eq!(hidden_list("", false), "");
    }

    #[test]
    fn leftover_injector_log_is_removed_and_nothing_else() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path();
        fs::write(game.join(INJECTOR_LOG), "старое").unwrap();
        fs::write(game.join("options.txt"), "fov:90").unwrap();
        fs::create_dir_all(game.join("saves").join("мир")).unwrap();

        apply(game, false);

        assert!(!game.join(INJECTOR_LOG).exists());
        assert_eq!(
            fs::read_to_string(game.join("options.txt")).unwrap(),
            "fov:90"
        );
        assert!(game.join("saves").join("мир").is_dir());
    }

    #[cfg(not(windows))]
    #[test]
    fn hiding_writes_dot_hidden_and_unhiding_removes_it() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path();

        apply(game, true);
        let hidden = fs::read_to_string(game.join(".hidden")).unwrap();
        assert!(hidden.lines().any(|line| line == "logs"));

        apply(game, false);
        assert!(!game.join(".hidden").exists());
    }
}
