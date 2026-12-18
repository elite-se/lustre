import {
  ChevronRight,
  Crosshair,
  Info,
  Lightbulb,
  Link2,
  MessageSquareText,
  Shuffle,
  Wand2,
} from "lucide-react";
import { createContext, useContext, useState } from "react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { cn } from "@/lib/utils";

import type {
  CheckResult,
  Diagnostic,
  Fix,
  KindReport,
  Outcome,
  Place,
  Run,
  Trace,
} from "./engine";
import { explain } from "./engine";
import type { Cell } from "./inputs";
import { describeProperty } from "./properties";
import { TraceView } from "./TraceView";

type Reveal = (place: Place) => void;

/** The name of the program in the editor. Places in other programs, which it
 * includes, are shown with their program's name. */
export const ProgramName = createContext("");

function Where({ place }: { place: Place }) {
  const here = useContext(ProgramName) === place.file;
  return (
    <span className="mr-2 font-mono text-xs text-muted-foreground tabular-nums">
      {!here && `${place.file}:`}
      {place.line}:{place.column}
    </span>
  );
}

export function Empty({ children }: { children: React.ReactNode }) {
  return <p className="text-sm text-muted-foreground">{children}</p>;
}

export function ErrorMessage({ children }: { children: React.ReactNode }) {
  return <p className="text-sm whitespace-pre-wrap text-destructive">{children}</p>;
}

export function ProblemsPanel({
  diagnostics,
  reveal,
  apply,
}: {
  diagnostics: Diagnostic[];
  reveal: Reveal;
  apply(fix: Fix): void;
}) {
  if (diagnostics.length === 0) {
    return <Empty>No problems.</Empty>;
  }
  return (
    <ul className="space-y-3">
      {diagnostics.map((diagnostic, index) => (
        <li key={index} data-severity={diagnostic.severity}>
          <Problem diagnostic={diagnostic} reveal={reveal} apply={apply} />
        </li>
      ))}
    </ul>
  );
}

/**
 * One problem as a tree: the message, and below it a card for each part of the
 * diagnostic: where it is, its notes, help and fixes, the explanation of its
 * code, and last the related places.
 */
function Problem({
  diagnostic,
  reveal,
  apply,
}: {
  diagnostic: Diagnostic;
  reveal: Reveal;
  apply(fix: Fix): void;
}) {
  const [open, setOpen] = useState(true);
  const place = (label: Diagnostic["primary"]) => (
    <button type="button" className="text-left" onClick={() => reveal(label.place)}>
      <Where place={label.place} />
      {label.message ? (
        <Rich text={label.message} />
      ) : (
        <span className="text-muted-foreground">here</span>
      )}
    </button>
  );
  return (
    <Collapsible open={open} onOpenChange={setOpen}>
      <div className="flex items-start gap-1">
        <CollapsibleTrigger asChild>
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={open ? "fold" : "unfold"}
            className="group mt-0.5"
          >
            <ChevronRight className="transition-transform group-data-[state=open]:rotate-90" />
          </Button>
        </CollapsibleTrigger>
        <button
          type="button"
          className="flex-1 text-left text-sm"
          onClick={() => reveal(diagnostic.primary.place)}
        >
          <Badge
            variant={diagnostic.severity === "error" ? "destructive" : "outline"}
            className="mr-2 font-mono"
          >
            {diagnostic.code}
          </Badge>
          <Where place={diagnostic.primary.place} />
          <Rich text={diagnostic.message} />
        </button>
      </div>
      <CollapsibleContent>
        <ul className="mt-1.5 ml-3 space-y-1.5 border-l pl-4">
          <Branch kind="location">{place(diagnostic.primary)}</Branch>
          {diagnostic.notes.map((note, index) => (
            <Branch key={`note-${index}`} kind="note">
              <Rich text={note} />
            </Branch>
          ))}
          {diagnostic.help.map((help, index) => (
            <Branch key={`help-${index}`} kind="help">
              <Rich text={help} />
            </Branch>
          ))}
          {diagnostic.fixes.map((fix, index) => (
            <Branch
              key={`fix-${index}`}
              kind="fix"
              action={
                <Button size="xs" variant="outline" onClick={() => apply(fix)}>
                  <Wand2 />
                  Apply
                </Button>
              }
            >
              <Rich text={fix.message} />
            </Branch>
          ))}
          <Explanation code={diagnostic.code} />
          {diagnostic.secondary.map((label, index) => (
            <Branch key={`related-${index}`} kind="related">
              {place(label)}
            </Branch>
          ))}
        </ul>
      </CollapsibleContent>
    </Collapsible>
  );
}

