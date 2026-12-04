import { Maximize, Minus, Plus } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

interface View {
  scale: number;
  x: number;
  y: number;
}

/** A fitted picture is not blown up beyond this. */
const mostFit = 1.5;
const least = 0.05;
const most = 8;

/**
 * A pane that shows its content fitted to the space it has, and lets the user
 * zoom with the wheel or a pinch and pan by dragging. Until the user does, the
 * content stays fitted when the pane changes size.
 */
export function ZoomPane({ children, className }: { children: ReactNode; className?: string }) {
  const pane = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const touched = useRef(false);
  const drag = useRef<{ x: number; y: number; view: View } | null>(null);
  const [view, setView] = useState<View>({ scale: 1, x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);

  // Fitted from the start, and again when the pane or the content changes
  // size, as long as the user has not zoomed or panned.
  useEffect(() => {
    const observer = new ResizeObserver(() => {
      if (touched.current) return;
      const next = fitted(pane.current, content.current);
      if (next) setView(next);
    });
    if (pane.current) observer.observe(pane.current);
    if (content.current) observer.observe(content.current);
    return () => observer.disconnect();
  }, []);

  // The wheel zooms around the pointer. The listener is not passive, so that
  // the page does not scroll as well.
  useEffect(() => {
    const element = pane.current;
    if (!element) return;
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      touched.current = true;
      const box = element.getBoundingClientRect();
      const [px, py] = [event.clientX - box.left, event.clientY - box.top];
      // A pinch on a trackpad arrives as a wheel event with the control key.
      const speed = event.ctrlKey ? 0.01 : 0.0015;
      setView((current) => {
        const scale = clamp(current.scale * Math.exp(-event.deltaY * speed));
        const ratio = scale / current.scale;
        return { scale, x: px - (px - current.x) * ratio, y: py - (py - current.y) * ratio };
      });
    };
    element.addEventListener("wheel", wheel, { passive: false });
    return () => element.removeEventListener("wheel", wheel);
  }, []);

  const zoomBy = (factor: number) => {
    touched.current = true;
    const element = pane.current;
    if (!element) return;
    const [cx, cy] = [element.clientWidth / 2, element.clientHeight / 2];
    setView((current) => {
      const scale = clamp(current.scale * factor);
      const ratio = scale / current.scale;
      return { scale, x: cx - (cx - current.x) * ratio, y: cy - (cy - current.y) * ratio };
    });
  };

  const fit = () => {
    touched.current = false;
    const next = fitted(pane.current, content.current);
    if (next) setView(next);
  };

  return (
    <div
      ref={pane}
      data-testid="zoom-pane"
      className={cn(
        "relative touch-none overflow-hidden select-none",
        dragging ? "cursor-grabbing" : "cursor-grab",
        className,
      )}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { x: event.clientX, y: event.clientY, view };
        setDragging(true);
      }}
      onPointerMove={(event) => {
        const start = drag.current;
        if (!start) return;
        touched.current = true;
        setView({
          ...start.view,
          x: start.view.x + event.clientX - start.x,
          y: start.view.y + event.clientY - start.y,
        });
      }}
      onPointerUp={() => {
        drag.current = null;
        setDragging(false);
      }}
      onPointerCancel={() => {
        drag.current = null;
        setDragging(false);
      }}
      onDoubleClick={fit}
    >
      <div
        ref={content}
        className="absolute top-0 left-0 w-max origin-top-left"
        style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.scale})` }}
      >
        {children}
      </div>
      <div
        className="absolute right-2 bottom-2 flex gap-1 rounded-md border bg-background/90 p-1 shadow-sm"
        onPointerDown={(event) => event.stopPropagation()}
        onDoubleClick={(event) => event.stopPropagation()}
      >
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="zoom out"
          onClick={() => zoomBy(1 / 1.25)}
        >
          <Minus />
        </Button>
        <span className="w-12 self-center text-center text-xs text-muted-foreground tabular-nums">
          {Math.round(view.scale * 100)}%
        </span>
        <Button variant="ghost" size="icon-sm" aria-label="zoom in" onClick={() => zoomBy(1.25)}>
          <Plus />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="fit to the pane"
          data-action="fit-graph"
          onClick={fit}
        >
          <Maximize />
        </Button>
      </div>
    </div>
  );
}

/** The view that shows all of `content` in `pane`, centred. */
function fitted(pane: HTMLElement | null, content: HTMLElement | null): View | null {
  if (!pane || !content) return null;
  const { clientWidth: width, clientHeight: height } = pane;
  const { offsetWidth: natural, offsetHeight: tall } = content;
  if (natural === 0 || tall === 0) return null;
  const padding = 16;
  const scale = Math.min((width - 2 * padding) / natural, (height - 2 * padding) / tall, mostFit);
  return { scale, x: (width - natural * scale) / 2, y: (height - tall * scale) / 2 };
}

function clamp(scale: number): number {
  return Math.min(most, Math.max(least, scale));
}
