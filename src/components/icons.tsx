// Свои простые иконки: линии толщиной 1.5, цвет берут от текста (currentColor).

import type { ReactNode } from "react";

interface Props {
  size?: number;
}

/** Любой значок отсюда — чтобы класть их в списки (пункты панели, вкладки). */
export type IconComponent = (props: Props) => ReactNode;

function Icon({ size = 18, children }: Props & { children: ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="square"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export function GridIcon(props: Props) {
  return (
    <Icon {...props}>
      <rect x="4" y="4" width="6.5" height="6.5" />
      <rect x="13.5" y="4" width="6.5" height="6.5" />
      <rect x="4" y="13.5" width="6.5" height="6.5" />
      <rect x="13.5" y="13.5" width="6.5" height="6.5" />
    </Icon>
  );
}

export function SlidersIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
      <rect x="13" y="5" width="4" height="4" />
      <rect x="7" y="15" width="4" height="4" />
    </Icon>
  );
}

export function PlusIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M12 5v14M5 12h14" />
    </Icon>
  );
}

export function PlayIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M8 5.5v13l10-6.5z" fill="currentColor" stroke="none" />
    </Icon>
  );
}

export function PauseIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M8 5.5h3v13H8zM13 5.5h3v13h-3z" fill="currentColor" stroke="none" />
    </Icon>
  );
}

/** Квадрат — «остановить игру». */
export function StopIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M7 7h10v10H7z" fill="currentColor" stroke="none" />
    </Icon>
  );
}

export function PreviousIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M17 6v12l-8.5-6z" fill="currentColor" stroke="none" />
      <path d="M7 6v12" />
    </Icon>
  );
}

export function NextIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M7 6v12l8.5-6z" fill="currentColor" stroke="none" />
      <path d="M17 6v12" />
    </Icon>
  );
}

/** Нота — пустая обложка и «ничего не играет». */
export function NoteIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M10 17.5V6l9-2v11.5" />
      <rect x="5" y="15" width="5" height="4" fill="currentColor" stroke="none" />
      <rect x="14" y="13" width="5" height="4" fill="currentColor" stroke="none" />
    </Icon>
  );
}

export function CloseIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M6 6l12 12M18 6L6 18" />
    </Icon>
  );
}

export function MoreIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M5.5 12h1M11.5 12h1M17.5 12h1" strokeWidth="2.5" />
    </Icon>
  );
}

export function EditIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M15 5l4 4L9 19H5v-4L15 5zM12.5 7.5l4 4" />
    </Icon>
  );
}

export function CopyIcon(props: Props) {
  return (
    <Icon {...props}>
      <rect x="8.5" y="8.5" width="11" height="11" />
      <path d="M15.5 5.5V4.5h-11v11h1" />
    </Icon>
  );
}

export function FolderIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M3.5 6.5h6l2 2h9v10h-17v-12z" />
    </Icon>
  );
}

export function TrashIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 12.5h9l1-12.5M10.5 10.5v6M13.5 10.5v6" />
    </Icon>
  );
}

/** Стопка версий — для страницы скачанных версий. */
export function StackIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M12 4l8.5 4-8.5 4-8.5-4L12 4zM3.5 12l8.5 4 8.5-4M3.5 16l8.5 4 8.5-4" />
    </Icon>
  );
}

/** Динамик с волнами — громкость; без звука — динамик с крестиком. */
export function VolumeIcon({ muted, ...props }: Props & { muted: boolean }) {
  return (
    <Icon {...props}>
      <path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z" fill="currentColor" stroke="none" />
      {muted ? (
        <path d="M15.5 9.5l5 5M20.5 9.5l-5 5" />
      ) : (
        <path d="M15 9a4 4 0 0 1 0 6M17.5 6.5a7.5 7.5 0 0 1 0 11" strokeLinecap="butt" />
      )}
    </Icon>
  );
}

// --- Разделы лаунчера и вкладки настроек ---

/** Кружок с треугольником «плей» — раздел «играть». */
export function PlayCircleIcon(props: Props) {
  return (
    <Icon {...props}>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M10.2 8.6v6.8l5.4-3.4z" fill="currentColor" stroke="none" />
    </Icon>
  );
}

