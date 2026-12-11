import { Info, Loader2, Play, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { useDefaultLayout } from "react-resizable-panels";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

import { Editor, type EditorHandle } from "./Editor";
import {
  check,
  loadSolver,
  prove,
  recordSessions,
  simulate,
  type CheckResult,
  type Outcome,
  type Recording,
  type Place,
  type Settings,
} from "./engine";
import { editKey, inputRows, toCsv, type Cell, type Edits } from "./inputs";
import {
  Empty,
  ErrorMessage,
  ProblemsPanel,
  ProgramName,
  ProofPanel,
  SimulationPanel,
} from "./Panels";
import type { Session } from "./sessions";
import { TranscriptDialog, type Transcript } from "./TranscriptDialog";
import { StateMachinePanel } from "./StateMachine";
import { useStored } from "./stored";

export type SolverState =
  | { status: "loading" }
  | { status: "ready" }
  | { status: "failed"; message: string };

type Tab = "simulation" | "proof";
type BottomTab = "problems" | "machine";

/** The solvers that can run in the page. */
type SolverName = "z3";
const solverKey = "lustre.solver";

/** Z3 unless the user cleared the field; an empty string stores that. */
function savedSolver(): SolverName | null {
  try {
    return localStorage.getItem(solverKey) === "" ? null : "z3";
  } catch {
    return "z3";
  }
}

interface Props {
  session: Session;
  /** The other programs open in the app, by name, which `include` may name. */
  others: Record<string, string>;
  /** Whether the toolchain has loaded. */
  ready: boolean;
  solver: SolverState;
  onSourceChange(source: string): void;
}

/**
 * One session: the editor with its problems below it, and beside them the
 * simulation and the proof. The app mounts a new one for each session.
 */
export function Workspace({ session, others, ready, solver, onSourceChange }: Props) {
  const editor = useRef<EditorHandle>(null);
  const [source, setSource] = useState(session.source);
  const [checked, setChecked] = useState<{ source: string; result: CheckResult } | null>(null);
  // Which tabs are open and how large the panels are, as the user left them.
  const [tab, setTab] = useStored<Tab>("tab", "simulation", ["simulation", "proof"]);
  const [bottomTab, setBottomTab] = useStored<BottomTab>("bottomTab", "problems", [
    "problems",
    "machine",
  ]);
  const sides = useDefaultLayout({ id: "lustre.sides", panelIds: ["source", "run"] });
  const stack = useDefaultLayout({ id: "lustre.stack", panelIds: ["editor", "problems"] });
  const [chosenSolver, setChosenSolver] = useState<SolverName | null>(savedSolver);

  const [proving, setProving] = useState(false);
  const [outcomes, setOutcomes] = useState<Outcome[] | null>(null);
  const [proofError, setProofError] = useState<string | null>(null);
  const [transcript, setTranscript] = useState<Transcript | null>(null);
  const [maxDepth, setMaxDepth] = useState(20);

  const [simNode, setSimNode] = useState("");
  const [steps, setSteps] = useState(20);
  // Inputs are generated, and the user's edits are kept on top; see inputs.ts.
  const [generation, setGeneration] = useState(0);
  const [edits, setEdits] = useState<Edits>({});

  const settings: Settings = useMemo(
    () => ({
      dialect: session.dialect,
      features: session.features,
      name: session.name,
      files: others,
    }),
    [session.dialect, session.features, session.name, others],
  );
  // Places in an included program are listed, but not shown in the editor.
  const here = (place: Place) => place.file === session.name;

  // Check while the user types, a moment after the last key.
  useEffect(() => {
    if (!ready) return;
    const timer = setTimeout(() => setChecked({ source, result: check(source, settings) }), 150);
    return () => clearTimeout(timer);
  }, [ready, source, settings]);

  const result = checked?.result;
  const errors =
    result?.diagnostics.filter((diagnostic) => diagnostic.severity === "error").length ?? 0;
  const usable = result !== undefined && errors === 0 && checked?.source === source;

  // The chosen node, or a default while there is none or it no longer exists.
  const node = result?.nodes.some((candidate) => candidate.name === simNode)
    ? simNode
    : (result?.rootNodes[0] ?? result?.nodes[0]?.name ?? "");
  const info = result?.nodes.find((candidate) => candidate.name === node);
  const rows = useMemo(
    () => (info ? inputRows(info, steps, generation, edits) : []),
    [info, steps, generation, edits],
  );

  // Simulating is quick, so the run follows every change of the program or the
  // inputs. It uses the source that was checked, which the nodes belong to.
  const simulated = useMemo(() => {
    if (!checked || errors > 0 || !info) return null;
    try {
      const run = simulate(checked.source, info.name, toCsv(info, rows), { settings, steps });
      return { run, error: null };
    } catch (error) {
      return { run: null, error: String(error) };
    }
  }, [checked, errors, info, rows, settings, steps]);

  function edit(step: number, input: number, value: Cell) {
    if (!info) return;
    setEdits((current) => ({ ...current, [editKey(info.name, info.inputs[input], step)]: value }));
  }

  const reveal = (place: Place) => {
    if (here(place)) editor.current?.reveal(place.startUtf16, place.endUtf16);
  };

  async function runProof() {
    setProving(true);
    setProofError(null);
    setOutcomes(null);
    setTranscript(null);
    let recording: Recording | null = null;
    try {
      const z3 = await loadSolver();
      recording = recordSessions(z3.open, "Z3");
      setOutcomes(
        await prove(source, recording.open, { settings, maxDepth, parallel: z3.parallel }),
      );
    } catch (error) {
      setProofError(String(error));
    } finally {
      setProving(false);
      // Also after a failure: the transcript shows how far the solver got.
      if (recording) {
        setTranscript({ solver: "Z3", nodes: result?.provable ?? [], text: recording.text() });
      }
    }
  }

  const canProve = usable && chosenSolver === "z3" && solver.status === "ready" && !proving;
  const nodeNames = result?.nodes.map((candidate) => candidate.name) ?? [];
  const firstToProve = result?.provable[0] ?? result?.rootNodes[0] ?? nodeNames[0] ?? "";

  function chooseSolver(value: SolverName | null) {
    setChosenSolver(value);
    try {
      localStorage.setItem(solverKey, value ?? "");
    } catch {
      // Without storage the choice lasts for this page only.
    }
  }

  return (
    <ProgramName.Provider value={session.name}>
      <ResizablePanelGroup
        orientation="horizontal"
        className="min-h-0 flex-1"
        defaultLayout={sides.defaultLayout}
        onLayoutChanged={sides.onLayoutChanged}
      >
        <ResizablePanel id="source" defaultSize="55%" minSize="25%">
          <ResizablePanelGroup
            orientation="vertical"
            defaultLayout={stack.defaultLayout}
            onLayoutChanged={stack.onLayoutChanged}
          >
            <ResizablePanel id="editor" defaultSize="72%" minSize="20%">
              <Editor
                ref={editor}
                initial={session.source}
                checked={
                  checked && {
                    source: checked.source,
                    diagnostics: checked.result.diagnostics
                      .filter((diagnostic) => here(diagnostic.primary.place))
                      .map((diagnostic) => ({
                        ...diagnostic,
                        fixes: diagnostic.fixes.filter((fix) =>
                          fix.edits.every((change) => here(change.place)),
                        ),
                      })),
                  }
                }
                onChange={(changed) => {
                  setSource(changed);
                  onSourceChange(changed);
                }}
              />
            </ResizablePanel>
            <ResizableHandle withHandle />
            <ResizablePanel id="problems" defaultSize="28%" minSize="10%">
              <Tabs
                value={bottomTab}
                onValueChange={(value) => setBottomTab(value as BottomTab)}
                className="flex h-full flex-col gap-0"
                aria-label="problems"
              >
                <div className="flex items-center gap-2 border-b pr-4 pl-2">
                  <TabsList variant="line" className="justify-start">
                    <TabsTrigger value="problems">
                      Problems
                      <Badge variant={errors > 0 ? "destructive" : "secondary"}>
                        {result?.diagnostics.length ?? 0}
                      </Badge>
                    </TabsTrigger>
                    <TabsTrigger value="machine" data-action="state-machine">
                      State machine
                    </TabsTrigger>
                  </TabsList>
                </div>
                <div className="min-h-0 flex-1 overflow-auto px-4 py-2">
                  <TabsContent value="problems">
                    {result && (
                      <ProblemsPanel
                        diagnostics={result.diagnostics}
                        reveal={reveal}
                        apply={(fix) => {
                          if (fix.edits.every((change) => here(change.place)))
                            editor.current?.apply(fix);
                        }}
                      />
                    )}
                  </TabsContent>
                  <TabsContent value="machine">
                    {checked && usable && bottomTab === "machine" ? (
                      <StateMachinePanel
                        source={checked.source}
                        settings={settings}
                        nodes={nodeNames}
                        initialNode={firstToProve}
                        canSolve={chosenSolver !== null && solver.status !== "failed"}
                      />
                    ) : (
                      <Empty>Fix the errors to see the state machine.</Empty>
                    )}
                  </TabsContent>
                </div>
              </Tabs>
            </ResizablePanel>
          </ResizablePanelGroup>
        </ResizablePanel>
        <ResizableHandle withHandle />
        <ResizablePanel id="run" defaultSize="45%" minSize="25%">
          <Tabs
            value={tab}
            onValueChange={(value) => setTab(value as Tab)}
            className="flex h-full flex-col gap-0"
          >
            <TabsList variant="line" className="w-full justify-start border-b px-2">
              <TabsTrigger value="simulation">Simulation</TabsTrigger>
              <TabsTrigger value="proof">Proof</TabsTrigger>
            </TabsList>
            <div className="min-h-0 min-w-0 flex-1 overflow-auto p-4">
              <TabsContent value="simulation">
                {result && errors === 0 ? (
                  <SimulationPanel
                    checked={result}
                    node={node}
                    setNode={setSimNode}
                    steps={steps}
                    setSteps={setSteps}
                    regenerate={() => {
                      setGeneration((current) => current + 1);
                      setEdits({});
                    }}
                    rows={rows}
                    edit={edit}
                    simulated={simulated}
                    reveal={reveal}
                  />
                ) : (
                  <Empty>Fix the errors to simulate.</Empty>
                )}
              </TabsContent>
              <TabsContent value="proof" className="space-y-4">
                <div className="flex flex-wrap items-end gap-3">
                  <div className="grid gap-1.5">
                    <Label htmlFor="solver">Solver</Label>
                    <div className="relative">
                      <Select
                        value={chosenSolver ?? ""}
                        onValueChange={(value) => chooseSolver(value as SolverName)}
                      >
                        <SelectTrigger id="solver" className="w-36" data-action="solver">
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          <SelectItem value="z3">Z3</SelectItem>
                        </SelectContent>
                      </Select>
                      {chosenSolver && (
                        <button
                          type="button"
                          aria-label="clear the solver"
                          data-action="clear-solver"
                          onClick={() => chooseSolver(null)}
                          className="absolute top-1/2 right-8 -translate-y-1/2 rounded-sm p-0.5 text-muted-foreground hover:bg-muted hover:text-foreground"
                        >
                          <X className="size-3.5" />
                        </button>
                      )}
                    </div>
                  </div>
                  <div className="grid gap-1.5">
                    <div className="flex items-center gap-1">
                      <Label htmlFor="depth">Max depth</Label>
                      <Tooltip>
                        <TooltipTrigger asChild>
                          <button
                            type="button"
                            aria-label="what max depth means"
                            className="text-muted-foreground"
                          >
                            <Info className="size-3.5" />
                          </button>
                        </TooltipTrigger>
                        <TooltipContent className="max-w-72">
                          For k = 0, 1, 2, … the prover looks for a counterexample of k + 1 steps
                          and tries to prove the property by k-induction. It stops at this k: a
                          property neither proved nor refuted by then is unknown.
                        </TooltipContent>
                      </Tooltip>
                    </div>
                    <Input
                      id="depth"
                      type="number"
                      min={0}
                      max={200}
                      className="w-24"
                      value={maxDepth}
                      onChange={(event) => setMaxDepth(Math.max(0, Number(event.target.value)))}
                    />
                  </div>
                  <Button onClick={runProof} disabled={!canProve} data-action="prove">
                    {chosenSolver === "z3" && (solver.status === "loading" || proving) ? (
                      <Loader2 className="animate-spin" />
                    ) : (
                      <Play />
                    )}
                    {chosenSolver === "z3" && solver.status === "loading"
                      ? "Loading Z3"
                      : proving
                        ? "Proving"
                        : "Prove"}
                  </Button>
                  <TranscriptDialog transcript={transcript} />
                  {!usable && result && (
                    <span className="pb-2 text-sm text-muted-foreground">
                      Fix the errors to prove.
                    </span>
                  )}
                </div>
                {chosenSolver === "z3" && solver.status === "failed" && (
                  <ErrorMessage>{solver.message}</ErrorMessage>
                )}
                {proofError && <ErrorMessage>{proofError}</ErrorMessage>}
                {outcomes && <ProofPanel outcomes={outcomes} reveal={reveal} />}
                {chosenSolver === null && <Empty>Choose a solver to prove.</Empty>}
                {chosenSolver === "z3" &&
                  !proving &&
                  !outcomes &&
                  !proofError &&
                  solver.status !== "failed" && (
                    <Empty>
                      Prove checks every property with Z3, in this browser. Afterwards, SMT-LIB
                      shows what the prover sent to Z3 and what Z3 answered.
                    </Empty>
                  )}
              </TabsContent>
            </div>
          </Tabs>
        </ResizablePanel>
      </ResizablePanelGroup>
    </ProgramName.Provider>
  );
}
