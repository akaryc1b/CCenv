import { useState } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { useEnvironmentContext } from "../contexts/EnvironmentContext";
import ComponentsPanel from "../components/env/ComponentsPanel";
import CopyComponentModal from "../components/env/CopyComponentModal";
import CopyPluginModal from "../components/plugin/CopyPluginModal";
import CopyMcpModal from "../components/env/CopyMcpModal";
import McpServersPanel from "../components/env/McpServersPanel";
import Button from "../components/ui/Button";
import { usePlugins } from "../hooks/usePlugins";
import { useToast } from "../components/ui/Toast";
import { extractErrorMessage } from "../lib/utils";
import type { EnvironmentDto } from "../lib/commands";

type TabId = "components" | "plugins" | "mcp";

const tabs: { id: TabId; labelKey: string }[] = [
  { id: "components", labelKey: "env:tabComponents" },
  { id: "plugins", labelKey: "env:tabPlugins" },
  { id: "mcp", labelKey: "env:tabMcp" },
];

export default function EnvironmentDetail() {
  const { envName } = useParams<{ envName: string }>();
  const navigate = useNavigate();
  const { t } = useTranslation(["env", "component", "plugin"]);
  const { t: tc } = useTranslation("common");
  const { environments } = useEnvironmentContext();
  const [activeTab, setActiveTab] = useState<TabId>("components");
  const [copyComponentsOpen, setCopyComponentsOpen] = useState(false);
  const [copyMcpOpen, setCopyMcpOpen] = useState(false);

  const env = environments.find((e) => e.name === envName);

  if (!env) {
    return (
      <div className="p-6">
        <button
          onClick={() => navigate("/environments")}
          className="text-blue-400 hover:text-blue-300 mb-4"
        >
          &larr; {t("env:backToList")}
        </button>
        <p className="text-white/60">{t("env:notFound")}</p>
      </div>
    );
  }

  const isActive = env.isActive;

  return (
    <div className="space-y-6">
      {/* Breadcrumb navigation */}
      <div className="flex items-center gap-2 text-sm">
        <button
          onClick={() => navigate("/environments")}
          className="text-blue-400 hover:text-blue-300"
        >
          {t("env:title")}
        </button>
        <span className="text-white/40">/</span>
        <span className="text-white/80">{env.name}</span>
      </div>

      {/* Environment info header */}
      <div className="glass-card p-6">
        <div className="flex items-center justify-between">
          <div>
            <h1 className="text-2xl font-bold text-white">{env.name}</h1>
            {env.description && (
              <p className="text-white/60 mt-1">{env.description}</p>
            )}
            <div className="flex items-center gap-3 mt-2 text-sm text-white/50">
              <span
                className={`px-2 py-0.5 rounded text-xs font-medium ${
                  isActive
                    ? "bg-green-500/20 text-green-400 border border-green-500/30"
                    : "bg-white/10 text-white/50"
                }`}
              >
                {isActive ? tc("status.active") : tc("status.inactive")}
              </span>
              {env.parentEnv && (
                <span>{t("env:clonedFrom", { name: env.parentEnv })}</span>
              )}
              <span>
                {t("env:createdAt", {
                  date: new Date(env.createdAt).toLocaleDateString(),
                })}
              </span>
            </div>
          </div>
        </div>
      </div>

      {/* Tab navigation */}
      <div className="glass-card">
        <div className="border-b border-white/10">
          <nav className="flex gap-4 px-4">
            {tabs.map((tab) => (
              <button
                key={tab.id}
                onClick={() => setActiveTab(tab.id)}
                className={`pb-3 pt-3 px-1 text-sm font-medium border-b-2 transition-colors ${
                  activeTab === tab.id
                    ? "border-blue-500 text-blue-400"
                    : "border-transparent text-gray-400 hover:text-gray-300"
                }`}
              >
                {t(tab.labelKey)}
              </button>
            ))}
          </nav>
        </div>

        {/* Tab content */}
        <div className="p-6">
          {activeTab === "components" && envName && (
            <ComponentsPanel
              envName={envName}
              onCopyClick={() => setCopyComponentsOpen(true)}
            />
          )}

          {activeTab === "plugins" && envName && (
            <PluginsTab
              envName={envName}
              environments={environments.filter((e) => e.name !== envName)}
            />
          )}

          {activeTab === "mcp" && envName && (
            <McpServersPanel envName={envName} onCopyClick={() => setCopyMcpOpen(true)} />
          )}
        </div>
      </div>

      {/* Copy Component Modal */}
      {envName && (
        <CopyComponentModal
          isOpen={copyComponentsOpen}
          onClose={() => setCopyComponentsOpen(false)}
          sourceEnv={envName}
          environments={environments}
        />
      )}

      {/* Copy MCP Servers Modal */}
      {envName && (
        <CopyMcpModal
          isOpen={copyMcpOpen}
          onClose={() => setCopyMcpOpen(false)}
          sourceEnv={envName}
          environments={environments}
        />
      )}
    </div>
  );
}

