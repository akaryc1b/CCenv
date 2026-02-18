import { useState, useEffect, useCallback } from "react";
import {
  listPlugins,
  listPluginsForEnv,
  scanPlugins,
  getPluginInfo,
  enablePlugin,
  disablePlugin,
  setPluginStatusForEnv,
  syncPlugins,
  copyPluginsToEnv,
  type PluginRecordDto,
  type PluginInfoDto,
  type ScanResultDto,
  type SyncResultDto,
  type CopyPluginsResultDto,
} from "../lib/commands";
import { extractErrorMessage } from "../lib/utils";
import { useEnvironmentContext } from "../contexts/EnvironmentContext";

export function usePlugins(selectedEnvName?: string) {
  const [plugins, setPlugins] = useState<PluginRecordDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const { current } = useEnvironmentContext();

  const isActiveEnv = !selectedEnvName || selectedEnvName === current?.name;

  const refresh = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const list = selectedEnvName
        ? await listPluginsForEnv(selectedEnvName)
        : await listPlugins();
      setPlugins(list);
    } catch (e: unknown) {
      setError(extractErrorMessage(e));
    } finally {
      setLoading(false);
    }
  }, [selectedEnvName]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  const scan = async (): Promise<ScanResultDto> => {
    const result = await scanPlugins();
    await refresh();
    return result;
  };

  const info = async (pluginId: string): Promise<PluginInfoDto> => {
    return getPluginInfo(pluginId);
  };

  // Toggle for active env: use existing enable/disable commands
  // Toggle for non-active env: use setPluginStatusForEnv
  const enable = async (pluginId: string): Promise<void> => {
    if (isActiveEnv) {
      await enablePlugin(pluginId);
    } else {
      await setPluginStatusForEnv(selectedEnvName!, pluginId, "enabled");
    }
    await refresh();
  };

  const disable = async (pluginId: string): Promise<void> => {
    if (isActiveEnv) {
      await disablePlugin(pluginId);
    } else {
      await setPluginStatusForEnv(selectedEnvName!, pluginId, "disabled");
    }
    await refresh();
  };

  const sync = async (): Promise<SyncResultDto> => {
    const result = await syncPlugins();
    await refresh();
    return result;
  };

  const copyTo = async (
    toEnv: string,
    pluginIds: string[],
    overwrite: boolean
  ): Promise<CopyPluginsResultDto> => {
    const fromEnv = selectedEnvName ?? current?.name ?? "";
    return copyPluginsToEnv(fromEnv, toEnv, pluginIds, overwrite);
  };

  return {
    plugins,
    loading,
    error,
    refresh,
    scan,
    info,
    enable,
    disable,
    sync,
    isActiveEnv,
    copyTo,
  };
}
