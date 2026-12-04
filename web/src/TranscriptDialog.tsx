import { Check, Copy, Download, FileCode } from "lucide-react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";

import { CodeView } from "./CodeView";
import { smtlib } from "./smtlibLanguage";

export interface Transcript {
  /** The solver that answered, such as Z3. */
  solver: string;
  /** The nodes that were proved, for the file name. */
  nodes: string[];
  text: string;
}

/**
 * The SMT-LIB that the last proof sent and what the solver answered, in a
 * dialog that fills the window but for a margin, to read and download.
 */
export function TranscriptDialog({ transcript }: { transcript: Transcript | null }) {
  const [copied, setCopied] = useState(false);
  const name = transcript
    ? `${transcript.nodes.join("-") || "proof"}.${transcript.solver.toLowerCase()}.smt2`
    : "";

  function download(text: string) {
    const url = URL.createObjectURL(new Blob([text], { type: "application/smt2" }));
    const link = document.createElement("a");
    link.href = url;
    link.download = name;
    link.click();
    URL.revokeObjectURL(url);
  }

  async function copy(text: string) {
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  }

  return (
    <Dialog>
      <DialogTrigger asChild>
        <Button variant="outline" disabled={!transcript} data-action="transcript">
          <FileCode />
          SMT-LIB
        </Button>
      </DialogTrigger>
      {transcript && (
        <DialogContent className="top-4 right-4 bottom-4 left-4 flex w-auto max-w-none translate-x-0 translate-y-0 flex-col sm:max-w-none">
          <DialogHeader>
            <DialogTitle>SMT-LIB of the last proof</DialogTitle>
            <DialogDescription>
              Every command that the prover sent to {transcript.solver}, with each answer as a
              comment and the time it took. Each solver session is a section of its own; the file
              runs again in a solver.
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-wrap items-center gap-3">
            <span className="text-sm text-muted-foreground">
              {transcript.text.split("\n").length - 1} lines
            </span>
            <span className="flex-1" />
            <Button variant="outline" onClick={() => copy(transcript.text)}>
              {copied ? <Check /> : <Copy />}
              {copied ? "Copied" : "Copy"}
            </Button>
            <Button onClick={() => download(transcript.text)} data-action="download-transcript">
              <Download />
              Download {name}
            </Button>
          </div>
          <CodeView
            text={transcript.text}
            language={smtlib}
            label="SMT-LIB transcript"
            className="min-h-0 flex-1 overflow-hidden rounded-md border [&_.cm-editor]:h-full [&_.cm-scroller]:font-mono [&_.cm-scroller]:text-xs"
          />
        </DialogContent>
      )}
    </Dialog>
  );
}
