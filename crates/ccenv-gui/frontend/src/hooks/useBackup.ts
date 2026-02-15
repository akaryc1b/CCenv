import { useState } from "react";
import {
  backupClaudeDir,
  restoreClaudeDir,
  exportEnvironment,
  importEnvironment,
  type BackupResultDto,
  type RestoreResultDto,
  type ExportResultDto,
  type ImportResultDto,
} from "../lib/commands";
import { extractErrorMessage } from "../lib/utils";

type Operation = "backup" | "restore" | "export" | "import";

export function useBackup() {
  const [loadingOps, setLoadingOps] = useState<Set<Operation>>(new Set());
  const [error, setError] = useState<string | null>(null);

  const setOpLoading = (op: Operation, loading: boolean) => {
    setLoadingOps((prev) => {
      const next = new Set(prev);
      if (loading) next.add(op);
      else next.delete(op);
      return next;
    });
  };

  const backup = async (outputPath: string): Promise<BackupResultDto> => {
    setOpLoading("backup", true);
    setError(null);
    try {
      return await backupClaudeDir(outputPath);
    } catch (e: unknown) {
      const msg = extractErrorMessage(e);
      setError(msg);
      throw e;
    } finally {
      setOpLoading("backup", false);
    }
  };

  const restore = async (archivePath: string): Promise<RestoreResultDto> => {
    setOpLoading("restore", true);
    setError(null);
    try {
      return await restoreClaudeDir(archivePath);
    } catch (e: unknown) {
      const msg = extractErrorMessage(e);
      setError(msg);
      throw e;
    } finally {
      setOpLoading("restore", false);
    }
  };

  const exportEnv = async (envName: string, outputPath: string): Promise<ExportResultDto> => {
    setOpLoading("export", true);
    setError(null);
    try {
      return await exportEnvironment(envName, outputPath);
    } catch (e: unknown) {
      const msg = extractErrorMessage(e);
      setError(msg);
      throw e;
    } finally {
      setOpLoading("export", false);
    }
  };

  const importEnv = async (
    archivePath: string,
    nameOverride?: string
  ): Promise<ImportResultDto> => {
    setOpLoading("import", true);
    setError(null);
    try {
      return await importEnvironment(archivePath, nameOverride);
    } catch (e: unknown) {
      const msg = extractErrorMessage(e);
      setError(msg);
      throw e;
    } finally {
      setOpLoading("import", false);
    }
  };

  return {
    isLoading: (op: Operation) => loadingOps.has(op),
    error,
    backup,
    restore,
    exportEnv,
    importEnv,
  };
}
