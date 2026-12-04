import { cn } from "@/lib/utils";

import type { Trace } from "./engine";
import { signals } from "./inputs";

interface Props {
  trace: Trace;
  /** A step to mark, such as the one where a property fails. */
  highlight?: number;
}

/**
 * A run as a waveform: one row per variable, one column per step. Booleans are
 * drawn as high or low, numbers are written out. Inputs come first, in italics;
 * local variables are dimmed.
 */
export function TraceView({ trace, highlight }: Props) {
  const rows = signals(trace);
  return (
    <div className="my-2 overflow-x-auto" role="region" aria-label="trace" tabIndex={0}>
      <table className="border-collapse text-xs tabular-nums">
        <thead>
          <tr>
            <th className="sticky left-0 bg-background px-2 text-right font-medium text-muted-foreground">
              step
            </th>
            {trace.steps.map((_, step) => (
              <th
                key={step}
                className={cn(
                  "min-w-8 px-1 text-center font-medium text-muted-foreground",
                  step === highlight && "rounded-t bg-destructive/15 text-destructive",
                )}
              >
                {step}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((signal) => (
            <tr key={signal.name} data-role={signal.role}>
              <th
                scope="row"
                title={`${signal.role}, ${signal.type}`}
                className={cn(
                  "sticky left-0 bg-background px-2 text-right font-medium",
                  signal.role === "input" && "italic",
                  signal.role === "local" && "font-normal text-muted-foreground",
                )}
              >
                {signal.name}
              </th>
              {signal.values.map((value, step) => (
                <td
                  key={step}
                  title={value === null ? "no value" : String(value)}
                  data-value={value === null ? "nil" : String(value)}
                  className={cn(
                    "h-6 min-w-8 border-l border-border px-1 text-center",
                    value === true && "bg-primary",
                    value === false && "bg-muted",
                    value === null && "text-muted-foreground",
                    step === highlight && "outline outline-2 -outline-offset-2 outline-destructive",
                  )}
                >
                  {typeof value === "string" ? value : value === null ? "–" : ""}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
