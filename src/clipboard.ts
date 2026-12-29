/**
 * Кладёт текст в буфер обмена; `false` — не вышло. Современный способ WebKitGTK может
 * запретить — тогда по-старому, через выделение в невидимом поле.
 */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const field = document.createElement("textarea");
    field.value = text;
    field.style.position = "fixed";
    field.style.opacity = "0";
    document.body.append(field);
    field.select();
    const done = document.execCommand("copy");
    field.remove();
    return done;
  }
}
