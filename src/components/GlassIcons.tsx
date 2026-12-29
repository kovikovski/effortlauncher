import { memo } from "react";
import type { Instance } from "../api";
import { InstanceIcon } from "./InstanceIcon";

const paths = {
  together:
    "M14 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0M2 20v-1.5C2 15.8 5.2 14 10 14s8 1.8 8 4.5V20M17 5a3.3 3.3 0 0 1 0 6.4M19 14.5c2 .9 3 2 3 4V20",
  home: "M3 10 12 3l9 7v9a2 2 0 0 1-2 2h-4v-7H9v7H5a2 2 0 0 1-2-2Z",
  worlds: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2c-6 5-6 15 0 20 6-5 6-15 0-20Z",
  screenshots:
    "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2ZM3 17l5-5 4 4 4-5 5 5M14 8a1 1 0 1 1-2 0 1 1 0 0 1 2 0",
  console: "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2ZM7 9l3 3-3 3m6 0h4",
  time: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M12 6v6l4 2",
  packs: "m12 2 10 5.5V17L12 22 2 17V7.5ZM2 7.5 12 13l10-5.5M12 22v-9M7 5l10 5",
  mods: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M16 8l-2.5 5.5L8 16l2.5-5.5Z",
  star: "m12 2 3 6.4 7 1-5 5 1.2 7-6.2-3.3-6.2 3.3 1.2-7-5-5 7-1Z",
  folder: "M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2ZM3 10h18",
  next: "m9 5 7 7-7 7",
  prev: "m15 5-7 7 7 7",
  backups: "M3 4v6h6M3 10a9 9 0 1 1 2 8M12 7v5l3 2",
  ram: "M3 6h18v11H3zM6 17v2m4-2v2m4-2v2m4-2v2M7 10v3m5-3v3m5-3v3",
};
export function Glyph({
  name,
  size = 20,
  fill = false,
}: {
  name: keyof typeof paths;
  size?: number;
  fill?: boolean;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={fill ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={paths[name]} />
    </svg>
  );
}

// Собственная изометрическая текстура. У сборки один и тот же блок при любой сортировке.
const materials = [
  ["#b4ec73", "#8ac854", "#638f37", "#ab7954", "#8e5938", "#6b432f"],
  ["#baf7ff", "#73dedb", "#489aaf", "#678599", "#4a637c", "#354459"],
  ["#fea28b", "#e96853", "#af4a4b", "#924f53", "#6d3b46", "#533139"],
  ["#e2cbff", "#bea1fa", "#8060d7", "#8976bd", "#7056a1", "#533d87"],
];
export const PackArt = memo(function PackArt({ instance }: { instance: Instance }) {
  if (instance.icon) return <InstanceIcon instance={instance} className="block-art" />;
  const seed = Array.from(instance.id).reduce((n, c) => (n * 31 + c.charCodeAt(0)) >>> 0, 0);
  const palette = materials[((seed >>> 6) + 3) % materials.length];
  // По одному контуру на цвет вместо 192 отдельных узлов на блок.
  const face = (index: number) => {
    const paths = palette.map(() => "");
    for (let i = 0; i < 64; i++) {
      const x = i % 8,
        y = Math.floor(i / 8),
        r = Math.abs(Math.sin(seed + i * 814 + index * 18));
      const top = !index || y < 2 || (y === 2 && r > 0.6);
      const color = (top ? 0 : 3) + (r > 0.85 ? 0 : r > 0.3 ? 1 : 2);
      paths[color] += `M${x} ${y}h1.04v1.04h-1.04Z`;
    }
    return paths.map((d, i) => (d ? <path key={i} d={d} fill={palette[i]} /> : null));
  };
  return (
    <svg className="block-art" viewBox="0 0 32 34" aria-hidden="true">
      <g transform="matrix(1.86 1 -1.86 1 16 1)">{face(0)}</g>
      <g transform="matrix(1.86 1 0 2 1.12 9)">{face(1)}</g>
      <g transform="matrix(1.86 -1 0 2 16 17)">
        {face(2)}
        <rect width="8" height="8" fill="#060a23" opacity=".34" />
      </g>
    </svg>
  );
});
