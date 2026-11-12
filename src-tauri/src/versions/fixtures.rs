//! Уменьшенные описания версий для тестов: по одному на каждый формат Mojang.
//! Структура как у настоящих, но библиотек всего несколько.

use super::meta::VersionMeta;

/// Новый формат (1.13+): `arguments` с правилами, нативные библиотеки — обычные записи
/// с правилом по ОС.
pub fn modern() -> VersionMeta {
    serde_json::from_str(
        r#"{
        "id": "1.21.4",
        "type": "release",
        "mainClass": "net.minecraft.client.main.Main",
        "assets": "19",
        "assetIndex": {"id": "19", "sha1": "a1", "size": 10, "totalSize": 100, "url": "https://example.invalid/19.json"},
        "downloads": {"client": {"sha1": "c1", "size": 1000, "url": "https://example.invalid/client.jar"}},
        "javaVersion": {"component": "java-runtime-delta", "majorVersion": 21},
        "logging": {"client": {
            "argument": "-Dlog4j.configurationFile=${path}",
            "file": {"id": "client-1.12.xml", "sha1": "l1", "size": 888, "url": "https://example.invalid/client-1.12.xml"},
            "type": "log4j2-xml"
        }},
        "arguments": {
            "game": [
                "--username", "${auth_player_name}",
                "--version", "${version_name}",
                "--gameDir", "${game_directory}",
                "--assetsDir", "${assets_root}",
                "--assetIndex", "${assets_index_name}",
                "--uuid", "${auth_uuid}",
                "--accessToken", "${auth_access_token}",
                "--clientId", "${clientid}",
                "--xuid", "${auth_xuid}",
                "--userType", "${user_type}",
                "--versionType", "${version_type}",
                {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"},
                {"rules": [{"action": "allow", "features": {"has_custom_resolution": true}}],
                 "value": ["--width", "${resolution_width}", "--height", "${resolution_height}"]},
                {"rules": [{"action": "allow", "features": {"is_quick_play_singleplayer": true}}],
                 "value": ["--quickPlaySingleplayer", "${quickPlaySingleplayer}"]}
            ],
            "jvm": [
                {"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-XstartOnFirstThread"]},
                {"rules": [{"action": "allow", "os": {"name": "windows"}}],
                 "value": "-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump"},
                {"rules": [{"action": "allow", "os": {"arch": "x86"}}], "value": "-Xss1M"},
                "-Djava.library.path=${natives_directory}",
                "-Djna.tmpdir=${natives_directory}",
                "-Dminecraft.launcher.brand=${launcher_name}",
                "-Dminecraft.launcher.version=${launcher_version}",
                "-cp", "${classpath}"
            ]
        },
        "libraries": [
            {"name": "com.mojang:brigadier:1.0.18",
             "downloads": {"artifact": {"path": "com/mojang/brigadier/1.0.18/brigadier-1.0.18.jar", "sha1": "b1", "size": 77, "url": "https://libraries.minecraft.net/com/mojang/brigadier/1.0.18/brigadier-1.0.18.jar"}}},
            {"name": "org.lwjgl:lwjgl:3.3.3",
             "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar", "sha1": "b2", "size": 78, "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"}}},
            {"name": "org.lwjgl:lwjgl:3.3.3:natives-linux",
             "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar", "sha1": "b3", "size": 79, "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar"}},
             "rules": [{"action": "allow", "os": {"name": "linux"}}]},
            {"name": "org.lwjgl:lwjgl:3.3.3:natives-windows",
             "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar", "sha1": "b4", "size": 80, "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar"}},
             "rules": [{"action": "allow", "os": {"name": "windows"}}]},
            {"name": "org.lwjgl:lwjgl:3.3.3:natives-macos-arm64",
             "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-macos-arm64.jar", "sha1": "b5", "size": 81, "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-macos-arm64.jar"}},
             "rules": [{"action": "allow", "os": {"name": "osx", "arch": "arm64"}}]},
            {"name": "org.lwjgl:lwjgl:3.3.3",
             "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar", "sha1": "b2", "size": 78, "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"}}}
        ]
    }"#,
    )
    .expect("фикстура modern должна разбираться")
}

/// Старый формат (до 1.13): `minecraftArguments` одной строкой, нативные библиотеки через
/// `natives` + `classifiers`, нет `javaVersion` и `logging`.
pub fn legacy() -> VersionMeta {
    serde_json::from_str(
        r#"{
        "id": "1.8.9",
        "type": "release",
        "mainClass": "net.minecraft.client.main.Main",
        "assets": "1.8",
        "assetIndex": {"id": "1.8", "sha1": "a2", "size": 10, "totalSize": 100, "url": "https://example.invalid/1.8.json"},
        "downloads": {"client": {"sha1": "c2", "size": 2000, "url": "https://example.invalid/client-1.8.9.jar"}},
        "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userProperties ${user_properties} --userType ${user_type}",
        "libraries": [
            {"name": "net.minecraft:launchwrapper:1.12"},
            {"name": "org.lwjgl.lwjgl:lwjgl:2.9.4-nightly-20150209",
             "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/lwjgl/2.9.4/lwjgl-2.9.4.jar", "sha1": "d1", "size": 90, "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/lwjgl/2.9.4/lwjgl-2.9.4.jar"}},
             "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]},
            {"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4-nightly-20150209",
             "downloads": {"classifiers": {
                "natives-linux": {"path": "org/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-linux.jar", "sha1": "d2", "size": 91, "url": "https://libraries.minecraft.net/natives-linux.jar"},
                "natives-windows-64": {"path": "org/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-windows-64.jar", "sha1": "d3", "size": 92, "url": "https://libraries.minecraft.net/natives-windows-64.jar"},
                "natives-windows-32": {"path": "org/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-windows-32.jar", "sha1": "d4", "size": 93, "url": "https://libraries.minecraft.net/natives-windows-32.jar"}
             }},
             "natives": {"linux": "natives-linux", "windows": "natives-windows-${arch}", "osx": "natives-osx"},
             "extract": {"exclude": ["META-INF/"]},
             "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]}
        ]
    }"#,
    )
    .expect("фикстура legacy должна разбираться")
}
