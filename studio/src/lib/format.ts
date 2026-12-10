/** Picoseconds in the largest unit that keeps a leading digit. */
export function formatTime(ps: number | null | undefined): string {
  if (ps == null) return "—";
  if (ps < 1e3) return `${ps} ps`;
  const [v, unit] = ps < 1e6 ? [ps / 1e3, "ns"] : ps < 1e9 ? [ps / 1e6, "µs"] : [ps / 1e9, "ms"];
  return `${Number(v.toFixed(3))} ${unit}`;
}

export function formatProb(p: number): string {
  return p === 0 ? "0" : p < 1e-4 ? p.toExponential(1) : p.toFixed(4);
}
