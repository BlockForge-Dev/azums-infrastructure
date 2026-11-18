import { useEffect, useState } from "react";
export function useTheme() {
  const [dark, setDark] = useState(false);
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    return () => document.documentElement.classList.remove("dark");
  }, [dark]);
  return { dark, toggleTheme: () => setDark((value) => !value) };
}
