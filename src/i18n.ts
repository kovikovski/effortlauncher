// Переводы интерфейса. Все тексты, которые видит пользователь, живут здесь.
//
// Как устроено: у каждого текста есть ключ, `ru` — основной словарь, `en` обязан содержать
// те же ключи (иначе TypeScript не соберёт проект). В тексте можно оставить `{имя}` —
// туда подставится значение из params.
//
// Бэкенд готовых фраз не шлёт: ошибки и статусы запуска приходят кодами с данными
// (см. src/api.ts), а здесь из них собирается текст на выбранном языке.

import { createContext, useContext } from "react";
import type { AppError, LanguageSetting, Status, VersionEntry, VersionManifest } from "./api";

export type Language = "ru" | "en";

const ru = {
  "boot.settings": "настройки",
  "boot.instances": "инстансы: {count}",
  "boot.ready": "готово",

  "nav.account": "аккаунт",
  "nav.play": "играть",
  "nav.settings": "настройки",
  "nav.mods": "моды",
  "nav.packs": "сборки",
  "error.dismiss": "Скрыть",

  "instances.title": "инстансы",
  "instances.new": "новый",
  "instances.newTitle": "новый инстанс",
  "instances.empty": "Инстансов пока нет — создай первый кнопкой «+ новый».",
  "instances.noneSelected": "Инстанс не выбран",
  "instances.minecraft": "Minecraft {version}",
  "instances.colName": "название",
  "instances.colVersion": "версия",
  "instances.colState": "состояние",
  "instances.play": "играть",
  "instances.stop": "остановить",
  "instances.close": "Закрыть",
  "instances.menu": "Действия с инстансом",
  "instances.edit": "изменить",
  "instances.editTitle": "изменить инстанс",
  "icon.label": "картинка — обрежется до квадрата",
  "icon.pick": "выбрать картинку…",
  "icon.remove": "убрать",
  "instances.duplicate": "дублировать",
  "instances.copyName": "{name} (копия)",
  "instances.openFolder": "открыть папку",
  "instances.delete": "удалить",
  "instances.busyHint": "Инстанс сейчас запущен — сначала закрой игру",
  "instances.deleteTitle": "удалить инстанс",
  "instances.deleteText":
    "«{name}» уйдёт в корзину вместе с мирами, модами и настройками игры. Достать обратно можно оттуда же.",
  "instances.deleteConfirm": "в корзину",
  "dialog.cancel": "отмена",

  "state.ready": "готов к запуску",
  "state.preparing": "подготовка…",
  "state.running": "игра запущена",
  "state.stopping": "закрываю игру…",
  "step.java": "java",
  "step.files": "файлы игры",
  "step.loader": "ядро",
  "step.start": "запуск",
  "state.exitedCode": "упала с кодом {code}",
  "state.why": "почему?",
  "mods.target": "в сборку",
  "mods.sourceLabel": "каталог",
  "mods.curseforgeNoKey": "CurseForge недоступен: лаунчер собран без ключа API",
  "mods.openSite": "на сайте",
  "mods.blockedHint": "автор запретил скачивать этот мод из лаунчеров",
  "error.modDownloadBlocked":
    "Автор этого мода запретил скачивать его из лаунчеров — скачай его на сайте: {url}",
  "error.curseForgeKeyMissing": "CurseForge недоступен: лаунчер собран без ключа API",
  "error.curseForgeForbidden":
    "CurseForge отказал нашему ключу в доступе к этому запросу. Попробуй позже, а пока ищи в Modrinth.",
  "mods.targetHint": "моды ставятся под её версию и ядро",
  "mods.noTarget":
    "Сначала создай сборку с ядром — Fabric, Forge или NeoForge: моды ставятся в неё. А посмотреть каталог можно и так.",
  "mods.search": "поиск по названию…",
  "mods.version": "версия игры",
  "mods.anyVersion": "любая",
  "mods.loader": "ядро",
  "mods.anyLoader": "любое",
  "mods.genres": "жанры",
  "mods.install": "установить",
  "mods.installing": "ставлю…",
  "mods.installed": "установлен",
  "mods.remove": "убрать",
  "mods.more": "показать ещё",
  "mods.loading": "ищу…",
  "mods.empty": "Ничего не нашлось — попробуй другое название или сними часть жанров.",
  "mods.found": "найдено: {count}",
  "mods.by": "от {author}",
  "mods.kindLabel": "что ищем",
  "mods.kind.mod": "моды",
  "mods.kind.resourcepack": "ресурспаки",
  "mods.kind.shader": "шейдеры",
  "mods.filters": "фильтры",
  "mods.genreFind": "найти…",
  "mods.reset": "сбросить",
  "mods.resetAll": "сбросить фильтры",
  "mods.noGenres": "ничего похожего",
  "mods.targetHintPacks": "ставятся под её версию игры",
  "mods.noTargetAny":
    "Сначала создай сборку — ставить будет некуда. А посмотреть каталог можно и так.",
  "mods.shaderHint":
    "Шейдерам в сборке нужен мод Iris (Fabric, NeoForge) или Oculus (Forge) — без него игра их не увидит.",
  "mods.vanillaTarget": "в ванильную сборку ставятся только ресурспаки и шейдеры",
  "mods.group.categories": "жанр",
  "mods.group.features": "особенности",
  "mods.group.resolutions": "разрешение",
  "mods.group.performance impact": "нагрузка",
  "genre.combat": "бой",
  "genre.modded": "для модов",
  "genre.realistic": "реализм",
  "genre.simplistic": "минимализм",
  "genre.themed": "тематические",
  "genre.tweaks": "доработки",
  "genre.vanilla-like": "как в ванилле",
  "genre.audio": "звуки",
  "genre.blocks": "блоки",
  "genre.core-shaders": "core-шейдеры",
  "genre.entities": "существа",
  "genre.environment": "окружение",
  "genre.fonts": "шрифты",
  "genre.gui": "интерфейс",
  "genre.items": "предметы",
  "genre.locale": "язык",
  "genre.models": "модели",
  "genre.cartoon": "мультяшные",
  "genre.fantasy": "фэнтези",
  "genre.semi-realistic": "полуреализм",
  "genre.atmosphere": "атмосфера",
  "genre.bloom": "свечение",
  "genre.colored-lighting": "цветной свет",
  "genre.foliage": "листва",
  "genre.path-tracing": "трассировка пути",
  "genre.pbr": "PBR",
  "genre.reflections": "отражения",
  "genre.shadows": "тени",
  "genre.high": "тяжёлые",
  "genre.medium": "средние",
  "genre.low": "лёгкие",
  "genre.potato": "для слабых ПК",
  "genre.screenshot": "для скриншотов",
  "create.player": "плеер в игре",
  "create.playerHint": "лаунчер положит в сборку свой мод: что играет в системе — прямо поверх игры",
  "packs.player": "плеер в игре",
  "packs.playerHint":
    "Мод effortlauncher: что играет в системе — поверх игры, с клавишами и настройками. Кладётся в сборку при запуске.",
  "packs.empty": "Сборок пока нет — создай первую на странице «играть».",
  "packs.list": "сборки",
  "packs.name": "название",
  "packs.description": "описание",
  "packs.descriptionPlaceholder": "о чём эта сборка — для себя или для друзей…",
  "packs.save": "сохранить",
  "packs.saved": "сохранено",
  "packs.versionLoader": "версия и ядро…",
  "packs.add": "добавить из каталога",
  "packs.filter": "фильтр по названию…",
  "packs.refresh": "перечитать папку",
  "packs.manual": "вручную",
  "packs.manualHint": "положено в папку руками — лаунчер это не ставил",
  "packs.dependency": "зависимость",
  "packs.dependencyHint": "поставилось само — его требует другой мод",
  "packs.folder": "папка",
  "packs.folderHint": "распакованная папка, а не архив",
  "packs.enable": "включить",
  "packs.disable": "выключить",
  "packs.delete": "убрать в корзину",
  "packs.count": "включено {on} из {total}",
  "packs.emptyKind":
    "Пусто. Добавь из каталога или положи файлы в папку {folder} — они появятся здесь.",
  "packs.nothingFound": "Ничего не подходит под фильтр.",
  "packs.busy": "Сборка запущена — менять содержимое можно после выхода из игры.",
  "packs.vanillaMods":
    "У этой сборки нет ядра, и моды из папки не загрузятся. Поставь Fabric, Forge или NeoForge в «версия и ядро».",
  "packs.noShaderMod":
    "Для шейдеров нужен мод Iris (Fabric, NeoForge) или Oculus (Forge) — в сборке его не видно.",
  "packs.showAll": "все",
  "packs.showOn": "включённые",
  "packs.showOff": "выключенные",
  "error.contentMissing": "«{name}» больше нет в папке сборки — список обновлён.",
  "error.contentClash":
    "«{name}» лежит в сборке дважды — и включённым, и выключенным. Убери лишний файл руками.",
  "error.modUnavailable": "У этого мода нет версии для Minecraft {version} на {loader}",
  "genre.adventure": "приключения",
  "genre.cursed": "странное",
  "genre.decoration": "декор",
  "genre.economy": "экономика",
  "genre.equipment": "снаряжение",
  "genre.food": "еда",
  "genre.game-mechanics": "механики",
  "genre.library": "библиотеки",
  "genre.magic": "магия",
  "genre.management": "управление",
  "genre.minigame": "мини-игры",
  "genre.mobs": "мобы",
  "genre.optimization": "оптимизация",
  "genre.social": "общение",
  "genre.storage": "хранение",
  "genre.technology": "технологии",
  "genre.transportation": "транспорт",
  "genre.utility": "утилиты",
  "genre.worldgen": "генерация мира",
  "crash.title": "игра вылетела — {name}",
  "crash.foundOne": "Лаунчер нашёл причину.",
  "crash.foundMany": "Лаунчер нашёл несколько причин — начни с первой.",
  "crash.unknown":
    "Лаунчер не смог узнать причину по известным признакам. Ниже — последние строки с ошибкой: их можно показать автору сборки или мода.",
  "crash.code": "код {code}",
  "crash.range.atLeast": "{v} или новее",
  "crash.range.between": "от {a} до {b}",
  "crash.whatToDo": "Что сделать:",
  "crash.noOutput": "Игра ничего не успела написать.",
  "crash.action.folder": "открыть папку сборки",
  "crash.action.java": "открыть настройки Java",
  "crash.step.openMods": "Открой папку сборки, а в ней — папку mods.",
  "crash.step.again": "Запусти игру снова.",
  "crash.wrongLoader.title": "Моды не для этого ядра",
  "crash.wrongLoader.text":
    "Сборка работает на {loader}, а эти моды сделаны для {madeFor}: {files}. Моды для разных ядер между собой не дружат — игра не может их загрузить.",
  "crash.wrongLoader.step":
    "Удали эти файлы или скачай вместо них версии для {loader} — на странице мода обычно можно выбрать ядро.",
  "crash.missing.title": "Не хватает мода «{needs}»",
  "crash.missing.text":
    "Моду «{mod}» для работы нужен ещё один мод — «{needs}», а его нет в сборке.",
  "crash.missing.textVersion":
    "Моду «{mod}» для работы нужен ещё один мод — «{needs}» (версия {version}), а его нет в сборке.",
  "crash.missing.step1":
    "Найди «{needs}» на Modrinth или CurseForge — для своей версии игры и своего ядра.",
  "crash.missing.step2": "Положи скачанный файл в папку mods сборки и запусти игру снова.",
  "crash.outdated.title": "Мод «{needs}» устарел",
  "crash.outdated.text":
    "Моду «{mod}» нужен «{needs}» версии {version}, а в сборке стоит {installed}.",
  "crash.outdated.step1": "Скачай более новую версию «{needs}» — для своей версии игры и ядра.",
  "crash.outdated.step2": "Замени старый файл в папке mods на новый и запусти игру снова.",
  "crash.duplicate.title": "Мод «{id}» установлен дважды",
  "crash.duplicate.text":
    "В папке mods лежат два файла одного и того же мода: {files}. Из-за этого игра не запускается.",
  "crash.duplicate.step": "Удали лишний файл — обычно тот, где версия старше.",
  "crash.java.title": "Нужна другая версия Java",
  "crash.java.text": "Игре или одному из модов нужна Java {needs}.",
  "crash.java.textHas":
    "Игре или одному из модов нужна Java {needs}, а игра запущена на Java {has}.",
  "crash.java.step1":
    "Если в настройках → java выбрана своя Java — переключи на «от Mojang»: лаунчер сам возьмёт подходящую.",
  "crash.java.step2":
    "Если не помогло — какой-то мод сделан для другой версии Minecraft: проверь, что все моды для твоей версии игры.",
  "crash.memory.title": "Игре не хватило памяти",
  "crash.memory.text":
    "Игре выделено {gb} ГБ оперативной памяти, и ей этого мало. Сборкам с модами обычно нужно 4–8 ГБ.",
  "crash.memory.step1":
    "Открой настройки → java и сдвинь ползунок «память для игры» вправо — например, до 6 ГБ.",
  "crash.config.title": "Повреждён файл настроек мода",
  "crash.config.text":
    "Файл «{file}» в папке config испорчен — например, игра закрылась, пока его записывала.",
  "crash.config.step1": "Открой папку сборки → config и удали «{file}».",
  "crash.config.step2": "Запусти игру — мод создаст этот файл заново, с настройками по умолчанию.",
  "crash.conflict.title": "Мод не смог встроиться в игру",
  "crash.conflict.text":
    "Один из модов не смог изменить игру (его файл — «{source}»). Обычно это значит, что два мода мешают друг другу или мод сделан для другой версии игры.",
  "crash.conflict.step1":
    "Если недавно добавлял моды — убери последний добавленный и проверь, запускается ли игра.",
  "crash.conflict.step2":
    "Проверь, что этот мод для твоей версии игры и ядра, и обнови его до последней версии.",
  "crash.gpu.title": "Проблема с видеокартой",
  "crash.gpu.text": "Видеокарта или её драйвер не справились с окном игры.",
  "crash.gpu.step1": "Обнови драйвер видеокарты — с официального сайта NVIDIA, AMD или Intel.",
  "crash.gpu.step2": "Если у ноутбука две видеокарты — запусти игру на мощной (дискретной).",
  "crash.native.title": "Java упала сама",
  "crash.native.text":
    "Игра упала не из-за ошибки в моде, а глубже — на уровне системы. Чаще всего виноват драйвер видеокарты или моды для графики.",
  "crash.native.step2":
    "Попробуй убрать моды на шейдеры и ускорение графики (Iris, Oculus, Sodium, Embeddium) и запусти снова.",
  "crash.suspected.title": "Под подозрением мод: {name}",
  "crash.suspected.text": "Отчёт игры о падении указывает на мод {name}.",
  "crash.suspected.step1": "Обнови этот мод до последней версии для твоей версии игры.",
  "crash.suspected.step2":
    "Не помогло — убери его из папки mods и проверь, запускается ли игра без него.",

  "log.title": "лог",
  "log.of": "лог · {name}",
  "log.toggle": "Показать или скрыть лог",

  "soon.status": "в разработке",
  "account.title": "аккаунт",
  "account.devOnly": "только для тестов · отладочная сборка",
  "account.login": "ник или почта",
  "account.password": "пароль",
  "account.code": "код из приложения",
  "account.signIn": "войти",
  "account.signingIn": "вхожу…",
  "account.signOut": "выйти",
  "account.register": "зарегистрироваться на ely.by",
  "account.elyNote":
    "Игра запускается под этим аккаунтом. К ней подключается authlib-injector: видны скины Ely.by, а в мир, открытый для сети, зайдёт друг, который тоже вошёл через Ely.by, — например, через Radmin VPN.",
  "account.elyRegister":
    "Аккаунта нет — «зарегистрироваться» откроет сайт Ely.by в браузере. Заведи аккаунт, подтверди почту и возвращайся сюда войти. Пароль уходит только на сервер Ely.by, токен входа лаунчер хранит в хранилище паролей системы.",
  "account.text":
    "Здесь будет вход через Microsoft: несколько аккаунтов, быстрое переключение между ними и скины.",
  "mods.title": "моды",
  "mods.text":
    "Здесь будут поиск и установка модов с Modrinth и CurseForge прямо из лаунчера — с проверкой, что мод подходит к сборке.",
  "packs.title": "сборки",

  "settings.title": "настройки",
  "settings.language": "язык",
  "settings.languageAuto": "как в системе",
  "settings.layout": "вид инстансов",
  "settings.layoutCards": "карточки",
  "settings.layoutList": "список",
  "settings.layoutCompact": "компактно",
  "settings.layoutFocus": "витрина",
  "settings.startup": "заставка",
  "settings.startupAnimation": "анимация логотипа при запуске",
  "settings.general": "общее",
  "settings.appearance": "внешний вид",
  "settings.accent": "акцент",
  "settings.accentCustom": "свой цвет",
  "settings.background": "фон",
  "settings.backgroundPick": "выбрать картинку…",
  "settings.backgroundRemove": "убрать",
  "settings.backgroundNone": "без картинки",
  "settings.backgroundDim": "затемнение",
  "settings.backgroundBlur": "размытие",
  "settings.panelOpacity": "плотность панелей",
  "settings.interface": "интерфейс",
  "settings.font": "шрифт",
  "settings.fontSystem": "системный",
  "settings.scale": "масштаб",
  "settings.corners": "углы",
  "settings.cornersSharp": "острые",
  "settings.cornersRounded": "скруглённые",
  "settings.rail": "панель разделов",
  "settings.railLeft": "слева",
  "settings.railRight": "справа",
  "settings.uiStyle": "стиль элементов",
  "settings.uiStyleHint": "переключатели, флажки, карточки и как они отзываются на мышь",
  "settings.uiStyleModern": "новый",
  "settings.uiStyleClassic": "классический",
  "settings.railStyle": "вид панели",
  "settings.railStyleHint": "«выезжает» — узкая, с подписями раскрывается под мышью",
  "settings.railStyleAuto": "выезжает",
  "settings.beta": "(бета)",
  "settings.confirmTitle": "изменить вид лаунчера?",
  "settings.confirmText": "Вы уверены, что хотите изменить этот параметр? Лаунчер перезапустит интерфейс.",
  "settings.confirmApply": "изменить",
  "settings.railStyleFull": "значки и текст",
  "settings.railStyleIcons": "только значки",
  "settings.railStyleText": "только текст",
  "settings.icons": "значки",
  "settings.iconsHint": "рядом с надписями на вкладках и кнопках",
  "settings.iconsShow": "показывать значки",
  "settings.pageAnimation": "переход",
  "settings.pageAnimationHint": "как одна страница сменяет другую",
  "settings.pageAnimationRise": "всплытие",
  "settings.pageAnimationFade": "растворение",
  "settings.pageAnimationSlide": "вбок",
  "settings.pageAnimationSwipe": "свайп",
  "settings.speed": "скорость анимаций",
  "settings.speedHint": "переходы, островок, подсветка на панели",
  "settings.speedSlow": "медленно",
  "settings.speedNormal": "обычно",
  "settings.speedFast": "быстро",
  "settings.effects": "эффекты",
  "settings.effectsAnimations": "анимации",
  "settings.effectsGlow": "свечение",
  "settings.effectsCursor": "мигающий курсор",
  "settings.reset": "сбросить оформление",
  "settings.tabGeneral": "общее",
  "settings.tabLook": "оформление",
  "settings.tabMotion": "анимации",
  "settings.look": "вид целиком",
  "settings.lookHint": "стиль, панель, значки, переходы и островок — разом",
  "settings.lookNew": "новый",
  "settings.lookClassic": "классический",
  "settings.tabInterface": "интерфейс",
  "settings.tabPlayer": "плеер",
  "settings.tabJava": "java",
  "settings.memory": "память",
  "settings.memoryHint": "сколько оперативки может занять игра: ванилле хватает 2–4 ГБ, сборкам с модами — 6–8",
  "settings.memoryTotal": "в компьютере {total}",
  "settings.gb": "{value} ГБ",
  "settings.java": "java",
  "settings.javaHint": "от Mojang — ровно та, что нужна версии игры, качается сама",
  "settings.javaAuto": "от Mojang",
  "settings.javaCustom": "своя",
  "settings.javaPath": "путь к java (на Windows — javaw.exe)",
  "settings.javaCheck": "проверить",
  "settings.javaChecking": "проверяю…",
  "settings.jvmArgs": "аргументы java",
  "settings.jvmArgsHint": "через пробел, для опытных — например -XX:+UseZGC",
  "settings.tabStorage": "хранилище",
  "settings.languageHint": "«как в системе» — по языку твоей ОС",
  "settings.layoutHint": "как показывать инстансы на странице «играть»",
  "settings.startupHint": "логотип рисуется, пока лаунчер загружается",
  "settings.gameFolder": "папка игры",
  "settings.gameFolderHint":
    "логи, options.txt и прочее служебное прячутся (Ctrl+H — показать), от старых логов остаются 10 последних",
  "settings.gameFolderTidy": "наводить порядок",
  "settings.accentHint": "цвет кнопок, курсора и всего выбранного",
  "settings.backgroundHint": "своя картинка под интерфейсом: PNG, JPEG, WebP или GIF",
  "settings.backgroundDimHint": "чтобы текст читался поверх яркой картинки",
  "settings.backgroundBlurHint": "картинка размывается один раз — интерфейс от этого не тормозит",
  "settings.panelOpacityHint": "насколько панели закрывают картинку",
  "settings.fontHint": "шрифт всего интерфейса",
  "settings.scaleHint": "размер текста и всех элементов",
  "settings.cornersHint": "острые — как в терминале",
  "settings.railHint": "с какой стороны окна логотип и разделы",
  "settings.effectsHint": "выключи, если хочется спокойнее",
  "settings.playerHint": "что играет в системе: Spotify, браузер, любой плеер",
  "settings.player": "плеер",
  "settings.playerShow": "показывать плеер",
  "settings.playerPlace": "место",
  "settings.playerPlaceHint": "у какого края окна живёт островок",
  "settings.playerWhen": "когда показывать",
  "settings.playerWhenHint": "в тишине островок уезжает за край окна",
  "settings.playerWhenPlaying": "когда что-то играет",
  "settings.playerWhenAlways": "всегда",
  "settings.visualizer": "визуализатор",
  "settings.visualizerShow": "полоски спектра по бокам",
  "settings.visualizerHint": "как cava: слушает то, что играет в системе, — не микрофон",
  "settings.playerTop": "сверху",
  "settings.playerBottom": "снизу",

  "player.nothing": "ничего не играет",
  "player.previous": "Предыдущий трек",
  "player.next": "Следующий трек",
  "player.play": "Продолжить",
  "player.pause": "Пауза",
  "player.volume": "Громкость",
  "player.mute": "Выключить звук",
  "player.unmute": "Включить звук",

  "accent.green": "зелёный терминал",
  "accent.red": "красный fsociety",
  "accent.terracotta": "терракотовый",
  "accent.amber": "янтарный",
  "accent.blue": "синий",
  "accent.purple": "фиолетовый",
  "accent.pink": "розовый",
  "accent.white": "белый",

  "create.namePlaceholder": "Название (необязательно)",
  "create.nameLabel": "Название инстанса",
  "create.versionLabel": "Версия Minecraft",
  "create.showAll": "Снапшоты и старые версии",
  "create.submit": "Создать инстанс",
  "create.loadingVersions": "Загружаю список версий…",
  "create.versionsFailed": "Список версий не загрузился: {detail}",
  "create.retry": "Повторить",
  "create.loaderLabel": "ядро",
  "create.loaderVanilla": "vanilla",
  "create.loaderFabric": "fabric",
  "create.loaderForge": "forge",
  "create.loaderNeoForge": "neoforge",
  "create.loaderSoon": "скоро",
  "create.loaderVersionLabel": "версия {loader}",
  "create.loaderLoading": "загружаю версии {loader}…",
  "create.loaderUnsupported": "{loader} не поддерживает Minecraft {version} — выбери другую версию игры",
  "create.loaderFailed": "Не удалось загрузить версии {loader}: {detail}",
  "create.loaderBeta": "бета",
  "create.loaderOnlyBeta":
    "У {loader} для Minecraft {version} только бета-версии: возможны баги, а моды обычно выходят под соседнюю версию игры, где есть стабильная",
  "create.loaderNewer": "Есть новее: {loader} {version}",
  "create.loaderUpdate": "обновить",
  "create.save": "Сохранить",
  "create.downgradeWarning":
    "Это более старая версия. Миры, которые открывались в новой, в ней могут не открыться или сломаться — сначала сделай копию инстанса.",

  "versions.title": "скачанные версии",
  "versions.total": "{count} шт. · {size}",
  "versions.empty": "Скачанных версий пока нет — они появляются после первого запуска инстанса.",
  "versions.hintUnused":
    "Версии без инстансов можно удалить, чтобы освободить место. Понадобятся — скачаются заново при запуске.",
  "versions.hintAllUsed": "Все скачанные версии нужны инстансам. Удалить можно ту, на которой не стоит ни один.",
  "versions.unused": "не используется",
  "versions.inUse": "На этой версии стоит инстанс — сначала поменяй ему версию или удали его",
  "versions.delete": "Удалить {version}",

  "version.latestRelease": "{id} — последний релиз",
  "version.latestSnapshot": "{id} — последний снапшот",
  "version.snapshot": "{id} (снапшот)",
  "version.oldBeta": "{id} (бета)",
  "version.oldAlpha": "{id} (альфа)",

  "log.empty": "Лог пуст. Нажми «играть».",

  "status.preparing": "Готовлю Minecraft {version}",
  "status.preparingDemo": "Готовлю Minecraft {version} в демо-режиме",
  "status.downloadStart.java": "Качаю Java: {files} шт. · {size}",
  "status.downloadStart.game": "Качаю файлы игры: {files} шт. · {size}",
  "status.downloadDone.java": "Java скачана",
  "status.downloadDone.game": "Файлы игры скачаны",
  "status.upToDate.java": "Java уже на месте",
  "status.upToDate.game": "Файлы игры уже на месте",
  "status.progress.java": "Java: {percent}%",
  "status.progress.game": "Файлы игры: {percent}%",
  "status.javaReady": "Java {major}: {path}",
  "status.started": "Игра запущена · память до {memory} МБ · {dir}",
  "status.exitedOk": "Игра закрылась",
  "status.exitedCode": "Игра завершилась с ошибкой, код {code}",
  "status.stopping": "Закрываю игру — она сохраняет мир",
  "status.installingLoader": "Устанавливаю ядро: шаг {step} из {total} (только в первый раз)",
  "status.exitedKilled": "Игру остановили",
  "status.lost": "Не удалось дождаться завершения игры: {detail}",

  "size.mb": "{value} МБ",
  "size.kb": "{value} КБ",

  "error.io": "Ошибка файловой системы: {detail}",
  "error.json": "Битый JSON: {detail}",
  "error.invalid": "Некорректные данные: {detail}",
  "error.instanceNotFound": "Инстанс «{name}» не найден",
  "error.versionNotFound": "Версия «{version}» не найдена в списке Mojang",
  "error.network": "Нет связи с сервером: {detail}",
  "error.download": "Не удалось скачать {url}: {detail}",
  "error.zip": "Битый архив: {detail}",
  "error.unsupported": "Не поддерживается: {detail}",
  "error.notSignedIn": "Вход через Microsoft ещё не готов — запустить игру пока нельзя",
  "error.notSignedInDev":
    "Вход через Microsoft ещё не готов. Для тестов войди через Ely.by на странице «аккаунт» (клик по логотипу) или запусти лаунчер с переменной EFFORTLAUNCHER_DEV_OFFLINE=<ник>",
  "error.alreadyRunning": "Инстанс «{name}» уже запущен",
  "error.launch": "Не удалось запустить игру: {detail}",
  "error.tauri": "Внутренняя ошибка: {detail}",
  "error.unknown": "Что-то пошло не так: {detail}",
  "error.notAnImage": "Это не картинка: подойдут PNG, JPEG, WebP и GIF",
  "error.imageTooLarge": "Картинка больше {max} МБ — возьми поменьше",
  "error.media": "Плеер: {detail}",
  "error.versionInUse": "Версия {version} нужна инстансу «{name}» — сначала поменяй ему версию или удали его",
  "error.trash": "Не получилось убрать в корзину: {detail}",
  "error.elyCredentials": "Неверный логин или пароль Ely.by",
  "error.elyTwoFactor": "На аккаунте включена двухфакторная защита — введи код из приложения",
  "error.elySession": "Вход в Ely.by устарел — войди заново на странице «аккаунт»",
  "error.keyring": "Хранилище паролей системы не ответило: {detail}",
  "error.needsXrandr":
    "Minecraft 1.12.2 и старше на Linux не запускается без программы xrandr. Установи её: Gentoo — x11-apps/xrandr, Ubuntu/Mint — x11-xserver-utils, Arch — xorg-xrandr, Fedora — xrandr",
  "error.keyringMissing":
    "В хранилище паролей системы нет связки ключей по умолчанию — токену входа некуда лечь. Создай её (например, через Seahorse «Пароли и ключи» или secret-tool) и войди ещё раз",
  "error.keyringLocked":
    "Хранилище паролей системы заперто, а окно с паролем закрыли. Открой страницу ещё раз и введи пароль от связки ключей (проверь раскладку). Если пароль забыт — удали связку в Seahorse «Пароли и ключи», создай новую и войди ещё раз",
};

