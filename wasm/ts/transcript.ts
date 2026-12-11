/**
 * A transcript of what a proof sent to a solver and what the solver answered,
 * as an SMT-LIB file.
 */
import type { OpenSession, SessionRole, SolverSession } from "./index.ts";

/** Sessions that keep a transcript, and the transcript so far. */
export interface Recording {
  open: OpenSession;
  /** The transcript as an SMT-LIB file. */
  text(): string;
}

interface Section {
  node: string;
  role: SessionRole;
  lines: string[];
}

/** What each kind of session does, as the transcript's sections say it. */
const sectionTitles: Record<SessionRole, string> = {
  base: "base case",
  step: "inductive step",
  invariant: "invariants",
  graph: "state graph",
  guards: "guards of the state graph",
};

/**
 * Wraps `open` so that every session writes down the commands sent, the
 * solver's answers and the time each took, and what each check asks.
 *
 * In the file, a command stands as sent and each answer other than `success`
 * follows as a comment. Each session is a section of its own, after a
 * `(reset)`, so z3 can run the file again.
 */
export function recordSessions(open: OpenSession, solver: string): Recording {
  const sections: Section[] = [];
  return {
    open(node, role) {
      const section: Section = { node, role, lines: [] };
      sections.push(section);
      const session = open(node, role);
      const recorded: SolverSession = {
        async exchange(command) {
          const started = performance.now();
          const reply = await session.exchange(command);
          const took = performance.now() - started;
          // The session protocol needs it; a solver run on the file would print
          // `success` after every command.
          if (command === "(set-option :print-success true)") {
            section.lines.push(`; ${command}`);
          } else {
            section.lines.push(command);
          }
          if (reply.trim() !== "success") {
            const time = took >= 1 ? ` (${Math.round(took)} ms)` : "";
            const answer = reply.trim().split("\n");
            section.lines.push(
              `; ${answer[0]}${time}`,
              ...answer.slice(1).map((line) => `; ${line}`),
            );
          }
          return reply;
        },
        close: () => session.close(),
        note(text) {
          section.lines.push("", `; ${text}`);
          session.note?.(text);
        },
      };
      return recorded;
    },
    text() {
      const header = [
        `; What the prover sent to ${solver}, and what ${solver} answered, written by lustre.`,
        ";",
        "; Each command stands as it was sent; an answer other than `success` follows",
        "; it as a comment, with the time it took. Each solver session is a section of",
        "; its own, after a (reset), so the file runs again in a solver.",
      ];
      const body = sections.flatMap((section, index) => [
        "",
        `; ---- node \`${section.node}\`, ${sectionTitles[section.role]}`,
        "",
        ...(index > 0 ? ["(reset)"] : []),
        ...section.lines,
      ]);
      return [...header, ...body, ""].join("\n");
    },
  };
}
