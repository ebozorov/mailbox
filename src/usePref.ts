import { useEffect, useState } from "react";

/** Ko'rinish sozlamasi: ilova qayta ochilganda ham saqlanib qoladi */
export function usePref<T extends string>(name: string, options: readonly T[], initial: T) {
  const key = `mailbox:${name}`;
  const [value, setValue] = useState<T>(() => {
    try {
      return options.find((o) => o === localStorage.getItem(key)) ?? initial;
    } catch {
      return initial;
    }
  });
  useEffect(() => {
    try { localStorage.setItem(key, value); } catch { /* shu seansda ishlaydi */ }
  }, [key, value]);
  return [value, setValue] as const;
}
