import { useState, useEffect, useCallback } from "react";
import {
  listMcpServers,
  toggleMcpServer,
  type McpServerDto,
} from "../lib/commands";
import { extractErrorMessage } from "../lib/utils";

export function useMcpServers(envName: string) {
  const [servers, setServers] = useState<McpServerDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const list = await listMcpServers(envName);
      setServers(list);
    } catch (e: unknown) {
      setError(extractErrorMessage(e));
    } finally {
      setLoading(false);
    }
  }, [envName]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  const toggle = useCallback(
    async (serverName: string, enabled: boolean) => {
      await toggleMcpServer(envName, serverName, enabled);
      await refresh();
    },
    [envName, refresh]
  );

  return { servers, loading, error, refresh, toggle };
}
