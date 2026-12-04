import { Info, Loader2, Play } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

import { Editor, type EditorHandle } from "./Editor";
import {
  check,
  loadSolver,
  prove,
  simulate,
  type CheckResult,
  type Outcome,
  type Place,
  type Settings,
} from "./engine";
import { editKey, inputRows, toCsv, type Cell, type Edits } from "./inputs";
import { Empty, ErrorMessage, ProblemsPanel, ProofPanel, SimulationPanel } from "./Panels";
import type { Session } from "./sessions";

export type SolverState =
  | { status: "loading" }
  | { status: "ready" }
  | { status: "failed"; message: string };

type Tab = "simulation" | "proof";

interface Props {
  session: Session;
  /** Whether the toolchain has loaded. */
  ready: boolean;
  solver: SolverState;
  onSourceChange(source: string): void;
}

/**
 * One session: the editor with its problems below it, and beside them the
 * simulation and the proof. The app mounts a new one for each session.
 */
export function Workspace({ session, ready, solver, onSourceChange }: Props) {
  const editor = useRef<EditorHandle>(null);
  const [source, setSource] = useState(session.source);
  const [checked, setChecked] = useState<{ source: string; result: CheckResult } | null>(null);
  const [tab, setTab] = useState<Tab>("simulation");

  const [proving, setProving] = useState(false);
  const [outcomes, setOutcomes] = useState<Outcome[] | null>(null);
  const [proofError, setProofError] = useState<string | null>(null);
  const [maxDepth, setMaxDepth] = useState(20);

  const [simNode, setSimNode] = useState("");
  const [steps, setSteps] = useState(20);
  // Inputs are generated, and the user's edits are kept on top; see inputs.ts.
  const [generation, setGeneration] = useState(0);
  const [edits, setEdits] = useState<Edits>({});

  const settings: Settings = useMemo(
    () => ({ dialect: session.dialect, features: session.features }),
    [session.dialect, session.features],
  );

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

  const reveal = (place: Place) => editor.current?.reveal(place.startUtf16, place.endUtf16);

  async function runProof() {
    setProving(true);
    setProofError(null);
    setOutcomes(null);
    try {
      const openSession = await loadSolver();
      setOutcomes(await prove(source, openSession, { settings, maxDepth }));
    } catch (error) {
      setProofError(String(error));
    } finally {
      setProving(false);
    }
  }

  const status = !ready ? "loading" : errors > 0 ? "errors" : "clean";
  const canProve = usable && solver.status === "ready" && !proving;

  return (
    <ResizablePanelGroup orientation="horizontal" className="min-h-0 flex-1">
      <ResizablePanel defaultSize="55%" minSize="25%">
        <ResizablePanelGroup orientation="vertical">
          <ResizablePanel defaultSize="72%" minSize="20%">
            <Editor
              ref={editor}
              initial={session.source}
              checked={
                checked && { source: checked.source, diagnostics: checked.result.diagnostics }
              }
              onChange={(changed) => {
                setSource(changed);
                onSourceChange(changed);
              }}
            />
          </ResizablePanel>
          <ResizableHandle withHandle />
          <ResizablePanel defaultSize="28%" minSize="10%">
            <section aria-label="problems" className="flex h-full flex-col">
              <h2 className="flex items-center gap-2 border-b px-4 py-1.5 text-sm font-medium">
                Problems
                <Badge variant={errors > 0 ? "destructive" : "secondary"}>
                  {result?.diagnostics.length ?? 0}
                </Badge>
                <span className="flex-1" />
                <span
                  data-status={status}
                  className={cn(
                    "font-normal",
                    status === "errors" ? "text-destructive" : "text-muted-foreground",
                  )}
                >
                  {status === "loading"
                    ? "Loading…"
                    : status === "errors"
                      ? `${errors} error${errors === 1 ? "" : "s"}`
                      : "No errors"}
                </span>
              </h2>
              <div className="min-h-0 flex-1 overflow-auto px-4 py-2">
                {result && (
                  <ProblemsPanel
                    diagnostics={result.diagnostics}
                    reveal={reveal}
                    apply={(fix) => editor.current?.apply(fix)}
                  />
                )}
              </div>
            </section>
          </ResizablePanel>
        </ResizablePanelGroup>
      </ResizablePanel>
      <ResizableHandle withHandle />
      <ResizablePanel defaultSize="45%" minSize="25%">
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
                        For k = 0, 1, 2, … the prover looks for a counterexample of k + 1 steps and
                        tries to prove the property by k-induction. It stops at this k: a property
                        neither proved nor refuted by then is unknown.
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
                  {solver.status === "loading" || proving ? (
                    <Loader2 className="animate-spin" />
                  ) : (
                    <Play />
                  )}
                  {solver.status === "loading" ? "Loading Z3" : proving ? "Proving" : "Prove"}
                </Button>
                {!usable && result && (
                  <span className="pb-2 text-sm text-muted-foreground">
                    Fix the errors to prove.
                  </span>
                )}
              </div>
              {solver.status === "failed" && <ErrorMessage>{solver.message}</ErrorMessage>}
              {proofError && <ErrorMessage>{proofError}</ErrorMessage>}
              {outcomes && <ProofPanel outcomes={outcomes} reveal={reveal} />}
              {!proving && !outcomes && !proofError && solver.status !== "failed" && (
                <Empty>Prove checks every property with Z3, in this browser.</Empty>
              )}
            </TabsContent>
          </div>
        </Tabs>
      </ResizablePanel>
    </ResizablePanelGroup>
  );
}
