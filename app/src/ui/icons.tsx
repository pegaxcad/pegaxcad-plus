/** Şerit düğmelerinin çizimleri (tasarim/ekranlar/Main.dc.html). 24 × 24 birim. */
const PATHS = {
  segment: "M4 20L20 4",
  line: "M3 18l6-9 5 5 7-10",
  polygon: "M5 19L7 5l12 3-2 11z",
  point: "M12 6v12M6 12h12",
  text: "M5 6h14M12 6v13",
  move: "M12 3v18M3 12h18M12 3l-3 3M12 3l3 3",
  copy: "M8 8h12v12H8zM4 16V4h12",
  offset: "M5 8h10v10M9 4h10v10",
  extend: "M4 12h16M14 6l6 6-6 6",
  trim: "M6 6l12 12M6 18L18 6",
  measure: "M3 17L17 3l4 4L7 21zM7 13l2 2M11 9l2 2",
  area: "M4 4h16v16H4zM4 14l6-6 10 10",
  azimuth: "M12 21V3M12 12l7-5",
  transform: "M20 12a8 8 0 1 1-16 0a8 8 0 1 1 16 0M4 12h16M12 4c3 3 3 13 0 16",
  stakeout: "M12 22s7-7 7-12a7 7 0 10-14 0c0 5 7 12 7 12zM14 10a2 2 0 1 1-4 0a2 2 0 1 1 4 0",
  search: "M18 11a7 7 0 1 1-14 0a7 7 0 1 1 14 0M20 20l-4-4",
  close: "M6 6l12 12M6 18L18 6",
} as const;
export type IconName = keyof typeof PATHS;

export function Icon({ name, size = 18, width = 1.6 }: { name: IconName; size?: number; width?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={width} aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  );
}
