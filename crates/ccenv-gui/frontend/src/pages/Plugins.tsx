import { useState } from "react";
import { useTranslation } from "react-i18next";
import { usePlugins } from "../hooks/usePlugins";
import { useEnvironmentContext } from "../contexts/EnvironmentContext";
import { useToast } from "../components/ui/Toast";
import { extractErrorMessage } from "../lib/utils";
import PluginCard from "../components/plugin/PluginCard";
import PluginDetailPanel from "../components/plugin/PluginDetailPanel";
import CopyPluginModal from "../components/plugin/CopyPluginModal";
import Button from "../components/ui/Button";
import Spinner from "../components/ui/Spinner";
import type { PluginInfoDto } from "../lib/commands";

export default function Plugins() {
  const { environments, current } = useEnvironmentContext();
  const [selectedEnv, setSelectedEnv] = useState<string | undefined>(undefined);

  const {
    plugins,
    loading,
    error,
    scan,
    info,
    enable,
    disable,
    sync,
    isActiveEnv,
    copyTo,
  } = usePlugins(selectedEnv);

  const { addToast } = useToast();
  const { t } = useTranslation("plugin");
  const { t: tc } = useTranslation("common");

  const [selectedPlugin, setSelectedPlugin] = useState<PluginInfoDto | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [togglingIds, setTogglingIds] = useState<Set<string>>(new Set());
  const [scanning, setScanning] = useState(false);
  const [copyModalOpen, setCopyModalOpen] = useState(false);

  const handleEnvChange = (envName: string) => {
    // Empty string means "current active env"
    setSelectedEnv(envName || undefined);
    setSelectedPlugin(null);
  };

  const handlePluginClick = async (pluginId: string) => {
    setDetailLoading(true);
    try {
      const detail = await info(pluginId);
      setSelectedPlugin(detail);
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setDetailLoading(false);
    }
  };

  const handleToggle = async (pluginId: string, shouldEnable: boolean) => {
    setTogglingIds((prev) => new Set(prev).add(pluginId));
    try {
      if (shouldEnable) {
        await enable(pluginId);
        addToast(t("enabled", { name: pluginId }), "success");
      } else {
        await disable(pluginId);
        addToast(t("disabled", { name: pluginId }), "success");
      }
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setTogglingIds((prev) => {
        const next = new Set(prev);
        next.delete(pluginId);
        return next;
      });
    }
  };

  const handleScan = async () => {
    setScanning(true);
    try {
      const result = await scan();
      addToast(
        t("scanComplete", { found: result.pluginsFound, added: result.pluginsAdded }),
        "success"
      );
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setScanning(false);
    }
  };

  const handleSync = async () => {
    try {
      const result = await sync();
      addToast(
        t("syncComplete", {
          added: result.added.length,
          removed: result.removed.length,
          updated: result.updated.length,
        }),
        "success"
      );
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  const handleCopy = async (
    toEnv: string,
    pluginIds: string[],
    overwrite: boolean
  ) => {
    try {
      const result = await copyTo(toEnv, pluginIds, overwrite);
      addToast(
        t("copyComplete", { copied: result.copied.length, skipped: result.skipped.length }),
        "success"
      );
      if (result.copied.length > 0) {
        addToast(t("copyScanHint"), "info");
      }
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  if (loading) {
    return (
      <div className="flex items-center justify-center h-64">
        <Spinner size="lg" />
      </div>
    );
  }

  if (error) {
    return (
      <div className="glass-card p-6 bg-red-500/10 border-red-400/30">
        <p className="text-red-200">{error}</p>
      </div>
    );
  }

  // Source env name for the copy modal
  const sourceEnvName = selectedEnv ?? current?.name ?? "";

  return (
    <div className="space-y-6">
      {/* Environment selector + action bar */}
      <div className="flex items-center justify-between flex-wrap gap-3">
        <div className="flex items-center gap-3">
          <label className="text-sm text-white/60">{t("selectEnv")}:</label>
          <select
            className="glass-input px-3 py-1.5 text-sm min-w-[180px]"
            value={selectedEnv ?? ""}
            onChange={(e) => handleEnvChange(e.target.value)}
          >
            <option value="">
              {current?.name ?? "—"} ({t("activeEnv")})
            </option>
            {environments
              .filter((env) => env.name !== current?.name)
              .map((env) => (
                <option key={env.id} value={env.name}>
                  {env.name}
                </option>
              ))}
          </select>
          <p className="text-sm text-white/60">
            {t("count", { count: plugins.length })}
          </p>
        </div>

        <div className="flex gap-3">
          {plugins.length > 0 && (
            <Button onClick={() => setCopyModalOpen(true)}>
              {t("copyTo")}
            </Button>
          )}
          <Button onClick={handleSync} disabled={!isActiveEnv}>
            {tc("action.sync")}
          </Button>
          <Button
            variant="primary"
            onClick={handleScan}
            disabled={scanning || !isActiveEnv}
          >
            {scanning ? t("scanning") : tc("action.scan")}
          </Button>
        </div>
      </div>

      {/* Inactive env banner */}
      {!isActiveEnv && (
        <div className="glass-card p-3 bg-yellow-500/10 border-yellow-400/30 text-sm text-yellow-200">
          {t("viewingInactive")}
        </div>
      )}

      {/* Plugin grid */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {plugins.map((plugin) => (
          <PluginCard
            key={plugin.pluginId}
            plugin={plugin}
            onToggle={handleToggle}
            onClick={handlePluginClick}
            toggling={togglingIds.has(plugin.pluginId)}
          />
        ))}
      </div>

      {plugins.length === 0 && (
        <div className="glass-card p-8 text-center">
          <p className="text-white/60 mb-4">{t("noPlugins")}</p>
          {isActiveEnv && (
            <Button variant="primary" onClick={handleScan}>
              {t("scanForPlugins")}
            </Button>
          )}
        </div>
      )}

      {/* Plugin detail panel */}
      {(selectedPlugin || detailLoading) && (
        <PluginDetailPanel
          info={selectedPlugin}
          loading={detailLoading}
          onClose={() => setSelectedPlugin(null)}
        />
      )}

      {/* Copy plugin modal */}
      <CopyPluginModal
        isOpen={copyModalOpen}
        onClose={() => setCopyModalOpen(false)}
        plugins={plugins}
        sourceEnv={sourceEnvName}
        environments={environments.filter((env) => env.name !== sourceEnvName)}
        onCopy={handleCopy}
      />
    </div>
  );
}
