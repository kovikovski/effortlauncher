//! «Открыть папку» — в файловом менеджере системы.
//!
//! На Linux — через D-Bus `org.freedesktop.FileManager1.ShowFolders`: так «показать в папке»
//! делают браузеры и IDE. Это попадает в настоящий файловый менеджер (Thunar, Nautilus,
//! Dolphin…), даже если папки по ассоциации открывает что-то другое — например, терминал
//! kitty записывает себя обработчиком папок, и обычный `xdg-open` открывал терминал.
//!
//! Нет такой службы — `false`, и вызывающий открывает папку обычным способом. На Windows и
//! macOS — сразу `false`: там обычный способ и есть Проводник / Finder.

use std::path::Path;

#[cfg(target_os = "linux")]
pub async fn show_folder(path: &Path) -> bool {
    use std::time::Duration;

    // Файловый менеджер запускается по запросу; если он сломан, ждать вечно не будем.
    match tokio::time::timeout(Duration::from_secs(5), file_manager(path)).await {
        Ok(Ok(())) => true,
        Ok(Err(err)) => {
            eprintln!("FileManager1 не открыл папку, открываю обычным способом: {err}");
            false
        }
        Err(_) => {
            eprintln!("FileManager1 не ответил за 5 с, открываю папку обычным способом");
            false
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub async fn show_folder(_path: &Path) -> bool {
    false
}

#[cfg(target_os = "linux")]
async fn file_manager(path: &Path) -> zbus::Result<()> {
    use zbus::proxy::{Builder, CacheProperties};
    use zbus::{Connection, Proxy};

    let connection = Connection::session().await?;
    let proxy: Proxy<'_> = Builder::new(&connection)
        .destination("org.freedesktop.FileManager1")
        .path("/org/freedesktop/FileManager1")
        .interface("org.freedesktop.FileManager1")
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    // ShowFolders(адреса папок, id запуска — пустой: окно поднимет сам менеджер).
    proxy
        .call::<_, _, ()>("ShowFolders", &(vec![file_uri(path)], ""))
        .await
}

/// Путь → `file://`-адрес: всё, кроме латиницы, цифр и `/-._~`, кодируется по байтам
/// (`Моды` → `%D0%9C…`), как требует формат адресов.
#[cfg(target_os = "linux")]
fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;

    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn paths_become_file_uris() {
        assert_eq!(
            file_uri(Path::new("/home/me/.local/share/effortlauncher/mods")),
            "file:///home/me/.local/share/effortlauncher/mods"
        );
        assert_eq!(
            file_uri(Path::new("/home/me/Мои миры/a b#1")),
            "file:///home/me/%D0%9C%D0%BE%D0%B8%20%D0%BC%D0%B8%D1%80%D1%8B/a%20b%231"
        );
    }
}