const branchKinds = {
  location: { icon: Crosshair, label: "location", className: "text-destructive" },
  note: { icon: MessageSquareText, label: "note", className: "text-muted-foreground" },
  help: { icon: Lightbulb, label: "help", className: "text-amber-700 dark:text-amber-300" },
  fix: { icon: Wand2, label: "fix", className: "text-emerald-700 dark:text-emerald-300" },
  explanation: { icon: Info, label: "explanation", className: "text-sky-700 dark:text-sky-300" },
  related: { icon: Link2, label: "related", className: "text-muted-foreground" },
};

/**
 * A card in a problem's tree, joined to the tree's line by a short tick: an
 * icon and the kind of card in a column of their own, then the content, then
 * an action if there is one.
 */
function Branch({
  kind,
  action,
  children,
}: {
  kind: keyof typeof branchKinds;
  action?: React.ReactNode;
  children: React.ReactNode;
}) {
  const style = branchKinds[kind];
  return (
    <li
      data-branch={kind}
      className="relative flex items-center gap-2 rounded-md border bg-muted/30 px-2.5 py-1.5 text-sm before:absolute before:top-1/2 before:-left-4 before:w-4 before:border-t"
    >
      <span
        className={cn(
          "inline-flex w-24 shrink-0 items-center gap-1.5 text-xs font-medium",
          style.className,
        )}
      >
        <style.icon className="size-3.5" />
        {style.label}
      </span>
      <span className="min-w-0 flex-1">{children}</span>
      {action}
    </li>
  );
}

