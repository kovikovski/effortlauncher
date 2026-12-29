// «Тихий режим»: игра запущена, а окно лаунчера не в фокусе — значит, играют, и лаунчер
// не должен отнимать у игры ни процессор, ни видеокарту. Визуализатор, опрос плеера и
// бесконечные анимации встают, лог обновляется реже. Вернулись в окно — всё как было.

import { createContext, useContext, useEffect, useState } from "react";

export const QuietContext = createContext(false);

export function useQuiet(): boolean {
  return useContext(QuietContext);
}

/** Включает тихий режим по правилу выше; для CSS он — атрибут `data-quiet` на документе. */
export function useQuietMode(playing: boolean): boolean {
  const [focused, setFocused] = useState(() => document.hasFocus());

  useEffect(() => {
    const focus = () => setFocused(true);
    const blur = () => setFocused(false);
    window.addEventListener("focus", focus);
    window.addEventListener("blur", blur);
    return () => {
      window.removeEventListener("focus", focus);
      window.removeEventListener("blur", blur);
    };
  }, []);

  const quiet = playing && !focused;
  useEffect(() => {
    document.documentElement.toggleAttribute("data-quiet", quiet);
  }, [quiet]);
  return quiet;
}
