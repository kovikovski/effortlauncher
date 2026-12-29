//! Подстройка Java под сборку: сколько памяти ей разумно дать и какие аргументы добавить.
//!
//! Ничего «волшебного» здесь нет намеренно: только то, что понятно зачем и замерено.
//! Сборщик мусора и прочее не трогаем — у Java 17+ они и так подходящие.

use std::path::Path;

use crate::instances::Loader;

/// С этой Java кэш кода поделён на отделы и 64-битная система есть наверняка.
const MIN_JAVA: u32 = 17;
/// Место под скомпилированный код. Java по умолчанию даёт 240 МБ на всё и ~6 МБ на
/// служебный отдел; на сборке из 248 модов служебный отдел заполнялся за 10 минут.
/// Забитый кэш — это код, который Java перестаёт ускорять, то есть тормоза посреди игры.
/// Это резерв адресов, а не занятая память: лишнего маленькая сборка не потратит.
const CODE_CACHE: [&str; 2] = [
    "-XX:ReservedCodeCacheSize=512m",
    "-XX:NonNMethodCodeHeapSize=24m",
];

const VANILLA_MB: u64 = 3072;
const MODDED_BASE_MB: u64 = 4096;
/// Сколько прибавить за каждый мод.
const PER_MOD_MB: u64 = 24;
const MODDED_MAX_MB: u64 = 12_288;
const SMALLEST_MB: u64 = 1024;
/// Шаг ползунка памяти в настройках.
const STEP_MB: u64 = 512;

/// Аргументы, которые лаунчер добавляет сам. Идут раньше аргументов человека, а если он
/// настроил кэш кода сам — не добавляются вовсе.
pub fn arguments(loader: &Loader, java_major: u32, custom: &[String]) -> Vec<String> {
    let configured = custom
        .iter()
        .any(|argument| argument.contains("CodeCache") || argument.contains("CodeHeap"));
    if matches!(loader, Loader::Vanilla) || java_major < MIN_JAVA || configured {
        return Vec::new();
    }
    CODE_CACHE.map(str::to_string).to_vec()
}

/// Сколько памяти разумно дать сборке, МБ. Больше половины компьютера не советуем:
/// остальное нужно системе, видеодрайверу и самой Java сверх `-Xmx`.
pub fn recommended_memory_mb(modded: bool, mods: usize, total_mb: Option<u64>) -> u32 {
    let wanted = if modded {
        (MODDED_BASE_MB + PER_MOD_MB * mods as u64).min(MODDED_MAX_MB)
    } else {
        VANILLA_MB
    };
    let allowed = total_mb.map_or(wanted, |total| wanted.min(total / 2));
    let rounded = (allowed / STEP_MB * STEP_MB).max(SMALLEST_MB);
    u32::try_from(rounded).unwrap_or(u32::MAX)
}

/// Сколько включённых модов в папке игры. Папки нет — значит, нисколько.
pub fn count_mods(game_dir: &Path) -> usize {
    std::fs::read_dir(game_dir.join("mods")).map_or(0, |entries| {
        entries
            .flatten()
            .filter(|entry| {
                Path::new(&entry.file_name())
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("jar"))
            })
            .count()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn neoforge() -> Loader {
        Loader::NeoForge {
            version: "21.1.268".to_string(),
        }
    }

    #[test]
    fn code_cache_grows_only_for_modded_games_on_new_java() {
        assert_eq!(arguments(&neoforge(), 21, &[]).len(), 2);
        assert!(arguments(&Loader::Vanilla, 21, &[]).is_empty());
        assert!(
            arguments(&neoforge(), 8, &[]).is_empty(),
            "Java 8 не знает NonNMethodCodeHeapSize и не запустится"
        );
    }

    #[test]
    fn own_code_cache_arguments_win() {
        let own = ["-XX:ReservedCodeCacheSize=1g".to_string()];
        assert!(arguments(&neoforge(), 21, &own).is_empty());
        let other = ["-XX:+UseZGC".to_string()];
        assert_eq!(arguments(&neoforge(), 21, &other).len(), 2);
    }

    #[test]
    fn memory_advice_follows_mods_and_the_computer() {
        assert_eq!(recommended_memory_mb(false, 0, Some(32_000)), 3072);
        assert_eq!(recommended_memory_mb(true, 0, Some(32_000)), 4096);
        assert_eq!(recommended_memory_mb(true, 248, Some(31_985)), 9728);
        assert_eq!(recommended_memory_mb(true, 900, Some(64_000)), 12_288);
        assert_eq!(recommended_memory_mb(true, 248, Some(8_000)), 3584);
        assert_eq!(recommended_memory_mb(true, 10, Some(1_000)), 1024);
        assert_eq!(recommended_memory_mb(true, 248, None), 9728);
    }

    #[test]
    fn only_enabled_jars_are_counted() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(count_mods(tmp.path()), 0);
        let mods = tmp.path().join("mods");
        std::fs::create_dir(&mods).unwrap();
        for name in ["a.jar", "B.JAR", "c.jar.disabled", "readme.txt"] {
            std::fs::write(mods.join(name), "").unwrap();
        }
        assert_eq!(count_mods(tmp.path()), 2);
    }
}