export type Key = keyof typeof ru;

/** Есть ли такой ключ в словаре — для текстов по данным извне (жанры каталогов). */
export function isKey(key: string): key is Key {
  return Object.prototype.hasOwnProperty.call(ru, key);
}

const en: Record<Key, string> = {
  "boot.settings": "settings",
  "boot.instances": "instances: {count}",
  "boot.ready": "ready",

  "nav.account": "account",
  "nav.play": "play",
  "nav.settings": "settings",
  "nav.mods": "mods",
  "nav.packs": "modpacks",
  "error.dismiss": "Dismiss",

  "instances.title": "instances",
  "instances.new": "new",
  "instances.newTitle": "new instance",
  "instances.empty": "No instances yet — create one with “+ new”.",
  "instances.noneSelected": "No instance selected",
  "instances.minecraft": "Minecraft {version}",
  "instances.colName": "name",
  "instances.colVersion": "version",
  "instances.colState": "state",
  "instances.play": "play",
  "instances.stop": "stop",
  "instances.close": "Close",
  "instances.menu": "Instance actions",
  "instances.edit": "edit",
  "instances.editTitle": "edit instance",
  "icon.label": "picture — cropped to a square",
  "icon.pick": "choose picture…",
  "icon.remove": "remove",
  "instances.duplicate": "duplicate",
  "instances.copyName": "{name} (copy)",
  "instances.openFolder": "open folder",
  "instances.delete": "delete",
  "instances.busyHint": "The instance is running — close the game first",
  "instances.deleteTitle": "delete instance",
  "instances.deleteText":
    "“{name}” will go to the trash together with its worlds, mods and game settings. You can restore it from there.",
  "instances.deleteConfirm": "move to trash",
  "dialog.cancel": "cancel",

  "state.ready": "ready",
  "state.preparing": "preparing…",
  "state.running": "running",
  "state.stopping": "closing the game…",
  "step.java": "java",
  "step.files": "game files",
  "step.loader": "loader",
  "step.start": "starting",
  "state.exitedCode": "crashed with code {code}",
  "state.why": "why?",
  "mods.target": "into instance",
  "mods.sourceLabel": "catalogue",
  "mods.curseforgeNoKey": "CurseForge is unavailable: the launcher was built without an API key",
  "mods.openSite": "on the site",
  "mods.blockedHint": "the author doesn't allow downloading this mod from launchers",
  "error.modDownloadBlocked":
    "The author of this mod doesn't allow downloading it from launchers — get it on the site: {url}",
  "error.curseForgeKeyMissing":
    "CurseForge is unavailable: the launcher was built without an API key",
  "error.curseForgeForbidden":
    "CurseForge refused our key access to this request. Try again later — meanwhile, search Modrinth.",
  "mods.targetHint": "mods are installed for its version and loader",
  "mods.noTarget":
    "First create an instance with a loader — Fabric, Forge or NeoForge: mods go into it. You can still browse the catalogue.",
  "mods.search": "search by name…",
  "mods.version": "game version",
  "mods.anyVersion": "any",
  "mods.loader": "loader",
  "mods.anyLoader": "any",
  "mods.genres": "genres",
  "mods.install": "install",
  "mods.installing": "installing…",
  "mods.installed": "installed",
  "mods.remove": "remove",
  "mods.more": "show more",
  "mods.loading": "searching…",
  "mods.empty": "Nothing found — try another name or deselect some genres.",
  "mods.found": "found: {count}",
  "mods.by": "by {author}",
  "mods.kindLabel": "looking for",
  "mods.kind.mod": "mods",
  "mods.kind.resourcepack": "resource packs",
  "mods.kind.shader": "shaders",
  "mods.filters": "filters",
  "mods.genreFind": "find…",
  "mods.reset": "reset",
  "mods.resetAll": "reset filters",
  "mods.noGenres": "nothing like that",
  "mods.targetHintPacks": "installed for its game version",
  "mods.noTargetAny":
    "Create an instance first — there's nowhere to install yet. You can still browse the catalogue.",
  "mods.shaderHint":
    "Shaders need the Iris mod (Fabric, NeoForge) or Oculus (Forge) in the instance — without it the game won't see them.",
  "mods.vanillaTarget": "a vanilla instance only takes resource packs and shaders",
  "mods.group.categories": "genre",
  "mods.group.features": "features",
  "mods.group.resolutions": "resolution",
  "mods.group.performance impact": "performance",
  "genre.combat": "combat",
  "genre.modded": "modded",
  "genre.realistic": "realistic",
  "genre.simplistic": "simplistic",
  "genre.themed": "themed",
  "genre.tweaks": "tweaks",
  "genre.vanilla-like": "vanilla-like",
  "genre.audio": "audio",
  "genre.blocks": "blocks",
  "genre.core-shaders": "core shaders",
  "genre.entities": "entities",
  "genre.environment": "environment",
  "genre.fonts": "fonts",
  "genre.gui": "GUI",
  "genre.items": "items",
  "genre.locale": "locale",
  "genre.models": "models",
  "genre.cartoon": "cartoon",
  "genre.fantasy": "fantasy",
  "genre.semi-realistic": "semi-realistic",
  "genre.atmosphere": "atmosphere",
  "genre.bloom": "bloom",
  "genre.colored-lighting": "colored lighting",
  "genre.foliage": "foliage",
  "genre.path-tracing": "path tracing",
  "genre.pbr": "PBR",
  "genre.reflections": "reflections",
  "genre.shadows": "shadows",
  "genre.high": "heavy",
  "genre.medium": "medium",
  "genre.low": "light",
  "genre.potato": "potato PCs",
  "genre.screenshot": "screenshots",
  "create.player": "in-game player",
  "create.playerHint": "the launcher adds its own mod: what's playing on your system, right over the game",
  "packs.player": "in-game player",
  "packs.playerHint":
    "An effortlauncher mod: what's playing on your system, over the game, with keys and settings. Added to the instance at launch.",
  "packs.empty": "No instances yet — create one on the “play” page.",
  "packs.list": "instances",
  "packs.name": "name",
  "packs.description": "description",
  "packs.descriptionPlaceholder": "what this instance is about — for you or your friends…",
  "packs.save": "save",
  "packs.saved": "saved",
  "packs.versionLoader": "version and loader…",
  "packs.add": "add from catalogue",
  "packs.filter": "filter by name…",
  "packs.refresh": "re-read the folder",
  "packs.manual": "manual",
  "packs.manualHint": "put into the folder by hand — the launcher didn't install it",
  "packs.dependency": "dependency",
  "packs.dependencyHint": "installed automatically — another mod requires it",
  "packs.folder": "folder",
  "packs.folderHint": "an unpacked folder, not an archive",
  "packs.enable": "enable",
  "packs.disable": "disable",
  "packs.delete": "move to trash",
  "packs.count": "{on} of {total} enabled",
  "packs.emptyKind":
    "Empty. Add something from the catalogue or drop files into the {folder} folder — they'll show up here.",
  "packs.nothingFound": "Nothing matches the filter.",
  "packs.busy": "The instance is running — you can change its contents after quitting the game.",
  "packs.vanillaMods":
    "This instance has no loader, so mods in the folder won't load. Pick Fabric, Forge or NeoForge in “version and loader”.",
  "packs.noShaderMod":
    "Shaders need the Iris mod (Fabric, NeoForge) or Oculus (Forge) — the instance doesn't seem to have it.",
  "packs.showAll": "all",
  "packs.showOn": "enabled",
  "packs.showOff": "disabled",
  "error.contentMissing":
    "“{name}” is no longer in the instance folder — the list has been refreshed.",
  "error.contentClash":
    "“{name}” is in the instance twice — both enabled and disabled. Remove the extra file by hand.",
  "error.modUnavailable": "This mod has no version for Minecraft {version} on {loader}",
  "genre.adventure": "adventure",
  "genre.cursed": "cursed",
  "genre.decoration": "decoration",
  "genre.economy": "economy",
  "genre.equipment": "equipment",
  "genre.food": "food",
  "genre.game-mechanics": "game mechanics",
  "genre.library": "libraries",
  "genre.magic": "magic",
  "genre.management": "management",
  "genre.minigame": "minigames",
  "genre.mobs": "mobs",
  "genre.optimization": "optimization",
  "genre.social": "social",
  "genre.storage": "storage",
  "genre.technology": "technology",
  "genre.transportation": "transportation",
  "genre.utility": "utility",
  "genre.worldgen": "world generation",
  "crash.title": "the game crashed — {name}",
  "crash.foundOne": "The launcher found the cause.",
  "crash.foundMany": "The launcher found several causes — start with the first one.",
  "crash.unknown":
    "The launcher couldn't recognise the cause. Below are the last error lines — you can show them to the author of the modpack or mod.",
  "crash.code": "code {code}",
  "crash.range.atLeast": "{v} or newer",
  "crash.range.between": "from {a} to {b}",
  "crash.whatToDo": "What to do:",
  "crash.noOutput": "The game didn't manage to write anything.",
  "crash.action.folder": "open the instance folder",
  "crash.action.java": "open Java settings",
  "crash.step.openMods": "Open the instance folder, then the mods folder inside it.",
  "crash.step.again": "Start the game again.",
  "crash.wrongLoader.title": "Mods for a different loader",
  "crash.wrongLoader.text":
    "This instance runs on {loader}, but these mods are made for {madeFor}: {files}. Mods for different loaders don't mix — the game can't load them.",
  "crash.wrongLoader.step":
    "Delete these files or download {loader} versions instead — the mod page usually lets you pick the loader.",
  "crash.missing.title": "Missing mod: {needs}",
  "crash.missing.text":
    "The mod “{mod}” needs another mod — “{needs}”, and it isn't in the instance.",
  "crash.missing.textVersion":
    "The mod “{mod}” needs another mod — “{needs}” (version {version}), and it isn't in the instance.",
  "crash.missing.step1":
    "Find “{needs}” on Modrinth or CurseForge — for your game version and loader.",
  "crash.missing.step2":
    "Put the downloaded file into the instance's mods folder and start the game again.",
  "crash.outdated.title": "“{needs}” is outdated",
  "crash.outdated.text":
    "The mod “{mod}” needs “{needs}” version {version}, but the instance has {installed}.",
  "crash.outdated.step1": "Download a newer “{needs}” — for your game version and loader.",
  "crash.outdated.step2": "Replace the old file in the mods folder and start the game again.",
  "crash.duplicate.title": "“{id}” is installed twice",
  "crash.duplicate.text":
    "The mods folder has two files of the same mod: {files}. The game won't start because of it.",
  "crash.duplicate.step": "Delete the extra file — usually the one with the older version.",
  "crash.java.title": "A different Java is needed",
  "crash.java.text": "The game or one of the mods needs Java {needs}.",
  "crash.java.textHas": "The game or one of the mods needs Java {needs}, but it ran on Java {has}.",
  "crash.java.step1":
    "If settings → java uses your own Java, switch to “from Mojang” — the launcher picks the right one.",
  "crash.java.step2":
    "If that doesn't help, some mod is made for another Minecraft version: check that every mod is for your game version.",
  "crash.memory.title": "The game ran out of memory",
  "crash.memory.text":
    "The game has {gb} GB of memory and that isn't enough. Modpacks usually need 4–8 GB.",
  "crash.memory.step1":
    "Open settings → java and move the “game memory” slider to the right — for example, to 6 GB.",
  "crash.config.title": "A mod's settings file is broken",
  "crash.config.text":
    "The file “{file}” in the config folder is damaged — for example, the game closed while writing it.",
  "crash.config.step1": "Open the instance folder → config and delete “{file}”.",
  "crash.config.step2":
    "Start the game — the mod will create the file again with default settings.",
  "crash.conflict.title": "A mod couldn't hook into the game",
  "crash.conflict.text":
    "One of the mods failed to change the game (its file is “{source}”). Usually two mods get in each other's way, or the mod is for a different game version.",
  "crash.conflict.step1":
    "If you recently added mods, remove the last one and check whether the game starts.",
  "crash.conflict.step2":
    "Check that this mod is for your game version and loader, and update it to the latest version.",
  "crash.gpu.title": "A graphics card problem",
  "crash.gpu.text": "The graphics card or its driver couldn't handle the game window.",
  "crash.gpu.step1": "Update your graphics driver from the official NVIDIA, AMD or Intel website.",
  "crash.gpu.step2":
    "If your laptop has two graphics cards, run the game on the powerful (discrete) one.",
  "crash.native.title": "Java itself crashed",
  "crash.native.text":
    "The game didn't crash because of a mod error but deeper, at the system level. Most often it's the graphics driver or graphics mods.",
  "crash.native.step2":
    "Try removing shader and graphics speed-up mods (Iris, Oculus, Sodium, Embeddium) and start again.",
  "crash.suspected.title": "Suspected mod: {name}",
  "crash.suspected.text": "The game's crash report points to the mod {name}.",
  "crash.suspected.step1": "Update this mod to the latest version for your game version.",
  "crash.suspected.step2":
    "If that doesn't help, remove it from the mods folder and check whether the game starts without it.",

  "log.title": "log",
  "log.of": "log · {name}",
  "log.toggle": "Show or hide the log",

  "soon.status": "in development",
  "account.title": "account",
  "account.devOnly": "testing only · debug build",
  "account.login": "nickname or e-mail",
  "account.password": "password",
  "account.code": "code from the app",
  "account.signIn": "sign in",
  "account.signingIn": "signing in…",
  "account.signOut": "sign out",
  "account.register": "create an ely.by account",
  "account.elyNote":
    "The game starts with this account. authlib-injector is attached to it: Ely.by skins show up, and a friend who also signed in with Ely.by can join a world opened to LAN — over Radmin VPN, for example.",
  "account.elyRegister":
    "No account? “Create an ely.by account” opens the Ely.by website in your browser. Sign up, confirm your e-mail and come back here to sign in. The password goes only to Ely.by, and the launcher keeps the sign-in token in the system password store.",
  "account.text": "Sign-in with Microsoft will live here: several accounts, quick switching between them and skins.",
  "mods.title": "mods",
  "mods.text":
    "Search and install mods from Modrinth and CurseForge right in the launcher — with a check that the mod fits the modpack.",
  "packs.title": "modpacks",

  "settings.title": "settings",
  "settings.language": "language",
  "settings.languageAuto": "system",
  "settings.layout": "instances view",
  "settings.layoutCards": "cards",
  "settings.layoutList": "list",
  "settings.layoutCompact": "compact",
  "settings.layoutFocus": "showcase",
  "settings.startup": "splash",
  "settings.startupAnimation": "logo animation on startup",
  "settings.general": "general",
  "settings.appearance": "appearance",
  "settings.accent": "accent",
  "settings.accentCustom": "custom color",
  "settings.background": "background",
  "settings.backgroundPick": "choose image…",
  "settings.backgroundRemove": "remove",
  "settings.backgroundNone": "no image",
  "settings.backgroundDim": "dimming",
  "settings.backgroundBlur": "blur",
  "settings.panelOpacity": "panel density",
  "settings.interface": "interface",
  "settings.font": "font",
  "settings.fontSystem": "system",
  "settings.scale": "scale",
  "settings.corners": "corners",
  "settings.cornersSharp": "sharp",
  "settings.cornersRounded": "rounded",
  "settings.rail": "sections bar",
  "settings.railLeft": "left",
  "settings.railRight": "right",
  "settings.uiStyle": "element style",
  "settings.uiStyleHint": "switches, checkboxes, cards and how they react to the mouse",
  "settings.uiStyleModern": "new",
  "settings.uiStyleClassic": "classic",
  "settings.railStyle": "bar style",
  "settings.railStyleHint": "“expands” — narrow, opens with labels under the mouse",
  "settings.railStyleAuto": "expands",
  "settings.beta": "(beta)",
  "settings.confirmTitle": "change the launcher look?",
  "settings.confirmText": "Are you sure you want to change this setting? The launcher will restart its interface.",
  "settings.confirmApply": "change",
  "settings.railStyleFull": "icons and text",
  "settings.railStyleIcons": "icons only",
  "settings.railStyleText": "text only",
  "settings.icons": "icons",
  "settings.iconsHint": "next to the labels on tabs and buttons",
  "settings.iconsShow": "show icons",
  "settings.pageAnimation": "transition",
  "settings.pageAnimationHint": "how one page replaces another",
  "settings.pageAnimationRise": "rise",
  "settings.pageAnimationFade": "fade",
  "settings.pageAnimationSlide": "slide",
  "settings.pageAnimationSwipe": "swipe",
  "settings.speed": "animation speed",
  "settings.speedHint": "transitions, the island, the bar highlight",
  "settings.speedSlow": "slow",
  "settings.speedNormal": "normal",
  "settings.speedFast": "fast",
  "settings.effects": "effects",
  "settings.effectsAnimations": "animations",
  "settings.effectsGlow": "glow",
  "settings.effectsCursor": "blinking cursor",
  "settings.reset": "reset appearance",
  "settings.tabGeneral": "general",
  "settings.tabLook": "look",
  "settings.tabMotion": "motion",
  "settings.look": "overall look",
  "settings.lookHint": "style, bar, icons, transitions and the island at once",
  "settings.lookNew": "new",
  "settings.lookClassic": "classic",
  "settings.tabInterface": "interface",
  "settings.tabPlayer": "player",
  "settings.tabJava": "java",
  "settings.memory": "memory",
  "settings.memoryHint": "how much RAM the game may use: vanilla is fine with 2–4 GB, modpacks want 6–8",
  "settings.memoryTotal": "this computer has {total}",
  "settings.gb": "{value} GB",
  "settings.java": "java",
  "settings.javaHint": "from Mojang — exactly what the game version needs, downloaded automatically",
  "settings.javaAuto": "from Mojang",
  "settings.javaCustom": "custom",
  "settings.javaPath": "path to java (javaw.exe on Windows)",
  "settings.javaCheck": "check",
  "settings.javaChecking": "checking…",
  "settings.jvmArgs": "java arguments",
  "settings.jvmArgsHint": "space-separated, for advanced users — e.g. -XX:+UseZGC",
  "settings.tabStorage": "storage",
  "settings.languageHint": "“system” follows your OS language",
  "settings.layoutHint": "how instances are shown on the “play” page",
  "settings.startupHint": "the logo draws itself while the launcher loads",
  "settings.gameFolder": "game folder",
  "settings.gameFolderHint":
    "logs, options.txt and other service files are hidden (Ctrl+H shows them), only the 10 latest old logs are kept",
  "settings.gameFolderTidy": "keep it tidy",
  "settings.accentHint": "color of buttons, the cursor and everything selected",
  "settings.backgroundHint": "your own picture under the interface: PNG, JPEG, WebP or GIF",
  "settings.backgroundDimHint": "keeps text readable on a bright picture",
  "settings.backgroundBlurHint": "the picture is blurred once — the interface doesn’t slow down",
  "settings.panelOpacityHint": "how much the panels cover the picture",
  "settings.fontHint": "font of the whole interface",
  "settings.scaleHint": "size of text and everything else",
  "settings.cornersHint": "sharp — like a terminal",
  "settings.railHint": "which side of the window the logo and sections are on",
  "settings.effectsHint": "turn off for a calmer interface",
  "settings.playerHint": "what’s playing in the system: Spotify, a browser, any player",
  "settings.player": "player",
  "settings.playerShow": "show the player",
  "settings.playerPlace": "place",
  "settings.playerPlaceHint": "which edge of the window the island lives at",
  "settings.playerWhen": "when to show",
  "settings.playerWhenHint": "in silence the island slides off the edge",
  "settings.playerWhenPlaying": "when something plays",
  "settings.playerWhenAlways": "always",
  "settings.visualizer": "visualizer",
  "settings.visualizerShow": "spectrum bars on the sides",
  "settings.visualizerHint": "like cava: listens to what the system plays — not the microphone",
  "settings.playerTop": "top",
  "settings.playerBottom": "bottom",

  "player.nothing": "nothing playing",
  "player.previous": "Previous track",
  "player.next": "Next track",
  "player.play": "Play",
  "player.pause": "Pause",
  "player.volume": "Volume",
  "player.mute": "Mute",
  "player.unmute": "Unmute",

  "accent.green": "terminal green",
  "accent.red": "fsociety red",
  "accent.terracotta": "terracotta",
  "accent.amber": "amber",
  "accent.blue": "blue",
  "accent.purple": "purple",
  "accent.pink": "pink",
  "accent.white": "white",

  "create.namePlaceholder": "Name (optional)",
  "create.nameLabel": "Instance name",
  "create.versionLabel": "Minecraft version",
  "create.showAll": "Snapshots and old versions",
  "create.submit": "Create instance",
  "create.loadingVersions": "Loading versions…",
  "create.versionsFailed": "Couldn't load versions: {detail}",
  "create.retry": "Retry",
  "create.loaderLabel": "loader",
  "create.loaderVanilla": "vanilla",
  "create.loaderFabric": "fabric",
  "create.loaderForge": "forge",
  "create.loaderNeoForge": "neoforge",
  "create.loaderSoon": "soon",
  "create.loaderVersionLabel": "{loader} version",
  "create.loaderLoading": "loading {loader} versions…",
  "create.loaderUnsupported": "{loader} doesn't support Minecraft {version} — pick another game version",
  "create.loaderFailed": "Couldn't load {loader} versions: {detail}",
  "create.loaderBeta": "beta",
  "create.loaderOnlyBeta":
    "{loader} has only beta versions for Minecraft {version}: expect bugs, and mods usually target a neighbouring game version that has a stable one",
  "create.loaderNewer": "Newer available: {loader} {version}",
  "create.loaderUpdate": "update",
  "create.save": "Save",
  "create.downgradeWarning":
    "This is an older version. Worlds opened in the newer one may not load or may break in it — duplicate the instance first.",

  "versions.title": "downloaded versions",
  "versions.total": "{count} · {size}",
  "versions.empty": "No downloaded versions yet — they appear after an instance is launched for the first time.",
  "versions.hintUnused":
    "Versions without instances can be deleted to free up space. If needed again, they're downloaded on launch.",
  "versions.hintAllUsed": "Every downloaded version is used by an instance. Only unused ones can be deleted.",
  "versions.unused": "unused",
  "versions.inUse": "An instance uses this version — change its version or delete it first",
  "versions.delete": "Delete {version}",

  "version.latestRelease": "{id} — latest release",
  "version.latestSnapshot": "{id} — latest snapshot",
  "version.snapshot": "{id} (snapshot)",
  "version.oldBeta": "{id} (beta)",
  "version.oldAlpha": "{id} (alpha)",

  "log.empty": "The log is empty. Press “play”.",

  "status.preparing": "Preparing Minecraft {version}",
  "status.preparingDemo": "Preparing Minecraft {version} in demo mode",
  "status.downloadStart.java": "Downloading Java: {files} files · {size}",
  "status.downloadStart.game": "Downloading game files: {files} files · {size}",
  "status.downloadDone.java": "Java downloaded",
  "status.downloadDone.game": "Game files downloaded",
  "status.upToDate.java": "Java is already in place",
  "status.upToDate.game": "Game files are already in place",
  "status.progress.java": "Java: {percent}%",
  "status.progress.game": "Game files: {percent}%",
  "status.javaReady": "Java {major}: {path}",
  "status.started": "Game started · up to {memory} MB of memory · {dir}",
  "status.exitedOk": "The game was closed",
  "status.exitedCode": "The game exited with an error, code {code}",
  "status.stopping": "Closing the game — it is saving the world",
  "status.installingLoader": "Installing the loader: step {step} of {total} (first time only)",
  "status.exitedKilled": "The game was stopped",
  "status.lost": "Lost track of the game process: {detail}",

  "size.mb": "{value} MB",
  "size.kb": "{value} KB",

  "error.io": "File system error: {detail}",
  "error.json": "Broken JSON: {detail}",
  "error.invalid": "Invalid data: {detail}",
  "error.instanceNotFound": "Instance “{name}” not found",
  "error.versionNotFound": "Version “{version}” isn't in Mojang's version list",
  "error.network": "Can't reach the server: {detail}",
  "error.download": "Couldn't download {url}: {detail}",
  "error.zip": "Broken archive: {detail}",
  "error.unsupported": "Not supported: {detail}",
  "error.notSignedIn": "Microsoft sign-in isn't ready yet, so the game can't be started",
  "error.notSignedInDev":
    "Microsoft sign-in isn't ready yet. For testing, sign in with Ely.by on the account page (click the logo) or start the launcher with EFFORTLAUNCHER_DEV_OFFLINE=<nickname>",
  "error.alreadyRunning": "Instance “{name}” is already running",
  "error.launch": "Couldn't start the game: {detail}",
  "error.tauri": "Internal error: {detail}",
  "error.unknown": "Something went wrong: {detail}",
  "error.notAnImage": "That's not an image: PNG, JPEG, WebP and GIF are supported",
  "error.imageTooLarge": "The image is larger than {max} MB — pick a smaller one",
  "error.media": "Player: {detail}",
  "error.versionInUse": "Version {version} is used by “{name}” — change its version or delete it first",
  "error.trash": "Couldn't move to the trash: {detail}",
  "error.elyCredentials": "Wrong Ely.by login or password",
  "error.elyTwoFactor": "Two-factor protection is on — enter the code from the app",
  "error.elySession": "The Ely.by sign-in has expired — sign in again on the account page",
  "error.keyring": "The system password store didn't respond: {detail}",
  "error.needsXrandr":
    "Minecraft 1.12.2 and older won't start on Linux without the xrandr program. Install it: Gentoo — x11-apps/xrandr, Ubuntu/Mint — x11-xserver-utils, Arch — xorg-xrandr, Fedora — xrandr",
  "error.keyringMissing":
    "The system password store has no default keyring, so the sign-in token has nowhere to go. Create one (e.g. with Seahorse “Passwords and Keys” or secret-tool) and sign in again",
  "error.keyringLocked":
    "The system password store is locked and the password window was closed. Open the page again and enter the keyring password (check your keyboard layout). Forgot it? Delete the keyring in Seahorse “Passwords and Keys”, create a new one and sign in again",
};

