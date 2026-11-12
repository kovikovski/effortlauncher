// Чтобы лаунчер вёл себя как программа, а не как вкладка браузера.
//
// Интерфейс живёт во встроенном движке (WebKitGTK на Linux, WebView2 на Windows), и у движка
// есть браузерные привычки: меню по правому клику с «Назад» и «Перезагрузить», F5, печать
// по Ctrl+P, листание истории боковыми кнопками мыши. Здесь они выключаются.
// Остальное (выделение текста, перетаскивание картинок, курсор) — в App.css.

/** Поля, где своё меню по правому клику нужно: в нём «Копировать» и «Вставить». */
const EDITABLE = "input, textarea, select, [contenteditable='true']";

/** С Ctrl: печать, сохранить страницу, исходный код, поиск, загрузки, история. */
const BROWSER_CTRL_KEYS = new Set(["KeyP", "KeyS", "KeyU", "KeyF", "KeyG", "KeyJ", "KeyH"]);

export function installNativeFeel() {
  window.addEventListener("contextmenu", (event) => {
    if (event.target instanceof Element && event.target.closest(EDITABLE)) return;
    // Лазейка для разработчика: в отладочной сборке Shift + правый клик открывает
    // обычное меню с инспектором. В релизе инспектора нет вовсе.
    if (import.meta.env.DEV && event.shiftKey) return;
    event.preventDefault();
  });

  // capture: true — ловим раньше всех остальных обработчиков.
  window.addEventListener(
    "keydown",
    (event) => {
      if (isBrowserShortcut(event)) event.preventDefault();
    },
    { capture: true },
  );

  // Боковые кнопки мыши («назад» и «вперёд») листают историю, как в браузере.
  window.addEventListener("mouseup", (event) => {
    if (event.button === 3 || event.button === 4) event.preventDefault();
  });
}

/**
 * Проверка по `event.code` — физической клавише, а не по букве: с русской раскладкой
 * Ctrl+R приходит как Ctrl+«к», и проверка по `event.key` его бы пропустила.
 */
function isBrowserShortcut(event: KeyboardEvent): boolean {
  const ctrl = event.ctrlKey || event.metaKey;
  const { code } = event;

  // Перезагрузка и инспектор. В отладке оставляем — при разработке это удобно.
  if (code === "F5" || (ctrl && code === "KeyR")) return !import.meta.env.DEV;
  if (code === "F12" || (ctrl && event.shiftKey && code === "KeyI")) return !import.meta.env.DEV;

  // «Найти дальше» и режим каретки (F7 в WebView2).
  if (code === "F3" || code === "F7") return true;
  // Назад и вперёд по истории.
  if (event.altKey && (code === "ArrowLeft" || code === "ArrowRight")) return true;

  return ctrl && !event.altKey && BROWSER_CTRL_KEYS.has(code);
}
