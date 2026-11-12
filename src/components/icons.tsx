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

export function ChevronIcon({ up, ...props }: Props & { up: boolean }) {
  return (
    <Icon {...props}>
      <path d={up ? "M6 15l6-6 6 6" : "M6 9l6 6 6-6"} />
    </Icon>
  );
}