/** Шестерёнка — «настройки». Восемь прямых зубьев: в духе остальных угловатых значков. */
export function GearIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M10.2 5.3L10.4 2.9L13.6 2.9L13.8 5.3L15.5 6L17.3 4.5L19.5 6.7L18 8.6L18.7 10.2L21.1 10.4L21.1 13.6L18.7 13.8L18 15.4L19.5 17.3L17.3 19.5L15.5 18L13.8 18.7L13.6 21.1L10.4 21.1L10.2 18.7L8.6 18L6.7 19.5L4.5 17.3L6 15.4L5.3 13.8L2.9 13.6L2.9 10.4L5.3 10.2L6 8.5L4.5 6.7L6.7 4.5L8.5 6Z" />
      <circle cx="12" cy="12" r="2.8" />
    </Icon>
  );
}

/** Кусочек пазла — «моды». */
export function PuzzleIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M5 7h4a2 2 0 1 1 4 0h4v4a2 2 0 1 1 0 4v4H5z" />
    </Icon>
  );
}

/** Коробка — «сборки» (модпаки). */
export function BoxIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M12 3.5l8 4v9l-8 4-8-4v-9zM4 7.5l8 4 8-4M12 11.5v9" />
    </Icon>
  );
}

/** Человек — аккаунт. */
export function UserIcon(props: Props) {
  return (
    <Icon {...props}>
      <circle cx="12" cy="8.5" r="3.5" />
      <path d="M5 20a7 7 0 0 1 14 0" />
    </Icon>
  );
}

/** Палитра — вкладка «оформление». */
export function PaletteIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M12 3.5a8.5 8.5 0 0 0 0 17c1.1 0 1.7-.7 1.7-1.6 0-1.2-1-1.5-1-2.6 0-.9.7-1.5 1.6-1.5h2.2a3.5 3.5 0 0 0 3.5-3.5c0-4.4-3.6-7.8-8-7.8z" />
      <path d="M7.6 12.1h.8M9.1 8.3h.8M13.1 7.1h.8M16.1 9.3h.8" strokeWidth="2" />
    </Icon>
  );
}

/** Окно с боковой панелью — вкладка «интерфейс». */
export function LayoutIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M3.5 4.5h17v15h-17zM9 4.5v15" />
    </Icon>
  );
}

/** Чашка — вкладка «java». */
export function CupIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M4.5 9.5h11v4a5 5 0 0 1-5 5h-1a5 5 0 0 1-5-5z" />
      <path d="M15.5 11h1.5a2.5 2.5 0 0 1 0 5h-2" />
      <path d="M8.5 3.5v3M12 3.5v3" />
    </Icon>
  );
}

/** Искра — вкладка «анимации». */
export function SparkIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M11 3.5l1.8 5.7 5.7 1.8-5.7 1.8-1.8 5.7-1.8-5.7-5.7-1.8 5.7-1.8z" />
      <path d="M18 15.5v4M16 17.5h4" />
    </Icon>
  );
}

/** Цилиндр-хранилище — вкладка «хранилище». */
export function DriveIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M4.5 6.5c0-1.4 3.4-2.5 7.5-2.5s7.5 1.1 7.5 2.5v11c0 1.4-3.4 2.5-7.5 2.5s-7.5-1.1-7.5-2.5z" />
      <path d="M4.5 6.5c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5M4.5 12c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5" />
    </Icon>
  );
}

/** Стрелка по кругу — «сбросить». */
export function ResetIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M5 12a7 7 0 1 0 2.05-4.95" />
      <path d="M5.6 8.5l3.6-.7-2.8-2.9z" fill="currentColor" stroke="none" />
    </Icon>
  );
}

/** Лупа — поиск. */
export function SearchIcon(props: Props) {
  return (
    <Icon {...props}>
      <circle cx="10.5" cy="10.5" r="6" />
      <path d="M15 15l5 5" />
    </Icon>
  );
}

/** Стрелка в лоток — скачать, установить. */
export function DownloadIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M12 4v11M7.5 10.5L12 15l4.5-4.5M4.5 19.5h15" />
    </Icon>
  );
}

/** Галочка — сделано, установлено. */
export function CheckIcon(props: Props) {
  return (
    <Icon {...props}>
      <path d="M5 12.5l4.5 4.5L19 7.5" />
    </Icon>
  );
}

export function ChevronIcon({ up, ...props }: Props & { up: boolean }) {
  return (
    <Icon {...props}>
      <path d={up ? "M6 15l6-6 6 6" : "M6 9l6 6 6-6"} />
    </Icon>
  );
}
