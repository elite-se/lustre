import dagre from "@dagrejs/dagre";
import { useId, useMemo, useState } from "react";

import { cn } from "@/lib/utils";

import type { GraphState, StateGraph, Transition } from "./engine";

/** A flat machine or one part of a nested one. */
interface Machine {
  states: GraphState[];
  transitions: Transition[];
}

interface Layout {
  boxes: Box[];
  arrows: Arrow[];
  width: number;
  height: number;
}

// The text is monospaced, so its width follows from its length.
const charWidth = 6.6;
const lineHeight = 15;
const start = "start";
/** The height of a loop above its state, and the distance between its ends. */
const loopHeight = 22;
const loopReach = 28;

interface Box {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  title: string;
  lines: string[];
}

interface Arrow {
  key: string;
  from: string;
  to: string;
  path: string;
  label: { x: number; y: number; lines: string[]; width: number } | null;
}

/**
 * A state machine as UML draws one: a dot for the start, a rounded box per
 * state with what it remembers, and an arrow per transition with its guard.
 * Pointing at a state brings out its transitions.
 */
export function StateDiagram({ graph }: { graph: StateGraph }) {
  const layout = useMemo(() => layMachine(graph), [graph]);
  const marker = useMarkerId();
  return (
    <svg
      role="img"
      aria-label={`state machine of ${graph.node}`}
      viewBox={`0 0 ${layout.width} ${layout.height}`}
      width={layout.width}
      height={layout.height}
      className="text-foreground"
    >
      <ArrowHead id={marker} />
      <MachineShapes layout={layout} marker={marker} />
    </svg>
  );
}

const header = 26;
const padding = 12;

interface Composite {
  width: number;
  height: number;
  render(x: number, y: number): React.ReactNode;
}

/**
 * A nested state machine as UML draws one: each part of the run is a
 * composite state, its own machine in the first region and each call it makes
 * in a region below, separated by dashed lines. Regions run at the same time.
 */
export function NestedDiagram({ graph }: { graph: StateGraph }) {
  const marker = useMarkerId();
  const composite = useMemo(() => {
    const layouts = graph.parts.map((part) => (part.states.length > 0 ? layMachine(part) : null));
    const build = (index: number): Composite => {
      const part = graph.parts[index];
      const calls = graph.parts
        .map((candidate, at) => [candidate, at] as const)
        .filter(([candidate]) => candidate.caller === index)
        .map(([, at]) => build(at));
      const own = layouts[index];
      const note = own ? null : calls.length === 0 ? "remembers nothing" : null;
      const regions: {
        width: number;
        height: number;
        render(x: number, y: number): React.ReactNode;
      }[] = [];
      if (own) {
        regions.push({
          width: own.width,
          height: own.height,
          render: (x, y) => (
            <g transform={`translate(${x},${y})`}>
              <MachineShapes layout={own} marker={marker} />
            </g>
          ),
        });
      } else if (note) {
        regions.push({
          width: note.length * charWidth + 8,
          height: 24,
          render: (x, y) => (
            <text x={x + 4} y={y + 16} className="fill-muted-foreground text-[11px]">
              {note}
            </text>
          ),
        });
      }
      regions.push(...calls);
      const title = part.caller === null ? part.node : `${part.name} : ${part.node}`;
      const width =
        Math.max(title.length * 7 + 24, ...regions.map((region) => region.width)) + 2 * padding;
      const height =
        header +
        regions.reduce((sum, region) => sum + region.height, 0) +
        padding * (regions.length + 1);
      return {
        width,
        height,
        render: (x, y) => {
          let top = y + header + padding;
          return (
            <g key={`${x},${y}`} data-part={part.name || part.node}>
              <rect
                x={x}
                y={y}
                width={width}
                height={height}
                rx={12}
                className="fill-none stroke-foreground/50"
              />
              <text x={x + padding} y={y + 17} className="fill-foreground text-[12px] font-medium">
                {title}
              </text>
              <line
                x1={x}
                x2={x + width}
                y1={y + header}
                y2={y + header}
                className="stroke-foreground/30"
              />
              {regions.map((region, at) => {
                const place = top;
                top += region.height + padding;
                return (
                  <g key={at}>
                    {at > 0 && (
                      <line
                        x1={x}
                        x2={x + width}
                        y1={place - padding / 2}
                        y2={place - padding / 2}
                        strokeDasharray="5 4"
                        className="stroke-foreground/40"
                      />
                    )}
                    {region.render(x + padding, place)}
                  </g>
                );
              })}
            </g>
          );
        },
      };
    };
    return build(0);
  }, [graph, marker]);

  return (
    <svg
      role="img"
      aria-label={`nested state machine of ${graph.node}`}
      viewBox={`0 0 ${composite.width + 2} ${composite.height + 2}`}
      width={composite.width + 2}
      height={composite.height + 2}
      className="text-foreground"
    >
      <ArrowHead id={marker} />
      {composite.render(1, 1)}
    </svg>
  );
}

