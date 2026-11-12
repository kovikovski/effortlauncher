// Логотип effortlauncher: угловатая «e», нарисованная одной линией, и зелёный блочный
// курсор терминала. Та же геометрия — в src-tauri/icons/icon.svg (из него делаются
// иконки приложения): меняешь здесь — поменяй и там.
//
// Цвета заданы в App.css (.logo-e, .logo-cursor), а не атрибутами SVG: переменные CSS
// в атрибутах понимает не каждый движок, а нам нужны и WebKitGTK, и WebView2.

/** Линия «e»: от середины вправо, вверх, влево, вниз и вправо — открытый низ буквы. */
export const LOGO_E_PATH = "M12 32H42V18H12V46H40";

interface Props {
  size?: number;
  className?: string;
}

export function Logo({ size = 24, className }: Props) {
  return (
    <svg
      className={className}
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      aria-hidden="true"
    >
      {/* pathLength="1" — чтобы анимация прорисовки не зависела от настоящей длины линии. */}
      <path
        className="logo-e"
        d={LOGO_E_PATH}
        pathLength={1}
        strokeWidth="6"
        strokeLinecap="square"
      />
      <rect className="logo-cursor" x="46" y="39" width="8" height="10" />
    </svg>
  );
}
