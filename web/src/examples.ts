// The valid programs of the test corpus, as examples to start from.
const files = import.meta.glob<string>("../../core/tests/corpus/*.lus", {
  query: "?raw",
  import: "default",
  eager: true,
});

export const examples: { name: string; source: string }[] = Object.entries(files)
  .map(([path, source]) => ({
    name: path
      .split("/")
      .pop()!
      .replace(/\.lus$/, ""),
    source,
  }))
  .toSorted((a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name));
