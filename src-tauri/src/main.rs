// На Windows — без лишнего окна консоли, и в отладочной сборке тоже: её запускают как
// обычную программу, а закрытие консоли закрывало бы и лаунчер. На Linux не влияет.
#![windows_subsystem = "windows"]

fn main() {
    #[cfg(not(debug_assertions))]
    disable_remote_inspector();
    #[cfg(target_os = "linux")]
    keep_gpu_rendering();
    effortlauncher_lib::run()
}

/// Встроенный движок умеет открывать удалённый инспектор, если ему задать переменную
/// окружения: `WEBKIT_INSPECTOR_*` у WebKitGTK, `--remote-debugging-port` у WebView2.
/// В отладке это рабочий инструмент, а в релизе — лишняя дверь в интерфейс. Убираем
/// переменные до того, как движок их прочитает.
#[cfg(not(debug_assertions))]
fn disable_remote_inspector() {
    const WEBVIEW2_ARGS: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
    let mut names = vec!["WEBKIT_INSPECTOR_SERVER", "WEBKIT_INSPECTOR_HTTP_SERVER"];
    if std::env::var(WEBVIEW2_ARGS).is_ok_and(|args| args.contains("remote-debugging")) {
        names.push(WEBVIEW2_ARGS);
    }
    for name in names {
        // SAFETY: самое начало main, других потоков ещё нет — менять окружение безопасно.
        unsafe { std::env::remove_var(name) };
    }
}

/// WebKitGTK на драйвере NVIDIA под Wayland падал с ошибкой explicit sync. Раньше это обходили
/// выводом через обычную память: каждый кадр копировался процессором, и в окне 1920×1080
/// ползунки и кнопки шли на 30-40 кадрах. Выключаем только сам explicit sync, рисует видеокарта.
#[cfg(target_os = "linux")]
fn keep_gpu_rendering() {
    const EXPLICIT_SYNC: &str = "__NV_DISABLE_EXPLICIT_SYNC";
    let nvidia = std::path::Path::new("/proc/driver/nvidia/version").exists();
    if nvidia
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var_os(EXPLICIT_SYNC).is_none()
    {
        // SAFETY: самое начало main, других потоков ещё нет — менять окружение безопасно.
        unsafe { std::env::set_var(EXPLICIT_SYNC, "1") };
    }
}
