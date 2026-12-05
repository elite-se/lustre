import { ArrowRightFromLine, ArrowRightToLine, MapPin } from "lucide-react";

import { Checkbox } from "@/components/ui/checkbox";
import { cn } from "@/lib/utils";

import type { Trace } from "./engine";
import type { Cell } from "./inputs";

interface Props {
  trace: Trace;
  /** A step to mark, such as the one where a property fails. */
  highlight?: number;
  /**
   * Makes the input columns editable, and reports each change: the step, the
   * index of the column, and its new value.
   */
  onEdit?(step: number, column: number, value: Cell): void;
}

type Role = "input" | "output" | "local";

/** Inputs first, then the internal variables, then the outputs. */
const rank: Record<Role, number> = { input: 0, local: 1, output: 2 };

const roles: Record<Role, { icon: typeof ArrowRightToLine; label: string }> = {
  input: { icon: ArrowRightToLine, label: "input" },
  // Kind 2 marks local variables with a pin.
  local: { icon: MapPin, label: "internal" },
  output: { icon: ArrowRightFromLine, label: "output" },
};

/**
 * A run as a table that reads from top to bottom: one row per step, one
 * column per variable. An icon before each name says whether it is an input,
 * an internal variable or an output. Booleans are checkboxes, values of an
 * enumeration a choice of its values; only inputs can be changed, and only if
 * `onEdit` is given.
 */
export function TraceView({ trace, highlight, onEdit }: Props) {
  // The columns in display order, as indices into the trace, so that edits
  // still name the column of the trace.
  const order = trace.columns
    .map((column, index) => ({ index, rank: rank[column.role] }))
    .toSorted((a, b) => a.rank - b.rank || a.index - b.index)
    .map(({ index }) => index);
  // The first column of each kind of variable gets a border on its left.
  const startsGroup = (position: number) =>
    position > 0 && trace.columns[order[position]].role !== trace.columns[order[position - 1]].role;
  // The table does not scroll on its own: the sheet around it does, and the
  // header stays at its top edge, over the sheet's padding (`p-4`). The
  // border grows with a table wider than the sheet.
  return (
    <div className="my-2 w-max min-w-full rounded-md border" role="region" aria-label="trace">
      <table className="w-full border-collapse text-xs tabular-nums">
        <thead className="sticky -top-4 z-10 bg-background shadow-[0_1px_0_var(--border)]">
          <tr>
            <th className="w-px border-r px-2 py-1.5 text-right font-medium whitespace-nowrap text-muted-foreground">
              step
            </th>
            {order.map((index, position) => {
              const column = trace.columns[index];
              const { icon: Icon, label } = roles[column.role];
              return (
                <th
                  key={column.name}
                  data-role={column.role}
                  title={`${label}, ${column.type}`}
                  className={cn(
                    "w-px px-3 py-1.5 text-center font-medium whitespace-nowrap",
                    startsGroup(position) && "border-l",
                  )}
                >
                  <span className="inline-flex items-center gap-1">
                    <Icon aria-label={label} className="size-3.5 text-muted-foreground" />
                    {column.name}
                  </span>
                </th>
              );
            })}
            {/* Takes the width that the columns do not need. */}
            <th aria-hidden />
          </tr>
        </thead>
        <tbody>
          {trace.steps.map((values, step) => (
            <tr
              key={step}
              data-step={step}
              className={cn(
                "border-t",
                step === highlight &&
                  "bg-destructive/10 outline-2 -outline-offset-2 outline-destructive",
              )}
            >
              <th
                scope="row"
                className={cn(
                  "w-px border-r px-2 text-right font-medium whitespace-nowrap text-muted-foreground",
                  step === highlight && "text-destructive",
                )}
              >
                {step}
              </th>
              {order.map((column, position) => {
                const value = values[column];
                const { name, role, shape } = trace.columns[column];
                const editable = onEdit !== undefined && role === "input";
                return (
                  <td
                    key={column}
                    data-value={value === null ? "nil" : String(value)}
                    className={cn(
                      "h-7 w-px px-3 text-center whitespace-nowrap",
                      startsGroup(position) && "border-l",
                    )}
                  >
                    <Value
                      value={value}
                      variants={shape.kind === "enum" ? shape.variants : undefined}
                      label={`${name} in step ${step}`}
                      onChange={editable ? (changed) => onEdit(step, column, changed) : undefined}
                    />
                  </td>
                );
              })}
              <td aria-hidden />
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Shared by the cells that show a value as text. */
const field =
  "h-6 rounded border border-input bg-transparent px-1 text-center text-xs tabular-nums outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/50 disabled:cursor-default disabled:border-transparent disabled:bg-muted disabled:opacity-100";

function Value({
  value,
  variants,
  label,
  onChange,
}: {
  value: boolean | string | null;
  /** The values of an enumeration, to choose from. */
  variants?: string[];
  label: string;
  /** Without it, the value is shown but cannot be changed. */
  onChange?(value: Cell): void;
}) {
  if (value === null) {
    return (
      <span className="text-muted-foreground" title="no value">
        –
      </span>
    );
  }
  if (typeof value === "boolean") {
    return (
      <Checkbox
        aria-label={label}
        checked={value}
        disabled={!onChange}
        onCheckedChange={onChange ? (checked) => onChange(checked === true) : undefined}
        className="mx-auto disabled:cursor-default disabled:border-transparent disabled:bg-muted disabled:opacity-100 data-checked:disabled:bg-muted-foreground data-checked:disabled:text-background"
      />
    );
  }
  if (variants) {
    return (
      <select
        aria-label={label}
        value={value}
        disabled={!onChange}
        translate="no"
        onChange={onChange ? (event) => onChange(event.target.value) : undefined}
        className={cn(field, "disabled:appearance-none")}
      >
        {variants.map((variant) => (
          <option key={variant} value={variant}>
            {variant}
          </option>
        ))}
      </select>
    );
  }
  return (
    <input
      aria-label={label}
      value={value}
      disabled={!onChange}
      readOnly={!onChange}
      inputMode="decimal"
      spellCheck={false}
      autoComplete="off"
      translate="no"
      data-gramm="false"
      data-enable-grammarly="false"
      data-lt-active="false"
      onChange={onChange ? (event) => onChange(event.target.value) : undefined}
      className={cn(field, "w-16")}
      // An array, `[1, 2, 3]`, gets the room its text needs.
      style={value.startsWith("[") ? { width: `${value.length + 2}ch` } : undefined}
    />
  );
}
