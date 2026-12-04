import { ChevronRight } from "lucide-react";
import { useState } from "react";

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
import { Textarea } from "@/components/ui/textarea";
import { cn } from "@/lib/utils";

import type { CheckResult, Diagnostic, Outcome, Place, Run } from "./engine";
import { explain } from "./engine";
import { TraceView } from "./TraceView";

type Reveal = (place: Place) => void;

function Where({ place }: { place: Place }) {
  return (
    <span className="mr-2 font-mono text-xs text-muted-foreground tabular-nums">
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
}: {
  diagnostics: Diagnostic[];
  reveal: Reveal;
}) {
  if (diagnostics.length === 0) {
    return <Empty>No problems.</Empty>;
  }
  return (
    <ul className="divide-y">
      {diagnostics.map((diagnostic, index) => (
        <li key={index} data-severity={diagnostic.severity} className="py-2">
          <Collapsible>
            <div className="flex items-start gap-2">
              <CollapsibleTrigger asChild>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label="explain"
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
                {diagnostic.message}
              </button>
            </div>
            <CollapsibleContent className="mt-2 ml-8">
              <Explanation code={diagnostic.code} rendered={diagnostic.rendered} />
            </CollapsibleContent>
          </Collapsible>
        </li>
      ))}
    </ul>
  );
}

/** The rendered diagnostic, then the long form of its code. */
function Explanation({ code, rendered }: { code: string; rendered: string }) {
  const text = explain(code) ?? "";
  // The explanations are Markdown with fenced code; paragraphs and code are
  // enough here.
  const parts = text.split(/```\w*\n?/);
  const block = "overflow-x-auto rounded-md border bg-muted/50 p-2 font-mono text-xs";
  return (
    <div className="space-y-2 text-sm">
      <pre className={block}>{rendered}</pre>
      {parts.map((part, index) =>
        index % 2 === 1 ? (
          <pre key={index} className={block}>
            {part.trimEnd()}
          </pre>
        ) : (
          part
            .split(/\n\s*\n/)
            .filter((paragraph) => paragraph.trim())
            .map((paragraph, inner) => (
              <p key={`${index}-${inner}`}>{paragraph.replace(/\n/g, " ")}</p>
            ))
        ),
      )}
    </div>
  );
}

const verdictStyle = {
  valid: "bg-emerald-600/10 text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300",
  falsified: "bg-destructive/10 text-destructive dark:bg-destructive/20",
  unknown: "bg-amber-500/10 text-amber-700 dark:bg-amber-400/15 dark:text-amber-300",
};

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
              <Badge className={cn("mr-2 w-20 justify-center", verdictStyle[verdict.kind])}>
                {verdict.kind}
              </Badge>
              <Where place={outcome.place} />
              {outcome.name ? `"${outcome.name}"` : "property"} of{" "}
              <code className="font-mono">{outcome.node}</code>
              {outcome.instance && (
                <span className="text-muted-foreground"> in {outcome.instance}</span>
              )}
            </button>
            <div className="mt-1 ml-22 text-sm text-muted-foreground">
              {verdict.kind === "valid" && <p>Holds in every step ({verdict.depth}-inductive).</p>}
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
  inputs,
  setInputs,
  generate,
  run,
  result,
  error,
  reveal,
}: {
  checked: CheckResult;
  node: string;
  setNode(node: string): void;
  steps: number;
  setSteps(steps: number): void;
  inputs: string;
  setInputs(inputs: string): void;
  generate(): void;
  run(): void;
  result: Run | null;
  error: string | null;
  reveal: Reveal;
}) {
  const info = checked.nodes.find((candidate) => candidate.name === node);
  const violated = result?.properties.find((property) => property.violatedAt !== null)?.violatedAt;
  const [stepsText, setStepsText] = useState(String(steps));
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
            max={10000}
            className="w-24"
            value={stepsText}
            onChange={(event) => {
              setStepsText(event.target.value);
              const parsed = Number(event.target.value);
              if (Number.isInteger(parsed) && parsed >= 1) setSteps(parsed);
            }}
          />
        </div>
        <Button variant="outline" onClick={generate} disabled={!info || info.inputs.length === 0}>
          Random inputs
        </Button>
        <Button onClick={run} disabled={!info}>
          Run
        </Button>
      </div>
      {info && info.inputs.length > 0 && (
        <div className="grid gap-1.5">
          <Label htmlFor="sim-inputs">Inputs, one row per step</Label>
          <Textarea
            id="sim-inputs"
            spellCheck={false}
            value={inputs}
            onChange={(event) => setInputs(event.target.value)}
            rows={6}
            className="font-mono text-xs"
          />
        </div>
      )}
      {error && <ErrorMessage>{error}</ErrorMessage>}
      {result && (
        <>
          <ul className="space-y-1 text-sm" data-testid="run-properties">
            {result.properties.map((property, index) => (
              <li key={index}>
                <button type="button" className="text-left" onClick={() => reveal(property.place)}>
                  <Where place={property.place} />
                  {property.violatedAt !== null
                    ? `false in step ${property.violatedAt}`
                    : property.undefinedAt !== null
                      ? `no value in step ${property.undefinedAt}`
                      : `holds in all ${result.trace.steps.length} steps`}
                </button>
              </li>
            ))}
            {result.failedAssertions.map((assertion, index) => (
              <li key={`a${index}`}>
                <button type="button" className="text-left" onClick={() => reveal(assertion.place)}>
                  <Where place={assertion.place} />
                  assertion false in step {assertion.step}: the inputs are outside what the node
                  assumes
                </button>
              </li>
            ))}
          </ul>
          <TraceView trace={result.trace} highlight={violated ?? undefined} />
        </>
      )}
    </div>
  );
}
