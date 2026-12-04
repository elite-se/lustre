/**
 * Sessions: the programs open in the app, each with its dialect settings.
 * They are kept in this browser's local storage, so they survive a reload.
 */

export interface Session {
  id: string;
  name: string;
  source: string;
  dialect: string;
  /** Feature flags that differ from the dialect's defaults are listed here. */
  features: Record<string, boolean>;
}

export interface Sessions {
  sessions: Session[];
  active: string;
}

const KEY = "lustre.sessions";

export function newSession(name: string, source: string, taken: Session[]): Session {
  return {
    id: crypto.randomUUID(),
    name: uniqueName(name, taken),
    source,
    dialect: "kind2",
    features: {},
  };
}

/** `name`, or `name 2`, `name 3`, ... if a session already has it. */
export function uniqueName(name: string, taken: Session[]): string {
  const names = new Set(taken.map((session) => session.name));
  if (!names.has(name)) return name;
  for (let suffix = 2; ; suffix++) {
    if (!names.has(`${name} ${suffix}`)) return `${name} ${suffix}`;
  }
}

/** The stored sessions, or `undefined` if there are none or they cannot be read. */
export function loadSessions(): Sessions | undefined {
  try {
    const stored = JSON.parse(localStorage.getItem(KEY) ?? "null") as Sessions | null;
    if (stored && Array.isArray(stored.sessions) && stored.sessions.length > 0) {
      const active = stored.sessions.some((session) => session.id === stored.active)
        ? stored.active
        : stored.sessions[0].id;
      return { sessions: stored.sessions, active };
    }
  } catch {
    // Storage can be unavailable, for example in a private window.
  }
  return undefined;
}

export function saveSessions(state: Sessions): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(state));
  } catch {
    // Not saving is better than not working.
  }
}
