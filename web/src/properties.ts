import type { KindReport } from "./engine";

/**
 * What a property is, as a person names it: `"name"`, ``guarantee "T1" of
 * contract `spec` ``, ``ensure of mode `running` ``. Code is between
 * backticks. The contract of the node itself goes without saying.
 */
export function describeProperty(
  kind: KindReport,
  name: string | null,
  contract: string | null,
): string {
  const named = (word: string) => (name === null ? word : `${word} "${name}"`);
  const ofContract = contract?.startsWith("contract ") ? ` of ${contract}` : "";
  switch (kind.kind) {
    case "property":
    case "reachable":
      return name === null ? "property" : `"${name}"`;
    case "guard":
      return named("guard");
    case "subrange":
      return `"${name ?? "subrange"}"`;
    case "refinement":
      return `"${name ?? "refinement"}"`;
    case "assumption":
      return named("assumption") + ofContract;
    case "guarantee":
      return named("guarantee") + ofContract;
    case "ensure":
      return `${named("ensure")} of mode \`${kind.mode}\`${ofContract}`;
    case "modeReachable":
      return `mode \`${kind.mode}\`${ofContract}`;
    case "oneModeActive":
      return `one mode active${ofContract}`;
  }
}