/** An id for the arrow head, usable in `url(#...)`. */
function useMarkerId(): string {
  return `arrow-${useId().replace(/[^a-zA-Z0-9-]/g, "")}`;
}

function ArrowHead({ id }: { id: string }) {
  return (
    <defs>
      <marker
        id={id}
        viewBox="0 0 10 10"
        refX="9"
        refY="5"
        markerWidth="7"
        markerHeight="7"
        orient="auto-start-reverse"
      >
        <path d="M0,0 L10,5 L0,10 z" className="fill-muted-foreground" />
      </marker>
    </defs>
  );
}

/** The states and transitions of one machine, laid out. */
function MachineShapes({ layout, marker }: { layout: Layout; marker: string }) {
  const [hovered, setHovered] = useState<string | null>(null);
  const touches = (arrow: Arrow) =>
    hovered !== null && (arrow.from === hovered || arrow.to === hovered);

  return (
    <>
      {layout.arrows.map((arrow) => (
        <g key={arrow.key} data-transition={`${arrow.from}->${arrow.to}`}>
          <path
            d={arrow.path}
            fill="none"
            markerEnd={`url(#${marker})`}
            className={cn(
              "stroke-muted-foreground transition-opacity",
              touches(arrow) && "stroke-foreground",
              hovered !== null && !touches(arrow) && "opacity-25",
            )}
            strokeWidth={touches(arrow) ? 1.6 : 1}
          />
          {arrow.label && (
            <g className={cn(hovered !== null && !touches(arrow) && "opacity-25")}>
              <rect
                x={arrow.label.x - arrow.label.width / 2}
                y={arrow.label.y - (arrow.label.lines.length * lineHeight) / 2}
                width={arrow.label.width}
                height={arrow.label.lines.length * lineHeight}
                rx={3}
                className="fill-background"
              />
              {arrow.label.lines.map((line, index) => (
                <text
                  key={index}
                  x={arrow.label!.x}
                  y={
                    arrow.label!.y + (index - (arrow.label!.lines.length - 1) / 2) * lineHeight + 4
                  }
                  textAnchor="middle"
                  className="fill-muted-foreground font-mono text-[11px]"
                >
                  {line}
                </text>
              ))}
            </g>
          )}
        </g>
      ))}
      {layout.boxes.map((box) =>
        box.id === start ? (
          <circle
            key={box.id}
            cx={box.x}
            cy={box.y}
            r={7}
            className="fill-foreground"
            aria-label="start"
          />
        ) : (
          <g
            key={box.id}
            data-state={box.id}
            onPointerEnter={() => setHovered(box.id)}
            onPointerLeave={() => setHovered(null)}
          >
            <rect
              x={box.x - box.width / 2}
              y={box.y - box.height / 2}
              width={box.width}
              height={box.height}
              rx={10}
              className={cn(
                "fill-card stroke-foreground/50",
                hovered === box.id && "stroke-foreground",
              )}
              strokeWidth={hovered === box.id ? 1.6 : 1}
            />
            <text
              x={box.x}
              y={box.y - box.height / 2 + 15}
              textAnchor="middle"
              className="fill-foreground text-[11px] font-medium"
            >
              {box.title}
            </text>
            {box.lines.length > 0 && (
              <line
                x1={box.x - box.width / 2}
                x2={box.x + box.width / 2}
                y1={box.y - box.height / 2 + 21}
                y2={box.y - box.height / 2 + 21}
                className="stroke-foreground/30"
              />
            )}
            {box.lines.map((line, index) => (
              <text
                key={index}
                x={box.x - box.width / 2 + 10}
                y={box.y - box.height / 2 + 36 + index * lineHeight}
                className="fill-foreground font-mono text-[11px]"
              >
                {line}
              </text>
            ))}
          </g>
        ),
      )}
    </>
  );
}

