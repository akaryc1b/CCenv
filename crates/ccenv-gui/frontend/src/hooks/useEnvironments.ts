import { useState, useEffect, useCallback } from "react";
import {
  listEnvironments,
  getCurrentEnvironment,
  createEnvironment,
  switchEnvironment,
  deleteEnvironment,
  renameEnvironment,
  snapshotEnvironment,
  initCcenv,
  type EnvironmentDto,
  type SwitchResultDto,
} from "../lib/commands";
import { extractErrorMessage } from "../lib/utils";

export function useEnvironments() {
  const [environments, setEnvironments] = useState<EnvironmentDto[]>([]);
  const [current, setCurrent] = useState<EnvironmentDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const [envs, cur] = await Promise.all([
        listEnvironments(),
        getCurrentEnvironment().catch(() => null),
      ]);
      setEnvironments(envs);
      setCurrent(cur);
    } catch (e: unknown) {
      setError(extractErrorMessage(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);

  const create = async (
    name: string,
    from?: string,
    empty?: boolean,
    description?: string
  ): Promise<EnvironmentDto> => {
    const env = await createEnvironment(name, from, empty, description);
    await refresh();
    return env;
  };

  const switchTo = async (name: string): Promise<SwitchResultDto> => {
    const result = await switchEnvironment(name);
    await refresh();
    return result;
  };

  const remove = async (name: string): Promise<void> => {
    await deleteEnvironment(name);
    await refresh();
  };

  const rename = async (oldName: string, newName: string): Promise<void> => {
    await renameEnvironment(oldName, newName);
    await refresh();
  };

  const snapshot = async (): Promise<EnvironmentDto> => {
    const env = await snapshotEnvironment();
    await refresh();
    return env;
  };

  const init = async (): Promise<EnvironmentDto> => {
    const env = await initCcenv();
    await refresh();
    return env;
  };

  return {
    environments,
    current,
    loading,
    error,
    refresh,
    create,
    switchTo,
    remove,
    rename,
    snapshot,
    init,
  };
}
