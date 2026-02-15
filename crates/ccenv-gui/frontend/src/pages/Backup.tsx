import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useBackup } from "../hooks/useBackup";
import { useToast } from "../components/ui/Toast";
import { extractErrorMessage } from "../lib/utils";
import GlassCard from "../components/layout/GlassCard";
import Button from "../components/ui/Button";
import Spinner from "../components/ui/Spinner";

export default function Backup() {
  const { isLoading, error, backup, restore, exportEnv, importEnv } = useBackup();
  const { addToast } = useToast();
  const { t } = useTranslation("backup");
  const { t: tc } = useTranslation("common");
  const [backupPath, setBackupPath] = useState("");
  const [restorePath, setRestorePath] = useState("");
  const [exportName, setExportName] = useState("");
  const [exportPath, setExportPath] = useState("");
  const [importPath, setImportPath] = useState("");
  const [importName, setImportName] = useState("");

  const handleBackup = async () => {
    if (!backupPath.trim()) return;
    try {
      const res = await backup(backupPath.trim());
      addToast(t("backupComplete", { count: res.filesCount, size: (res.archiveSize / 1024).toFixed(1) }), "success");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  const handleRestore = async () => {
    if (!restorePath.trim()) return;
    try {
      const res = await restore(restorePath.trim());
      addToast(t("restoreComplete", { count: res.filesRestored }), "success");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  const handleExport = async () => {
    if (!exportName.trim() || !exportPath.trim()) return;
    try {
      const res = await exportEnv(exportName.trim(), exportPath.trim());
      addToast(t("exportComplete", { count: res.filesExported }), "success");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  const handleImport = async () => {
    if (!importPath.trim()) return;
    try {
      const res = await importEnv(importPath.trim(), importName.trim() || undefined);
      addToast(t("importComplete", { name: res.envName, count: res.filesImported }), "success");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  return (
    <div className="space-y-6">
      {error && (
        <div className="glass-card p-4 bg-red-500/10 border-red-400/30">
          <p className="text-red-200 text-sm">{error}</p>
        </div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        <GlassCard>
          <h3 className="font-semibold mb-4">{t("backupClaude")}</h3>
          <div className="space-y-3">
            <input
              className="glass-input"
              value={backupPath}
              onChange={(e) => setBackupPath(e.target.value)}
              placeholder={t("outputPath")}
            />
            <Button variant="primary" onClick={handleBackup} disabled={isLoading("backup") || !backupPath.trim()}>
              {isLoading("backup") ? <Spinner size="sm" /> : tc("action.backup")}
            </Button>
          </div>
        </GlassCard>

        <GlassCard>
          <h3 className="font-semibold mb-4">{t("restoreClaude")}</h3>
          <div className="space-y-3">
            <input
              className="glass-input"
              value={restorePath}
              onChange={(e) => setRestorePath(e.target.value)}
              placeholder={t("archivePath")}
            />
            <Button variant="danger" onClick={handleRestore} disabled={isLoading("restore") || !restorePath.trim()}>
              {isLoading("restore") ? <Spinner size="sm" /> : tc("action.restore")}
            </Button>
          </div>
        </GlassCard>

        <GlassCard>
          <h3 className="font-semibold mb-4">{t("exportEnv")}</h3>
          <div className="space-y-3">
            <input
              className="glass-input"
              value={exportName}
              onChange={(e) => setExportName(e.target.value)}
              placeholder={t("envName")}
            />
            <input
              className="glass-input"
              value={exportPath}
              onChange={(e) => setExportPath(e.target.value)}
              placeholder={t("outputPathLabel")}
            />
            <Button
              variant="primary"
              onClick={handleExport}
              disabled={isLoading("export") || !exportName.trim() || !exportPath.trim()}
            >
              {isLoading("export") ? <Spinner size="sm" /> : tc("action.export")}
            </Button>
          </div>
        </GlassCard>

        <GlassCard>
          <h3 className="font-semibold mb-4">{t("importEnv")}</h3>
          <div className="space-y-3">
            <input
              className="glass-input"
              value={importPath}
              onChange={(e) => setImportPath(e.target.value)}
              placeholder={t("archivePathLabel")}
            />
            <input
              className="glass-input"
              value={importName}
              onChange={(e) => setImportName(e.target.value)}
              placeholder={t("nameOverride")}
            />
            <Button variant="primary" onClick={handleImport} disabled={isLoading("import") || !importPath.trim()}>
              {isLoading("import") ? <Spinner size="sm" /> : tc("action.import")}
            </Button>
          </div>
        </GlassCard>
      </div>
    </div>
  );
}
