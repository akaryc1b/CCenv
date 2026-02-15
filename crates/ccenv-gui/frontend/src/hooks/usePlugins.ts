import { useState, useEffect, useCallback } from "react";
import {
  listPlugins,
  scanPlugins,
  getPluginInfo,
  enablePlugin,
  disablePlugin,
  syncPlugins,
  type PluginRecordDto,
  type PluginInfoDto,
  type ScanResultDto,
  type SyncResultDto,
} from "../lib/commands";
import { extractErrorMessage } from "../lib/utils";

export function usePlugins() {
  const [plugins, setPlugins] = useState<PluginRecordDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const list = await listPlugins();
      setPlugins(list);
    } catch (e: unknown) {
      setError(extractErrorMessage(e));
    } finally {
      setLoading(false);
    }
  }, []);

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

  const enable = async (pluginId: string): Promise<void> => {
    await enablePlugin(pluginId);
    await refresh();
  };

  const disable = async (pluginId: string): Promise<void> => {
    await disablePlugin(pluginId);
    await refresh();
  };

  const sync = async (): Promise<SyncResultDto> => {
    const result = await syncPlugins();
    await refresh();
    return result;
  };

  return { plugins, loading, error, refresh, scan, info, enable, disable, sync };
}