function layMachine(graph: Machine): Layout {
  const g = new dagre.graphlib.Graph();
  g.setGraph({ rankdir: "LR", nodesep: 24, ranksep: 56, edgesep: 14, marginx: 12, marginy: 12 });
  g.setDefaultEdgeLabel(() => ({}));

  const boxes = new Map<string, Box>();
  boxes.set(start, { id: start, x: 0, y: 0, width: 14, height: 14, title: "", lines: [] });
  graph.states.forEach((state, index) => {
    const title = `S${index + 1}`;
    const lines = state.remembered.map(({ name, value }) => `${name} = ${value}`);
    const widest = Math.max(title.length, ...lines.map((line) => line.length));
    boxes.set(title, {
      id: title,
      x: 0,
      y: 0,
      width: Math.max(56, widest * charWidth + 20),
      height: lines.length === 0 ? 28 : 28 + lines.length * lineHeight,
      title,
      lines,
    });
  });
  const id = (state: number | null) => (state === null ? start : `S${state + 1}`);

  // dagre draws a transition from a state to itself poorly, so it is drawn
  // here: an arc above the state, with its label above the arc. The layout
  // keeps that room free.
  const loops = new Map<string, string[]>();
  for (const transition of graph.transitions) {
    if (transition.from !== null && transition.from === transition.to) {
      loops.set(id(transition.from), wrap(transition.guard));
    }
  }
  for (const box of boxes.values()) {
    const loop = loops.get(box.id);
    g.setNode(box.id, {
      width: loop ? Math.max(box.width, labelWidth(loop), 2 * loopReach + 16) : box.width,
      height: box.height + (loop ? loopRoom(loop) : 0),
    });
  }

  graph.transitions.forEach((transition) => {
    if (transition.from !== null && transition.from === transition.to) return;
    const lines = wrap(transition.guard);
    const width = Math.max(0, ...lines.map((line) => line.length)) * charWidth + 8;
    g.setEdge(id(transition.from), id(transition.to), {
      width: lines.length > 0 ? width : 0,
      height: lines.length * lineHeight,
      labelpos: "c",
    });
  });

  dagre.layout(g);

  for (const box of boxes.values()) {
    const placed = g.node(box.id);
    const loop = loops.get(box.id);
    box.x = placed.x ?? 0;
    // The state sits at the bottom of its room, under its loop.
    box.y = (placed.y ?? 0) + (loop ? loopRoom(loop) / 2 : 0);
  }
  const arrows: Arrow[] = graph.transitions.map((transition) => {
    const from = id(transition.from);
    const to = id(transition.to);
    const lines = wrap(transition.guard);
    if (from === to) {
      const box = boxes.get(from)!;
      const top = box.y - box.height / 2;
      const [left, right] = [box.x - loopReach / 2, box.x + loopReach / 2];
      return {
        key: `${from}->${to}`,
        from,
        to,
        path: `M${left},${top} C${left - loopReach / 2},${top - loopHeight * 1.3} ${right + loopReach / 2},${top - loopHeight * 1.3} ${right},${top}`,
        label:
          lines.length > 0
            ? {
                x: box.x,
                y: top - loopHeight - 2 - (lines.length * lineHeight) / 2,
                lines,
                width: labelWidth(lines),
              }
            : null,
      };
    }
    const edge = g.edge(from, to);
    // dagre ends an edge at the room of a state with a loop; it should end at
    // the state itself.
    const points = [...(edge.points ?? [])];
    if (points.length >= 2) {
      if (loops.has(to)) points[points.length - 1] = toward(boxes.get(to)!, points.at(-2)!);
      if (loops.has(from)) points[0] = toward(boxes.get(from)!, points[1]);
    }
    return {
      key: `${from}->${to}`,
      from,
      to,
      path: basis(points),
      label:
        lines.length > 0 && edge.x !== undefined && edge.y !== undefined
          ? {
              x: edge.x,
              y: edge.y,
              lines,
              width: Math.max(...lines.map((line) => line.length)) * charWidth + 8,
            }
          : null,
    };
  });
  const size = g.graph();
  return {
    boxes: [...boxes.values()],
    arrows,
    width: Math.ceil(size.width ?? 0),
    height: Math.ceil(size.height ?? 0),
  };
}

