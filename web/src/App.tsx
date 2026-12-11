import { BookOpen, ChevronUp, FileCode, Plus, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupAction,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarInset,
  SidebarMenu,
  SidebarMenuAction,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarProvider,
  SidebarRail,
  SidebarTrigger,
} from "@/components/ui/sidebar";
import { TooltipProvider } from "@/components/ui/tooltip";

import { DialectMenu } from "./DialectMenu";
import { dialects as listDialects, loadSolver, loadToolchain, type DialectInfo } from "./engine";
import { examples } from "./examples";
import { loadSessions, newSession, saveSessions, type Session, type Sessions } from "./sessions";
import { useStored } from "./stored";
import { Workspace, type SolverState } from "./Workspace";

const starter = examples.find((example) => example.name === "counter") ?? examples[0];

function initialSessions(): Sessions {
  const stored = loadSessions();
  if (stored) return stored;
  const first = newSession(starter?.name ?? "Untitled", starter?.source ?? "", []);
  return { sessions: [first], active: first.id };
}

export function App() {
  const [ready, setReady] = useState(false);
  const [solver, setSolver] = useState<SolverState>({ status: "loading" });
  const [dialects, setDialects] = useState<DialectInfo[]>([]);
  const [state, setState] = useState<Sessions>(initialSessions);
  const [sidebar, setSidebar] = useStored("sidebar", "open", ["open", "closed"]);

  useEffect(() => {
    loadToolchain().then(() => {
      setDialects(listDialects());
      setReady(true);
    });
    loadSolver().then(
      () => setSolver({ status: "ready" }),
      (error: unknown) => setSolver({ status: "failed", message: String(error) }),
    );
  }, []);

  useEffect(() => saveSessions(state), [state]);

  const active = state.sessions.find((session) => session.id === state.active) ?? state.sessions[0];
  // The other programs, which `include` may name. Typing in the active one
  // leaves them as they are, and so the object too.
  const othersKey = JSON.stringify(
    state.sessions
      .filter((session) => session.id !== active.id)
      .map((session) => [session.name, session.source]),
  );
  const others = useMemo(
    () => Object.fromEntries(JSON.parse(othersKey) as [string, string][]),
    [othersKey],
  );

  function update(id: string, change: Partial<Session>) {
    setState((current) => ({
      ...current,
      sessions: current.sessions.map((session) =>
        session.id === id ? { ...session, ...change } : session,
      ),
    }));
  }

  function add(name: string, source: string) {
    setState((current) => {
      const session = newSession(name, source, current.sessions);
      return { sessions: [...current.sessions, session], active: session.id };
    });
  }

  function remove(id: string) {
    setState((current) => {
      const remaining = current.sessions.filter((session) => session.id !== id);
      // There is always a session to show.
      if (remaining.length === 0) {
        const fresh = newSession("Untitled", "", []);
        return { sessions: [fresh], active: fresh.id };
      }
      // Closing the open session opens the one before it.
      const index = current.sessions.findIndex((session) => session.id === id);
      const next = current.active === id ? remaining[Math.max(0, index - 1)].id : current.active;
      return { sessions: remaining, active: next };
    });
  }

  return (
    <TooltipProvider>
      <SidebarProvider
        open={sidebar === "open"}
        onOpenChange={(open) => setSidebar(open ? "open" : "closed")}
      >
        {/* Collapses to a strip of icons, with the button above or ⌘B. */}
        <Sidebar collapsible="icon">
          <SidebarHeader>
            <span className="truncate px-2 py-1 text-base font-semibold group-data-[collapsible=icon]:hidden">
              Lustre
            </span>
          </SidebarHeader>
          <SidebarContent>
            <SidebarGroup>
              <SidebarGroupLabel>Sessions</SidebarGroupLabel>
              <SidebarGroupAction title="New session" onClick={() => add("Untitled", "")}>
                <Plus />
                <span className="sr-only">New session</span>
              </SidebarGroupAction>
              <SidebarGroupContent>
                <SidebarMenu>
                  {state.sessions.map((session) => (
                    <SidebarMenuItem key={session.id}>
                      <SidebarMenuButton
                        isActive={session.id === active.id}
                        tooltip={session.name}
                        onClick={() => setState((current) => ({ ...current, active: session.id }))}
                      >
                        <FileCode />
                        <span className="truncate">{session.name}</span>
                      </SidebarMenuButton>
                      <SidebarMenuAction
                        showOnHover
                        title={`Close ${session.name}`}
                        onClick={() => remove(session.id)}
                      >
                        <X />
                        <span className="sr-only">Close {session.name}</span>
                      </SidebarMenuAction>
                    </SidebarMenuItem>
                  ))}
                </SidebarMenu>
              </SidebarGroupContent>
            </SidebarGroup>
          </SidebarContent>
          <SidebarFooter>
            <SidebarMenu>
              <SidebarMenuItem>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <SidebarMenuButton data-action="examples" tooltip="Examples">
                      <BookOpen />
                      Examples
                      <ChevronUp className="ml-auto" />
                    </SidebarMenuButton>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent
                    side="top"
                    align="start"
                    className="w-(--radix-dropdown-menu-trigger-width)"
                  >
                    <DropdownMenuLabel>Open in a new session</DropdownMenuLabel>
                    {examples.map((example) => (
                      <DropdownMenuItem
                        key={example.name}
                        onSelect={() => add(example.name, example.source)}
                      >
                        {example.name}
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuContent>
                </DropdownMenu>
              </SidebarMenuItem>
            </SidebarMenu>
          </SidebarFooter>
          <SidebarRail />
        </Sidebar>
        <SidebarInset className="flex h-screen flex-col overflow-hidden">
          <header className="flex items-center gap-2 border-b px-3 py-2">
            <SidebarTrigger />
            <h1 className="truncate text-sm font-medium">{active.name}</h1>
            <span className="flex-1" />
            <DialectMenu
              dialects={dialects}
              dialect={active.dialect}
              features={active.features}
              onChange={(dialect, features) => update(active.id, { dialect, features })}
            />
          </header>
          <Workspace
            key={active.id}
            session={active}
            others={others}
            ready={ready}
            solver={solver}
            onSourceChange={(source) => update(active.id, { source })}
          />
        </SidebarInset>
      </SidebarProvider>
    </TooltipProvider>
  );
}
