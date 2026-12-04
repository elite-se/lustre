import { useState } from "react";

/**
 * State that the browser keeps between visits, such as which tab is open.
 * Without storage (a private window, blocked site data) it lasts for the page.
 */
export function useStored<T extends string>(
  key: string,
  initial: T,
  allowed: readonly T[],
): [T, (value: T) => void] {
  const [value, setValue] = useState<T>(() => {
    try {
      const stored = localStorage.getItem(`lustre.${key}`);
      return allowed.find((candidate) => candidate === stored) ?? initial;
    } catch {
      return initial;
    }
  });
  const store = (next: T) => {
    setValue(next);
    try {
      localStorage.setItem(`lustre.${key}`, next);
    } catch {
      // Kept for this page only.
    }
  };
  return [value, store];
}