/** Where the line from the middle of `box` toward `point` leaves the box. */
function toward(box: Box, point: { x: number; y: number }): { x: number; y: number } {
  const [dx, dy] = [point.x - box.x, point.y - box.y];
  if (dx === 0 && dy === 0) return point;
  const [halfWidth, halfHeight] = [box.width / 2, box.height / 2];
  // Through the top or bottom side, or else through the left or right.
  if (Math.abs(dy) * halfWidth > Math.abs(dx) * halfHeight) {
    const y = dy < 0 ? -halfHeight : halfHeight;
    return { x: box.x + (y * dx) / dy, y: box.y + y };
  }
  const x = dx < 0 ? -halfWidth : halfWidth;
  return { x: box.x + x, y: box.y + (x * dy) / dx };
}

function labelWidth(lines: string[]): number {
  return Math.max(0, ...lines.map((line) => line.length)) * charWidth + 8;
}

/** The room above a state that its loop and the loop's label take. */
function loopRoom(lines: string[]): number {
  return loopHeight + 4 + lines.length * lineHeight;
}

/** A long guard on several lines, broken before `or` and then before `and`. */
function wrap(guard: string): string[] {
  if (!guard) return [];
  const most = 34;
  const lines: string[] = [];
  for (const part of guard.split(/ (?=or )/)) {
    let line = "";
    for (const piece of part.split(/ (?=and )/)) {
      if (line && line.length + piece.length + 1 > most) {
        lines.push(line);
        line = piece;
      } else {
        line = line ? `${line} ${piece}` : piece;
      }
    }
    lines.push(line);
  }
  return lines;
}

/** A smooth line through the points, as d3's basis curve draws it. */
function basis(points: { x: number; y: number }[]): string {
  if (points.length === 0) return "";
  const [first, ...rest] = points;
  let path = `M${first.x},${first.y}`;
  if (rest.length === 0) return path;
  let [x0, y0, x1, y1] = [first.x, first.y, first.x, first.y];
  const bezier = (x: number, y: number) => {
    path += `C${(2 * x0 + x1) / 3},${(2 * y0 + y1) / 3} ${(x0 + 2 * x1) / 3},${(y0 + 2 * y1) / 3} ${(x0 + 4 * x1 + x) / 6},${(y0 + 4 * y1 + y) / 6}`;
  };
  rest.forEach((point, index) => {
    if (index === 1) path += `L${(5 * x0 + x1) / 6},${(5 * y0 + y1) / 6}`;
    if (index >= 1) bezier(point.x, point.y);
    [x0, y0, x1, y1] = [x1, y1, point.x, point.y];
  });
  if (rest.length >= 2) bezier(x1, y1);
  path += `L${x1},${y1}`;
  return path;
}
