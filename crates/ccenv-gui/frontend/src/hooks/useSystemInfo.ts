import { useState, useEffect, useCallback } from "react";
import { getSystemInfo, type SystemInfoDto } from "../lib/commands";
import { extractErrorMessage } from "../lib/utils";

export function useSystemInfo() {
  const [info, setInfo] = useState<SystemInfoDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const result = await getSystemInfo();
      setInfo(result);
    } catch (e: unknown) {
      setError(extractErrorMessage(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);

  return { info, loading, error, refresh };
}