const dictionaries: Record<Language, Record<Key, string>> = { ru, en };

export type Params = Record<string, string | number>;
export type Translate = (key: Key, params?: Params) => string;

export function translator(language: Language): Translate {
  const dictionary = dictionaries[language];
  return (key, params) =>
    dictionary[key].replace(/\{(\w+)\}/g, (match, name: string) =>
      params && name in params ? String(params[name]) : match,
    );
}

/** `auto` → язык системы: русский, если WebView говорит по-русски, иначе английский. */
export function resolveLanguage(setting: LanguageSetting): Language {
  if (setting !== "auto") return setting;
  return navigator.language.toLowerCase().startsWith("ru") ? "ru" : "en";
}

export const I18nContext = createContext<Translate>(translator("ru"));

/** Функция перевода для текущего языка: `const t = useT(); t("instances.play")`. */
export function useT(): Translate {
  return useContext(I18nContext);
}

// --- Тексты из кодов бэкенда ---

const ERROR_KEYS: Partial<Record<string, Key>> = {
  io: "error.io",
  json: "error.json",
  invalid: "error.invalid",
  instanceNotFound: "error.instanceNotFound",
  versionNotFound: "error.versionNotFound",
  network: "error.network",
  download: "error.download",
  zip: "error.zip",
  unsupported: "error.unsupported",
  alreadyRunning: "error.alreadyRunning",
  launch: "error.launch",
  tauri: "error.tauri",
  unknown: "error.unknown",
  notAnImage: "error.notAnImage",
  imageTooLarge: "error.imageTooLarge",
  modUnavailable: "error.modUnavailable",
  modDownloadBlocked: "error.modDownloadBlocked",
  curseForgeKeyMissing: "error.curseForgeKeyMissing",
  curseForgeForbidden: "error.curseForgeForbidden",
  media: "error.media",
  versionInUse: "error.versionInUse",
  contentMissing: "error.contentMissing",
  contentClash: "error.contentClash",
  trash: "error.trash",
  elyCredentials: "error.elyCredentials",
  elyTwoFactor: "error.elyTwoFactor",
  elySession: "error.elySession",
  keyring: "error.keyring",
  keyringMissing: "error.keyringMissing",
  keyringLocked: "error.keyringLocked",
  needsXrandr: "error.needsXrandr",
};