/** Inline Plugins Tab component for the environment detail view. */
function PluginsTab({
  envName,
  environments,
}: {
  envName: string;
  environments: EnvironmentDto[];
}) {
  const { t } = useTranslation("plugin");
  const { addToast } = useToast();
  const { plugins, loading, enable, disable, copyTo } = usePlugins(envName);
  const [copyOpen, setCopyOpen] = useState(false);

  if (loading) {
    return (
      <div className="flex items-center justify-center h-24">
        <p className="text-white/50">Loading...</p>
      </div>
    );
  }

  if (plugins.length === 0) {
    return (
      <div className="text-center py-8">
        <p className="text-white/50">{t("noPlugins")}</p>
      </div>
    );
  }

  const handleToggle = async (pluginId: string, currentStatus: string) => {
    try {
      if (currentStatus === "enabled") {
        await disable(pluginId);
        addToast(t("disabled", { name: pluginId }), "success");
      } else {
        await enable(pluginId);
        addToast(t("enabled", { name: pluginId }), "success");
      }
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  const handleCopy = async (
    toEnv: string,
    pluginIds: string[],
    overwrite: boolean
  ) => {
    const result = await copyTo(toEnv, pluginIds, overwrite);
    addToast(
      t("copyComplete", { copied: result.copied.length, skipped: result.skipped.length }),
      "success"
    );
  };

  return (
    <div>
      <div className="flex items-center justify-between mb-4">
        <h3 className="text-md font-semibold">{t("title")}</h3>
        <Button size="sm" onClick={() => setCopyOpen(true)}>
          {t("copyTo")}
        </Button>
      </div>
      <div className="space-y-2">
        {plugins.map((plugin) => (
          <div
            key={plugin.pluginId}
            className="flex items-center justify-between py-2 px-3 rounded-lg bg-white/5"
          >
            <div className="min-w-0">
              <span className="text-white text-sm">
                {plugin.displayName || plugin.pluginId}
              </span>
              {plugin.version && (
                <span className="text-white/40 text-xs ml-2">
                  v{plugin.version}
                </span>
              )}
            </div>
            <button
              onClick={() => handleToggle(plugin.pluginId, plugin.status)}
              className={`relative inline-flex h-5 w-9 flex-shrink-0 items-center rounded-full transition-colors ${
                plugin.status === "enabled"
                  ? "bg-green-600 hover:bg-green-500"
                  : "bg-gray-600 hover:bg-gray-500"
              }`}
            >
              <span
                className={`inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform ${
                  plugin.status === "enabled"
                    ? "translate-x-[18px]"
                    : "translate-x-1"
                }`}
              />
            </button>
          </div>
        ))}
      </div>
      <CopyPluginModal
        isOpen={copyOpen}
        onClose={() => setCopyOpen(false)}
        plugins={plugins}
        sourceEnv={envName}
        environments={environments}
        onCopy={handleCopy}
      />
    </div>
  );
}
