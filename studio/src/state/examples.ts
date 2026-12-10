// Example programs bundled with the Studio: the repository's examples/ folder,
// so the CLI, the documentation and the Studio show the very same files.
const raw = import.meta.glob<string>("../../../examples/*.qfhdl", { query: "?raw", import: "default", eager: true });

export interface Example {
  id: string;
  file: string;
  source: string;
}

/** Display order; anything not listed follows alphabetically. */
const ORDER = ["bell-adaptive", "teleport", "ghz", "reset-by-feedback", "echo"];

export const EXAMPLES: Example[] = Object.entries(raw)
  .map(([path, text]) => {
    const file = path.split("/").at(-1)!;
    return { id: file.replace(/\.qfhdl$/, ""), file, source: text.replace(/\r\n/g, "\n") };
  })
  .sort((a, b) => {
    const ia = ORDER.indexOf(a.id);
    const ib = ORDER.indexOf(b.id);
    return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib) || a.id.localeCompare(b.id);
  });