/** Text with `backticks` shown as code. */
function Rich({ text }: { text: string }) {
  return (
    <>
      {text.split(/(`[^`]+`)/).map((part, index) =>
        part.startsWith("`") && part.endsWith("`") && part.length > 1 ? (
          <code key={index} className="rounded bg-muted px-1 font-mono text-[0.85em]">
            {part.slice(1, -1)}
          </code>
        ) : (
          part
        ),
      )}
    </>
  );
}

/** The long form of a code, as a card that unfolds. */
function Explanation({ code }: { code: string }) {
  const text = explain(code) ?? "";
  // The explanations are Markdown with fenced code; paragraphs and code are
  // enough here.
  const parts = text.split(/```\w*\n?/);
  const style = branchKinds.explanation;
  return (
    <li
      data-branch="explanation"
      className="relative rounded-md border bg-muted/30 px-2.5 py-1.5 text-sm before:absolute before:top-3.5 before:-left-4 before:w-4 before:border-t"
    >
      <Collapsible>
        <CollapsibleTrigger className="group flex w-full items-center gap-2 text-left">
          <span
            className={cn(
              "inline-flex w-24 shrink-0 items-center gap-1.5 text-xs font-medium",
              style.className,
            )}
          >
            <style.icon className="size-3.5" />
            {style.label}
          </span>
          <span className="flex-1">What {code} means</span>
          <ChevronRight className="size-3.5 text-muted-foreground transition-transform group-data-[state=open]:rotate-90" />
        </CollapsibleTrigger>
        <CollapsibleContent className="mt-2 space-y-2 pl-26">
          {parts.map((part, index) =>
            index % 2 === 1 ? (
              <pre
                key={index}
                className="overflow-x-auto rounded-md border bg-background p-2 font-mono text-xs"
              >
                {part.trimEnd()}
              </pre>
            ) : (
              part
                .split(/\n\s*\n/)
                .filter((paragraph) => paragraph.trim())
                .map((paragraph, inner) => (
                  <p key={`${index}-${inner}`}>
                    <Rich text={paragraph.replace(/\n/g, " ")} />
                  </p>
                ))
            ),
          )}
        </CollapsibleContent>
      </Collapsible>
    </li>
  );
}

const verdictStyle = {
  valid: "bg-emerald-600/10 text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300",
  reachable: "bg-emerald-600/10 text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300",
  falsified: "bg-destructive/10 text-destructive dark:bg-destructive/20",
  // As in Kind 2, a failure; for a mode, a mistake in the contract rather than
  // in the node.
  unreachable: "bg-amber-500/10 text-amber-700 dark:bg-amber-400/15 dark:text-amber-300",
  unknown: "bg-amber-500/10 text-amber-700 dark:bg-amber-400/15 dark:text-amber-300",
};

/** That a reachability property is false in the steps it looks in. */
function nowhere(kind: KindReport): string {
  if (kind.kind !== "reachable") {
    return "False in every step of every run.";
  }
  const { first, last } = kind;
  if (last === null) {
    return first === 0
      ? "False in every step of every run."
      : `False in every run from step ${first} on.`;
  }
  return first === last
    ? `False in step ${first} of every run.`
    : `False in steps ${first} to ${last} of every run.`;
}

export function ProofPanel({ outcomes, reveal }: { outcomes: Outcome[]; reveal: Reveal }) {
  if (outcomes.length === 0) {
    return (
      <Empty>
        The program has no properties. Add one with <code className="font-mono">check e;</code>
      </Empty>
    );
  }
  return (
    <ul className="divide-y">
      {outcomes.map((outcome, index) => {
        const { verdict } = outcome;
        return (
          <li key={index} data-verdict={verdict.kind} className="py-2">
            <button
              type="button"
              className="text-left text-sm"
              onClick={() => reveal(outcome.place)}
            >
              <Badge className={cn("mr-2 w-24 justify-center", verdictStyle[verdict.kind])}>
                {verdict.kind}
              </Badge>
              <Where place={outcome.place} />
              <Rich text={describeProperty(outcome.kind, outcome.name, outcome.contract)} /> of{" "}
              <code className="font-mono">{outcome.node}</code>
              {outcome.instance && (
                <span className="text-muted-foreground"> in {outcome.instance}</span>
              )}
              {outcome.contractAlone && (
                <span className="text-muted-foreground">, with its contract alone</span>
              )}
            </button>
            <div className="mt-1 ml-26 text-sm text-muted-foreground">
              {verdict.kind === "valid" && (
                <p>
                  Holds in every step (
                  {verdict.depth === null
                    ? "by an inductive invariant"
                    : `${verdict.depth}-inductive`}
                  ).
                </p>
              )}
              {verdict.kind === "unreachable" &&
                (outcome.kind.kind === "modeReachable" ? (
                  <p>
                    Active in no step of any run: its <Rich text="`require`" />s never hold
                    together.
                  </p>
                ) : (
                  <p>{nowhere(outcome.kind)}</p>
                ))}
              {verdict.kind === "reachable" && (
                <>
                  {outcome.kind.kind === "modeReachable" ? (
                    <p>Active in step {verdict.step} of this run.</p>
                  ) : (
                    <p>
                      True in step {verdict.step} of this run.
                      {verdict.replay === "confirmed" && " The interpreter confirms it."}
                      {verdict.replay === "undetermined" &&
                        ` The interpreter could not confirm it: ${verdict.note}`}
                      {verdict.replay === "contradicted" &&
                        " Internal error: the interpreter finds that the run does not reach it."}
                    </p>
                  )}
                  <TraceView trace={verdict.trace} highlight={verdict.step} />
                </>
              )}
              {verdict.kind === "unknown" && <p>{verdict.reason}</p>}
              {verdict.kind === "falsified" && (
                <>
                  <p>
                    False in step {verdict.step} of this run.
                    {verdict.replay === "confirmed" && " The interpreter confirms it."}
                    {verdict.replay === "undetermined" &&
                      ` The interpreter could not confirm it: ${verdict.note}`}
                    {verdict.replay === "contradicted" &&
                      " Internal error: the interpreter finds the property true on this run."}
                  </p>
                  <TraceView trace={verdict.trace} highlight={verdict.step} />
                </>
              )}
            </div>
          </li>
        );
      })}
    </ul>
  );
}

export function SimulationPanel({
  checked,
  node,
  setNode,
  steps,
  setSteps,
  regenerate,
  rows,
  edit,
  simulated,
  reveal,
}: {
  checked: CheckResult;
  node: string;
  setNode(node: string): void;
  steps: number;
  setSteps(steps: number): void;
  regenerate(): void;
  /** The inputs, one row per step. */
  rows: Cell[][];
  edit(step: number, input: number, value: Cell): void;
  simulated: { run: Run | null; error: string | null } | null;
  reveal: Reveal;
}) {
  const info = checked.nodes.find((candidate) => candidate.name === node);
  const run = simulated?.run ?? null;
  const violated = run?.properties.find((property) => property.violatedAt !== null)?.violatedAt;
  const [stepsText, setStepsText] = useState(String(steps));

  // The inputs as edited, and next to them the outputs and internal variables of
  // the run. A number being typed may not parse yet; then there is no run, and
  // only the outputs are shown, without values.
  const grid: Trace | null = info
    ? {
        columns: run?.trace.columns ?? [
          ...info.inputs.map((input) => ({
            name: input.name,
            type: input.type,
            shape: input.shape,
            role: "input" as const,
          })),
          ...info.outputs.map((output) => ({
            name: output.name,
            type: output.type,
            shape: output.shape,
            role: "output" as const,
          })),
        ],
        steps: rows.map((inputs, step) => [
          ...inputs,
          ...(run?.trace.steps[step]?.slice(info.inputs.length) ?? info.outputs.map(() => null)),
        ]),
      }
    : null;

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-end gap-3">
        <div className="grid gap-1.5">
          <Label htmlFor="sim-node">Node</Label>
          <Select value={node} onValueChange={setNode}>
            <SelectTrigger id="sim-node" className="w-48">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {checked.nodes.map((candidate) => (
                <SelectItem key={candidate.name} value={candidate.name}>
                  {candidate.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="grid gap-1.5">
          <Label htmlFor="sim-steps">Steps</Label>
          <Input
            id="sim-steps"
            type="number"
            min={1}
            max={1000}
            className="w-24"
            value={stepsText}
            onChange={(event) => {
              setStepsText(event.target.value);
              const parsed = Number(event.target.value);
              if (Number.isInteger(parsed) && parsed >= 1 && parsed <= 1000) setSteps(parsed);
            }}
          />
        </div>
        <Button variant="outline" onClick={regenerate} disabled={!info || info.inputs.length === 0}>
          <Shuffle />
          New inputs
        </Button>
      </div>
      {info && info.inputs.length > 0 && (
        <p className="text-sm text-muted-foreground">Change an input below, and the run follows.</p>
      )}
      {simulated?.error && <ErrorMessage>{simulated.error}</ErrorMessage>}
      {grid && <TraceView trace={grid} highlight={violated ?? undefined} onEdit={edit} />}
      {run && (run.properties.length > 0 || run.failedAssertions.length > 0) && (
        <section aria-label="properties in the simulated steps" className="space-y-1.5">
          <h3 className="text-sm font-medium">Properties</h3>
          <p className="text-xs text-muted-foreground">
            Only the steps above are checked. Whether a property holds in every run of the node is
            for the Proof tab to show.
          </p>
          <ul className="space-y-1 text-sm" data-testid="run-properties">
            {run.properties.map((property, index) => (
              <li key={index}>
                <button type="button" className="text-left" onClick={() => reveal(property.place)}>
                  <Where place={property.place} />
                  <Rich text={describeProperty(property.kind, property.name, null)} />{" "}
                  {property.violatedAt !== null
                    ? `false in step ${property.violatedAt}`
                    : property.reachedAt !== null
                      ? `reached in step ${property.reachedAt}`
                      : property.undefinedAt !== null
                        ? `no value in step ${property.undefinedAt}`
                        : property.kind.kind === "reachable" || property.kind.kind === "guard"
                          ? `not reached in these ${run.trace.steps.length} steps`
                          : `holds in all ${run.trace.steps.length} steps`}
                </button>
              </li>
            ))}
            {run.failedAssertions.map((assertion, index) => (
              <li key={`a${index}`}>
                <button type="button" className="text-left" onClick={() => reveal(assertion.place)}>
                  <Where place={assertion.place} />
                  {assertion.name !== null
                    ? `assumption "${assertion.name}"`
                    : assertion.contract
                      ? "assumption"
                      : "assertion"}{" "}
                  false in step {assertion.step}: the inputs are outside what the node assumes
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
