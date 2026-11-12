// Свои простые иконки: линии толщиной 1.5, цвет берут от текста (currentColor).

import type { ReactNode } from "react";

interface Props {
  size?: number;
}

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

export function ChevronIcon({ up, ...props }: Props & { up: boolean }) {
  return (
    <Icon {...props}>
      <path d={up ? "M6 15l6-6 6 6" : "M6 9l6 6 6-6"} />
    </Icon>
  );
}
