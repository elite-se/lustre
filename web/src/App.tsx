import { useEffect, useMemo, useRef, useState } from "react";

import { Loader2, Play } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

import { Editor, type EditorHandle } from "./Editor";
import {
  check,
  loadSolver,
  loadToolchain,
  prove,
  simulate,
  type CheckResult,
  type Outcome,
  type Place,
  type Run,
  type Settings,
} from "./engine";
import { examples } from "./examples";
import { randomInputs } from "./inputs";
import { Empty, ErrorMessage, ProblemsPanel, ProofPanel, SimulationPanel } from "./Panels";

type Tab = "problems" | "proof" | "simulation";
type SolverState =
  | { status: "loading" }
  | { status: "ready" }
  | { status: "failed"; message: string };

const firstExample = examples.find((example) => example.name === "counter") ?? examples[0];

export function App() {
  const editor = useRef<EditorHandle>(null);
  const [ready, setReady] = useState(false);
  const [solver, setSolver] = useState<SolverState>({ status: "loading" });
  const [source, setSource] = useState(firstExample?.source ?? "");
  const [fby, setFby] = useState(false);
  const [checked, setChecked] = useState<{ source: string; result: CheckResult } | null>(null);
  const [tab, setTab] = useState<Tab>("problems");

  const [proving, setProving] = useState(false);
  const [outcomes, setOutcomes] = useState<Outcome[] | null>(null);
  const [proofError, setProofError] = useState<string | null>(null);
  const [maxDepth, setMaxDepth] = useState(20);

  const [simNode, setSimNode] = useState("");
  const [steps, setSteps] = useState(20);
  const [inputs, setInputs] = useState("");
  const [run, setRun] = useState<Run | null>(null);
  const [simError, setSimError] = useState<string | null>(null);

  const settings: Settings = useMemo(() => ({ features: { fby } }), [fby]);

  useEffect(() => {
    loadToolchain().then(() => setReady(true));
    loadSolver().then(
      () => setSolver({ status: "ready" }),
      (error: unknown) => setSolver({ status: "failed", message: String(error) }),
    );
  }, []);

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

  const reveal = (place: Place) => editor.current?.reveal(place.startUtf16, place.endUtf16);

  async function runProof() {
    setTab("proof");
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

  function generateInputs() {
    const info = result?.nodes.find((candidate) => candidate.name === node);
    if (info) setInputs(randomInputs(info, steps));
  }

  function runSimulation() {
    setSimError(null);
    const info = result?.nodes.find((candidate) => candidate.name === node);
    if (!info) return;
    let table = inputs;
    // Inputs that do not fit the node, or too few rows: start from random ones.
    const header =
      table
        .split("\n")[0]
        ?.split(",")
        .map((cell) => cell.trim()) ?? [];
    const rows = table.split("\n").filter((line) => line.trim()).length - 1;
    const fits = info.inputs.every((input) => header.includes(input.name));
    if (info.inputs.length > 0 && (!fits || rows < steps)) {
      table = randomInputs(info, steps);
      setInputs(table);
    }
    try {
      setRun(simulate(source, node, table, { settings, steps }));
    } catch (error) {
      setRun(null);
      setSimError(String(error));
    }
  }

  const status = !ready ? "loading" : errors > 0 ? "errors" : "clean";
  const canProve = usable && solver.status === "ready" && !proving;

  return (
    <TooltipProvider>
      <div className="flex h-screen flex-col bg-background text-foreground">
        <header className="flex flex-wrap items-center gap-4 border-b px-4 py-2">
          <h1 className="text-base font-semibold">Lustre</h1>
          <div className="flex items-center gap-2">
            <Label htmlFor="example">Example</Label>
            <Select
              defaultValue={firstExample?.name}
              onValueChange={(name) => {
                const example = examples.find((candidate) => candidate.name === name);
                if (example) editor.current?.load(example.source);
              }}
            >
              <SelectTrigger id="example" size="sm" className="w-36">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {examples.map((example) => (
                  <SelectItem key={example.name} value={example.name}>
                    {example.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <Tooltip>
            <TooltipTrigger asChild>
              <div className="flex items-center gap-2">
                <Switch id="fby" checked={fby} onCheckedChange={setFby} />
                <Label htmlFor="fby">fby</Label>
              </div>
            </TooltipTrigger>
            <TooltipContent>Kind 2 3.0.0 has no fby; its development version does</TooltipContent>
          </Tooltip>
          <div className="flex items-center gap-2">
            <Label htmlFor="depth">Depth</Label>
            <Input
              id="depth"
              type="number"
              min={0}
              max={200}
              className="h-7 w-20"
              value={maxDepth}
              onChange={(event) => setMaxDepth(Math.max(0, Number(event.target.value)))}
            />
          </div>
          <div className="flex-1" />
          <span
            data-status={status}
            className={cn(
              "text-sm",
              status === "errors" ? "text-destructive" : "text-muted-foreground",
            )}
          >
            {status === "loading"
              ? "Loading…"
              : status === "errors"
                ? `${errors} error${errors === 1 ? "" : "s"}`
                : "No errors"}
          </span>
          <Tooltip>
            <TooltipTrigger asChild>
              {/* A disabled button gets no pointer events; the wrapper keeps the tooltip. */}
              <span>
                <Button onClick={runProof} disabled={!canProve} data-action="prove">
                  {solver.status === "loading" || proving ? (
                    <Loader2 className="animate-spin" />
                  ) : (
                    <Play />
                  )}
                  {solver.status === "loading" ? "Loading Z3" : proving ? "Proving" : "Prove"}
                </Button>
              </span>
            </TooltipTrigger>
            <TooltipContent>
              {solver.status === "failed"
                ? solver.message
                : !usable
                  ? "Fix the errors to prove"
                  : "Prove every property with Z3, in this browser"}
            </TooltipContent>
          </Tooltip>
        </header>
        <ResizablePanelGroup orientation="horizontal" className="min-h-0 flex-1">
          <ResizablePanel defaultSize="55%" minSize="25%">
            <Editor
              ref={editor}
              initial={source}
              checked={
                checked && { source: checked.source, diagnostics: checked.result.diagnostics }
              }
              onChange={setSource}
            />
          </ResizablePanel>
          <ResizableHandle withHandle />
          <ResizablePanel defaultSize="45%" minSize="25%">
            <Tabs
              value={tab}
              onValueChange={(value) => setTab(value as Tab)}
              className="flex h-full flex-col gap-0"
            >
              <TabsList variant="line" className="w-full justify-start border-b px-2">
                <TabsTrigger value="problems">
                  Problems
                  <Badge variant="secondary" className="ml-1">
                    {result?.diagnostics.length ?? 0}
                  </Badge>
                </TabsTrigger>
                <TabsTrigger value="proof">Proof</TabsTrigger>
                <TabsTrigger value="simulation">Simulation</TabsTrigger>
              </TabsList>
              <div className="min-h-0 min-w-0 flex-1 overflow-auto p-4">
                <TabsContent value="problems">
                  {result && <ProblemsPanel diagnostics={result.diagnostics} reveal={reveal} />}
                </TabsContent>
                <TabsContent value="proof">
                  {solver.status === "failed" && <ErrorMessage>{solver.message}</ErrorMessage>}
                  {proving && <Empty>Proving…</Empty>}
                  {proofError && <ErrorMessage>{proofError}</ErrorMessage>}
                  {outcomes && <ProofPanel outcomes={outcomes} reveal={reveal} />}
                  {!proving && !outcomes && !proofError && (
                    <Empty>Press Prove to check every property with Z3, in this browser.</Empty>
                  )}
                </TabsContent>
                <TabsContent value="simulation">
                  {result && usable ? (
                    <SimulationPanel
                      checked={result}
                      node={node}
                      setNode={(chosen) => {
                        setSimNode(chosen);
                        setInputs("");
                        setRun(null);
                      }}
                      steps={steps}
                      setSteps={setSteps}
                      inputs={inputs}
                      setInputs={setInputs}
                      generate={generateInputs}
                      run={runSimulation}
                      result={run}
                      error={simError}
                      reveal={reveal}
                    />
                  ) : (
                    <Empty>Fix the errors to simulate.</Empty>
                  )}
                </TabsContent>
              </div>
            </Tabs>
          </ResizablePanel>
        </ResizablePanelGroup>
      </div>
    </TooltipProvider>
  );
}
