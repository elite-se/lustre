import {
  ArrowRightFromLine,
  ArrowRightToLine,
  CircleHelp,
  Lock,
  MapPin,
  Loader2,
  TriangleAlert,
  Workflow,
} from "lucide-react";
import { useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";

import {
  loadSolver,
  stateGraph,
  stateMachine,
  type Settings,
  type StateGraph,
  type VariableKind,
} from "./engine";
import { Empty, ErrorMessage } from "./Panels";
import { NestedDiagram, StateDiagram } from "./StateDiagram";
import { useStored } from "./stored";
import { ZoomPane } from "./ZoomPane";

interface Props {
  source: string;
  settings: Settings;
  nodes: string[];
  initialNode: string;
  /** Whether a solver is chosen and can load: the graph needs one. */
  canSolve: boolean;
}

const kinds: Record<VariableKind, { icon: typeof MapPin; label: string }> = {
  input: { icon: ArrowRightToLine, label: "input" },
  local: { icon: MapPin, label: "internal" },
  output: { icon: ArrowRightFromLine, label: "output" },
  constant: { icon: Lock, label: "constant" },
  unknown: { icon: CircleHelp, label: "open first value" },
};

type Shape = "flat" | "nested";

/**
 * The state machine of a node: the formulas that the prover checks, and on
 * request a diagram of the states that runs reach.
 */
export function StateMachinePanel({ source, settings, nodes, initialNode, canSolve }: Props) {
  const [chosen, setChosen] = useState(initialNode);
  const node = nodes.includes(chosen) ? chosen : initialNode;

  return (
    <div className="space-y-3 text-sm">
      <div className="flex flex-wrap items-end gap-3">
        <div className="grid gap-1.5">
          <Label htmlFor="machine-node">Node</Label>
          <Select value={node} onValueChange={setChosen}>
            <SelectTrigger id="machine-node" size="sm" className="w-48">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {nodes.map((name) => (
                <SelectItem key={name} value={name}>
                  {name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <span className="flex-1" />
        {node && <ShowGraph source={source} settings={settings} node={node} canSolve={canSolve} />}
      </div>
      <FormulaView source={source} settings={settings} node={node} />
    </div>
  );
}

/**
 * The diagram in a dialog that fills the window: flat, every state of the
 * node with its calls, or nested, each call a machine of its own.
 */
function ShowGraph({
  source,
  settings,
  node,
  canSolve,
}: {
  source: string;
  settings: Settings;
  node: string;
  canSolve: boolean;
}) {
  const [shape, setShape] = useStored<Shape>("graphShape", "flat", ["flat", "nested"]);
  const [graph, setGraph] = useState<
    | { status: "loading" }
    | { status: "done"; value: StateGraph }
    | { status: "failed"; error: string }
    | null
  >(null);

  // The solver explores when the dialog opens; the program cannot change while
  // it is open.
  async function explore() {
    setGraph({ status: "loading" });
    try {
      const openSession = (await loadSolver()).open;
      setGraph({
        status: "done",
        value: await stateGraph(source, node, openSession, { settings }),
      });
    } catch (error) {
      setGraph({ status: "failed", error: String(error) });
    }
  }

  return (
    <Dialog
      onOpenChange={(open) => {
        if (open) void explore();
        else setGraph(null);
      }}
    >
      <DialogTrigger asChild>
        <Button
          variant="outline"
          size="sm"
          data-action="show-graph"
          disabled={!canSolve}
          title={canSolve ? undefined : "The graph needs a solver: choose one in the Proof tab"}
        >
          <Workflow />
          Show graph
        </Button>
      </DialogTrigger>
      <DialogContent className="top-4 right-4 bottom-4 left-4 flex w-auto max-w-none translate-x-0 translate-y-0 flex-col sm:max-w-none">
        <DialogHeader>
          <DialogTitle>State machine of {node}</DialogTitle>
          <DialogDescription>
            {shape === "flat"
              ? "Every state of the node and its calls together. Point at a state to bring out its transitions."
              : "The node and each call as a machine of its own, inside the part that makes the call. Machines in regions side by side run at the same time."}
          </DialogDescription>
        </DialogHeader>
        <div className="flex flex-wrap items-center gap-3">
          <Tabs value={shape} onValueChange={(value) => setShape(value as Shape)}>
            <TabsList>
              <TabsTrigger value="flat" data-action="flat-graph">
                Flat
              </TabsTrigger>
              <TabsTrigger value="nested" data-action="nested-graph">
                Nested
              </TabsTrigger>
            </TabsList>
          </Tabs>
          <span className="text-xs text-muted-foreground">
            Scroll or pinch to zoom, drag to move, double-click to fit.
          </span>
        </div>
        {graph?.status === "loading" && (
          <p className="flex items-center gap-2 text-sm text-muted-foreground">
            <Loader2 className="size-4 animate-spin" />
            Z3 is listing the states…
          </p>
        )}
        {graph?.status === "failed" && <ErrorMessage>{graph.error}</ErrorMessage>}
        {graph?.status === "done" && (
          <>
            <Caveats graph={graph.value} shape={shape} />
            {/* A new pane per shape, so that each starts fitted. */}
            <ZoomPane key={shape} className="min-h-0 flex-1 rounded-md border">
              <div data-testid="state-diagram">
                {shape === "flat" ? (
                  <StateDiagram graph={graph.value} />
                ) : (
                  <NestedDiagram graph={graph.value} />
                )}
              </div>
            </ZoomPane>
            <GraphNotes shape={shape} />
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}

/**
 * Where the diagram may differ from the program's meaning. The diagram comes
 * from running the interpreter, not from the prover.
 */
function Caveats({ graph, shape }: { graph: StateGraph; shape: Shape }) {
  const coupled = graph.parts.filter((part) => part.dependsOnCalls);
  const caveats: string[] = [];
  if (shape === "nested") {
    caveats.push(
      "An abstraction: each machine shows only what its part remembers and its own inputs. The parts exchange values within a step, so together the machines allow more runs than the node has.",
    );
    if (coupled.length > 0) {
      caveats.push(
        `${coupled.map((part) => part.name || part.node).join(", ")} also depend${coupled.length === 1 ? "s" : ""} on what ${coupled.length === 1 ? "its" : "their"} calls remember, which the labels do not show; such a machine can go to different states on the same inputs.`,
      );
    }
  }
  if (graph.incomplete) caveats.push(`Incomplete: ${graph.incomplete}.`);
  if (caveats.length === 0) return null;
  return (
    <div
      role="note"
      data-testid="graph-caveats"
      className="flex gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs text-amber-900 dark:text-amber-200"
    >
      <TriangleAlert className="mt-0.5 size-3.5 shrink-0" />
      <ul className="space-y-0.5">
        {caveats.map((caveat) => (
          <li key={caveat}>
            <Rich text={caveat} />
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Text with `code` in backticks. */
function Rich({ text }: { text: string }) {
  return text
    .split("`")
    .map((part, index) => (index % 2 === 1 ? <Code key={index}>{part}</Code> : part));
}

/** What the diagram shows. */
function GraphNotes({ shape }: { shape: Shape }) {
  return (
    <p className="max-w-2xl text-xs text-muted-foreground">
      Found by Z3 from the step relation that the prover checks. A state is what the node remembers
      from one step to the next: the operand of each <Code>pre</Code>. An arrow carries the inputs
      that take it; one without a label is taken whatever the inputs.
      {shape === "nested" &&
        " A call's arrows carry its own inputs, with the values its caller gives it in the runs that reach the state."}
    </p>
  );
}

/** The transition system that the prover checks, as formulas. */
function FormulaView({
  source,
  settings,
  node,
}: {
  source: string;
  settings: Settings;
  node: string;
}) {
  const machine = useMemo(() => {
    if (!node) return null;
    try {
      return { value: stateMachine(source, node, { settings }), error: null };
    } catch (error) {
      return { value: null, error: String(error) };
    }
  }, [source, node, settings]);

  return (
    <div className="space-y-4">
      <p className="max-w-xl text-muted-foreground">
        As the prover sees it, with every call inlined. <Code>x</Code> is a value in one state,{" "}
        <Code>x'</Code> its value in the next.
      </p>
      {machine?.error && <ErrorMessage>{machine.error}</ErrorMessage>}
      {machine?.value && (
        <>
          {machine.value.instances.length > 0 && (
            <Section title="Calls">
              <ul className="space-y-0.5">
                {machine.value.instances.map((instance) => (
                  <li key={instance.name}>
                    <Code>{instance.name}</Code>
                    <span className="text-muted-foreground">
                      {" "}
                      is the call of <Code>{instance.node}</Code> at {instance.call}
                    </span>
                  </li>
                ))}
              </ul>
            </Section>
          )}
          <Section title="Variables">
            <table className="text-xs" data-testid="machine-variables">
              <tbody>
                {machine.value.variables.map((variable) => {
                  const { icon: Icon, label } = kinds[variable.kind];
                  return (
                    <tr key={variable.name} data-kind={variable.kind}>
                      <td className="py-0.5 pr-3 align-top">
                        <span className="inline-flex items-center gap-1 font-mono">
                          <Icon aria-label={label} className="size-3.5 text-muted-foreground" />
                          {variable.name}
                        </span>
                      </td>
                      <td className="py-0.5 pr-3 align-top font-mono text-muted-foreground">
                        {variable.type}
                      </td>
                      <td className="py-0.5 align-top text-muted-foreground">
                        {variable.note ?? label}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </Section>
          <Section title="Initial states">
            <Formulas lines={machine.value.initial} label="initial states" />
          </Section>
          <Section title="Transition">
            <Formulas lines={machine.value.transition} label="transition" />
          </Section>
          <Section title="Properties">
            {machine.value.properties.length === 0 ? (
              <Empty>The node has no properties.</Empty>
            ) : (
              <ul className="space-y-2">
                {machine.value.properties.map((property) => (
                  <li key={property.number}>
                    <p>
                      {property.number}
                      {property.name && ` "${property.name}"`}
                      {property.instance && (
                        <span className="text-muted-foreground"> in {property.instance}</span>
                      )}
                    </p>
                    <dl className="mt-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 pl-4 text-xs">
                      <dt className="text-muted-foreground">initially</dt>
                      <dd className="font-mono">{property.initial}</dd>
                      <dt className="text-muted-foreground">after a transition</dt>
                      <dd className="font-mono">{property.after}</dd>
                    </dl>
                  </li>
                ))}
              </ul>
            )}
          </Section>
        </>
      )}
    </div>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section>
      <h3 className="mb-1 text-xs font-medium tracking-wide text-muted-foreground uppercase">
        {title}
      </h3>
      {children}
    </section>
  );
}

function Formulas({ lines, label }: { lines: string[]; label: string }) {
  if (lines.length === 0) return <Empty>Nothing: every state qualifies.</Empty>;
  return (
    <ul
      aria-label={label}
      className="space-y-0.5 rounded-md border bg-muted/30 px-3 py-2 font-mono text-xs"
      translate="no"
    >
      {lines.map((line, index) => (
        <li key={index} className="pl-4 -indent-4 break-words">
          {line}
        </li>
      ))}
    </ul>
  );
}

function Code({ children }: { children: React.ReactNode }) {
  return <code className="font-mono text-xs">{children}</code>;
}