export function describeError(error: AppError, t: Translate): string {
  if (error.kind === "notSignedIn") {
    return t(error.devBuild ? "error.notSignedInDev" : "error.notSignedIn");
  }
  const key = ERROR_KEYS[error.kind];
  if (!key) return error.message; // код из новой версии бэкенда, перевода ещё нет
  return t(key, {
    name: error.name ?? "",
    version: error.version ?? "",
    url: error.url ?? "",
    detail: error.detail ?? error.message,
    max: error.maxMb ?? "",
    loader: error.loader ?? "",
  });
}

export function megabytes(bytes: number, t: Translate): string {
  return t("size.mb", { value: Math.round(bytes / (1024 * 1024)) });
}

/** Размер файла: меньше мегабайта — в килобайтах, чтобы мелкие моды не были «0 МБ». */
export function fileSize(bytes: number, t: Translate): string {
  if (bytes >= 1024 * 1024) {
    return t("size.mb", {
      value: (bytes / (1024 * 1024)).toFixed(bytes >= 10 * 1024 * 1024 ? 0 : 1),
    });
  }
  return t("size.kb", { value: Math.max(1, Math.round(bytes / 1024)) });
}

/** Процент загрузки: 0…100. */
export function percentOf(status: Extract<Status, { kind: "downloading" }>): number {
  return status.totalFiles === 0 ? 100 : Math.floor((status.doneFiles * 100) / status.totalFiles);
}

