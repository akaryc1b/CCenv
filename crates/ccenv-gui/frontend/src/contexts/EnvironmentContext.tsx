import { createContext, useContext, ReactNode } from "react";
import { useEnvironments } from "../hooks/useEnvironments";
import type { EnvironmentDto, SwitchResultDto } from "../lib/commands";

interface EnvironmentContextType {
  environments: EnvironmentDto[];
  current: EnvironmentDto | null;
  loading: boolean;
  error: string | null;
  refresh: () => Promise<void>;
  create: (name: string, from?: string, empty?: boolean, description?: string) => Promise<EnvironmentDto>;
  switchTo: (name: string) => Promise<SwitchResultDto>;
  remove: (name: string) => Promise<void>;
  rename: (oldName: string, newName: string) => Promise<void>;
  snapshot: () => Promise<EnvironmentDto>;
  init: () => Promise<EnvironmentDto>;
}

const EnvironmentContext = createContext<EnvironmentContextType | null>(null);

export function EnvironmentProvider({ children }: { children: ReactNode }) {
  const envState = useEnvironments();
  return (
    <EnvironmentContext.Provider value={envState}>
      {children}
    </EnvironmentContext.Provider>
  );
}

export function useEnvironmentContext(): EnvironmentContextType {
  const ctx = useContext(EnvironmentContext);
  if (!ctx) {
    throw new Error("useEnvironmentContext must be used within an EnvironmentProvider");
  }
  return ctx;
}
