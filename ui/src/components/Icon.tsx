const PATHS = {
  sidebar: "M2 3h12v10H2zM6 3v10",
  split: "M2 3h12v10H2zM8 3v10",
  full: "M2 3h12v10H2zM5 6.5h6M5 9.5h6",
  inbox: "M2 9l2-6h8l2 6v4H2zM2 9h3.5l1 2h3l1-2H14",
  drafts: "M3 13l.7-3L11 2.7l2.3 2.3L6 12.3zM9.5 4.2l2.3 2.3",
  sent: "M14 2L2 7l4.5 2.5L9 14zM14 2L6.5 9.5",
  archive: "M2 3h12v3H2zM3 6v7h10V6M6.5 9h3",
  trash: "M3 4.5h10M6 4.5V3h4v1.5M4.2 4.5l.6 8.5h6.4l.6-8.5M6.8 7v3.5M9.2 7v3.5",
  search: "M7 2.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9M10.3 10.3L14 14",
  signOut: "M6 3H3v10h3M7 8h6M10.5 5.5L13 8l-2.5 2.5",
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
