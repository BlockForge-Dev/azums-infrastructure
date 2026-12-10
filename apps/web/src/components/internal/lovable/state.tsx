import { createContext, useContext } from "react";
import type { SectionId } from "./catalog";
export interface CCState {
  env: string;
  range: "24h" | "7d" | "30d" | "90d";
  setRange: (value: CCState["range"]) => void;
  network: "all" | "solana" | "base";
  setNetwork: (value: CCState["network"]) => void;
  orgId: string | null;
  openOrg: (id: string | null) => void;
  section: SectionId;
  canRestrict?: boolean;
  reauthenticate?: () => void;
}
export const CCContext = createContext<CCState | null>(null);
export function useCC() {
  const value = useContext(CCContext);
  if (!value) throw Error("Admin context required");
  return value;
}
