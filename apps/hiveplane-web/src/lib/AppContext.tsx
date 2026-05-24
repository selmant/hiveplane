import { createContext, useContext } from "react";

import type { WorkspaceSession } from "./session";

export interface AppContextValue {
  session: WorkspaceSession;
  activePath: string;
  busy: boolean;
  logout: () => Promise<void>;
}

const AppContext = createContext<AppContextValue | null>(null);

export const AppContextProvider = AppContext.Provider;

export function useAppContext(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) {
    throw new Error("useAppContext must be used within AppContextProvider");
  }
  return ctx;
}
