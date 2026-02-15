import { useState, useCallback } from "react";
import { runDoctor, type DoctorReportDto } from "../lib/commands";
import { extractErrorMessage } from "../lib/utils";

export function useDoctor() {
  const [report, setReport] = useState<DoctorReportDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const check = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const result = await runDoctor();
      setReport(result);
    } catch (e: unknown) {
      setError(extractErrorMessage(e));
    } finally {
      setLoading(false);
    }
  }, []);

  return { report, loading, error, check };
}
