const PATHS = {
  sidebar: "M2 3h12v10H2zM6 3v10",
  split: "M2 3h12v10H2zM8 3v10",
  full: "M2 3h12v10H2zM5 6.5h6M5 9.5h6",
  compose: "M8 3v10M3 8h10",
  minimize: "M4 11h8",
  maximize: "M4 4h8v8H4z",
  restore: "M3.5 6h6.5v6.5H3.5zM6 6V3.5h6.5V10H10",
  close: "M4 4l8 8M12 4l-8 8",
};

export default function Icon({ name }: { name: keyof typeof PATHS }) {
  return (
    <svg width="18" height="18" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d={PATHS[name]} />
    </svg>
  );
}