/** Текст статуса запуска на текущем языке. */
export function describeStatus(status: Status, t: Translate): string {
  switch (status.kind) {
    case "preparing":
      return t(status.demo ? "status.preparingDemo" : "status.preparing", {
        version: status.version,
      });
    case "downloading":
      if (status.totalFiles === 0) return t(`status.upToDate.${status.stage}`);
      if (status.doneFiles === 0) {
        return t(`status.downloadStart.${status.stage}`, {
          files: status.totalFiles,
          size: megabytes(status.totalBytes, t),
        });
      }
      if (status.doneFiles === status.totalFiles) return t(`status.downloadDone.${status.stage}`);
      return t(`status.progress.${status.stage}`, { percent: percentOf(status) });
    case "javaReady":
      return t("status.javaReady", { major: status.major, path: status.path });
    case "installingLoader":
      return t("status.installingLoader", { step: status.step, total: status.total });
    case "started":
      return t("status.started", { memory: status.memoryMb, dir: status.gameDir });
    case "stopping":
      return t("status.stopping");
    case "exited":
      if (status.code === 0) return t("status.exitedOk");
      if (status.code === null) return t("status.exitedKilled");
      return t("status.exitedCode", { code: status.code });
    case "lost":
      return t("status.lost", { detail: status.detail });
  }
}

const KIND_KEYS: Partial<Record<string, Key>> = {
  snapshot: "version.snapshot",
  old_beta: "version.oldBeta",
  old_alpha: "version.oldAlpha",
};

export function versionLabel(version: VersionEntry, manifest: VersionManifest, t: Translate) {
  if (version.id === manifest.latest.release) return t("version.latestRelease", { id: version.id });
  if (version.id === manifest.latest.snapshot) {
    return t("version.latestSnapshot", { id: version.id });
  }
  const key = KIND_KEYS[version.type];
  return key ? t(key, { id: version.id }) : version.id;
}
