// На Windows — без лишнего окна консоли, и в отладочной сборке тоже: её запускают как
// обычную программу, а закрытие консоли закрывало бы и лаунчер. На Linux не влияет.
#![windows_subsystem = "windows"]

fn main() {
    #[cfg(not(debug_assertions))]
    disable_remote_inspector();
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
