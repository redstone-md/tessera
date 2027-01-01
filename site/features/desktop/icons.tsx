const PATHS = {
  wifi: "M3 9a13 13 0 0 1 18 0M6 12.5a8.5 8.5 0 0 1 12 0M9 16a4 4 0 0 1 6 0M12 19.2v.1",
  volume: "M4 9.5v5h3.5L12 18.500V5.500L7.5 9.500ZM15.5 9a4.2 4.2 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11",
  bluetooth: "M7 7.5 17 16.5 12 21V3l5 4.500L7 16.5",
  battery: "M3 8h15v8H3ZM21 11v2M6 11v2M9 11v2M12 11v2",
  settings: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.500v5M9 14.500v5",
  keyboard: "M3 7h18v10H3ZM7 10.500v.1M11 10.500v.1M15 10.500v.1M8 14h8",
  search: "M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13ZM15.5 15.5 20 20",
  folder: "M3 6.500h6l2 2.500h10v10H3Z",
  file: "M6 3h8l4 4.500V21H6ZM14 3v4.500h4",
  code: "M8.5 7 3.5 12l5 5M15.5 7l5 5-5 5",
  globe: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18ZM3 12h18M12 3c5 5 5 13 0 18M12 3c-5 5-5 13 0 18",
  mail: "M3 6h18v12H3ZM3 7l9 7 9-7",
  music: "M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0ZM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z",
  photo: "M3 5h18v14H3ZM3 16l5-5 5 5 3-3 5 5M16 9v.1",
  terminal: "M4 6l5 6-5 6M12 18h8",
  trash: "M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14",
  power: "M12 3v9M6.5 6.500a8 8 0 1 0 11 0",
  shield: "M12 3 4.5 6v6c0 4.5 3 7.5 7.5 9 4.5-1.5 7.5-4.5 7.5-9V6Z",
  arrow: "M5 12h14M13 6l6 6-6 6",
  pause: "M8 5v14M16 5v14",
  play: "M7 4.500v15L20 12Z",
} as const;

export type IconName = keyof typeof PATHS;

export function Icon({ name, className }: { name: IconName; className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      width="1em"
      height="1em"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <path d={PATHS[name]} />
    </svg>
  );
}

/** The mark of Tessera: four tiles that stand as a T. */
export function Mark({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 56 56" width="1em" height="1em" fill="currentColor" className={className} aria-hidden="true">
      <rect width="14.9" height="14.9" rx="4.5" />
      <rect x="20.5" width="14.9" height="14.9" rx="4.5" />
      <rect x="41.1" width="14.9" height="14.9" rx="4.5" />
      <rect x="20.5" y="20.5" width="14.9" height="35.5" rx="7.45" />
    </svg>
  );
}
