import { useState } from "react";
import { useTranslation } from "react-i18next";
import { usePlugins } from "../hooks/usePlugins";
import { useToast } from "../components/ui/Toast";
import { extractErrorMessage } from "../lib/utils";
import PluginCard from "../components/plugin/PluginCard";
import PluginDetailPanel from "../components/plugin/PluginDetailPanel";
import Button from "../components/ui/Button";
import Spinner from "../components/ui/Spinner";
import type { PluginInfoDto } from "../lib/commands";

export default function Plugins() {
  const { plugins, loading, error, scan, info, enable, disable, sync } = usePlugins();
  const { addToast } = useToast();
  const { t } = useTranslation("plugin");
  const { t: tc } = useTranslation("common");
  const [selectedPlugin, setSelectedPlugin] = useState<PluginInfoDto | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [togglingIds, setTogglingIds] = useState<Set<string>>(new Set());
  const [scanning, setScanning] = useState(false);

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
      addToast(t("scanComplete", { found: result.pluginsFound, added: result.pluginsAdded }), "success");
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
        t("syncComplete", { added: result.added.length, removed: result.removed.length, updated: result.updated.length }),
        "success"
      );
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

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <p className="text-sm text-white/60">{t("count", { count: plugins.length })}</p>
        <div className="flex gap-3">
          <Button onClick={handleSync}>{tc("action.sync")}</Button>
          <Button variant="primary" onClick={handleScan} disabled={scanning}>
            {scanning ? t("scanning") : tc("action.scan")}
          </Button>
        </div>
      </div>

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
          <Button variant="primary" onClick={handleScan}>
            {t("scanForPlugins")}
          </Button>
        </div>
      )}

      {(selectedPlugin || detailLoading) && (
        <PluginDetailPanel
          info={selectedPlugin}
          loading={detailLoading}
          onClose={() => setSelectedPlugin(null)}
        />
      )}
    </div>
  );
}
