import { useState } from "react";
import { useTranslation } from "react-i18next";
import Modal from "../ui/Modal";
import Button from "../ui/Button";
import type { PluginRecordDto, EnvironmentDto } from "../../lib/commands";

interface CopyPluginModalProps {
  isOpen: boolean;
  onClose: () => void;
  plugins: PluginRecordDto[];
  sourceEnv: string;
  environments: EnvironmentDto[];
  onCopy: (toEnv: string, pluginIds: string[], overwrite: boolean) => Promise<void>;
}

export default function CopyPluginModal({
  isOpen,
  onClose,
  plugins,
  sourceEnv,
  environments,
  onCopy,
}: CopyPluginModalProps) {
  const { t } = useTranslation("plugin");
  const { t: tc } = useTranslation("common");

  const [targetEnv, setTargetEnv] = useState("");
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [overwrite, setOverwrite] = useState(false);
  const [copying, setCopying] = useState(false);

  const handleTogglePlugin = (pluginId: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(pluginId)) {
        next.delete(pluginId);
      } else {
        next.add(pluginId);
      }
      return next;
    });
  };

  const handleSelectAll = () => {
    if (selectedIds.size === plugins.length) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(plugins.map((p) => p.pluginId)));
    }
  };

  const handleCopy = async () => {
    if (selectedIds.size === 0 || !targetEnv) return;
    setCopying(true);
    try {
      await onCopy(targetEnv, Array.from(selectedIds), overwrite);
      handleClose();
    } finally {
      setCopying(false);
    }
  };

  const handleClose = () => {
    setTargetEnv("");
    setSelectedIds(new Set());
    setOverwrite(false);
    onClose();
  };

  const allSelected = selectedIds.size === plugins.length && plugins.length > 0;

  return (
    <Modal
      isOpen={isOpen}
      onClose={handleClose}
      title={t("copyTitle")}
      actions={
        <>
          <Button onClick={handleClose}>{tc("action.cancel")}</Button>
          <Button
            variant="primary"
            onClick={handleCopy}
            disabled={copying || selectedIds.size === 0 || !targetEnv}
          >
            {copying ? "..." : t("copyTo")}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        {/* Source env display */}
        <p className="text-sm text-white/50">
          {sourceEnv}
        </p>

        {/* Target environment select */}
        <div>
          <label className="block text-sm text-white/70 mb-1">{t("targetEnv")}</label>
          <select
            className="glass-input w-full px-3 py-2 text-sm"
            value={targetEnv}
            onChange={(e) => setTargetEnv(e.target.value)}
          >
            <option value="">{t("selectTargetEnv")}</option>
            {environments.map((env) => (
              <option key={env.id} value={env.name}>
                {env.name}
              </option>
            ))}
          </select>
        </div>

        {/* Plugin selection */}
        <div>
          <div className="flex items-center justify-between mb-2">
            <label className="text-sm text-white/70">{t("selectPlugins")}</label>
            <button
              type="button"
              className="text-xs text-sky-400 hover:text-sky-300 transition-colors"
              onClick={handleSelectAll}
            >
              {allSelected ? t("deselectAll") : t("selectAll")}
            </button>
          </div>
          <div className="max-h-48 overflow-y-auto space-y-1 pr-1">
            {plugins.map((plugin) => (
              <label
                key={plugin.pluginId}
                className="flex items-center gap-2 px-2 py-1.5 rounded hover:bg-white/5 cursor-pointer transition-colors"
              >
                <input
                  type="checkbox"
                  checked={selectedIds.has(plugin.pluginId)}
                  onChange={() => handleTogglePlugin(plugin.pluginId)}
                  className="rounded border-white/30 bg-white/10 text-sky-400 focus:ring-sky-400/30"
                />
                <span className="text-sm truncate">{plugin.displayName}</span>
                <span className="text-xs text-white/40 ml-auto">
                  {plugin.version ?? ""}
                </span>
              </label>
            ))}
          </div>
        </div>

        {/* Overwrite toggle */}
        <label className="flex items-center gap-2 cursor-pointer">
          <input
            type="checkbox"
            checked={overwrite}
            onChange={(e) => setOverwrite(e.target.checked)}
            className="rounded border-white/30 bg-white/10 text-sky-400 focus:ring-sky-400/30"
          />
          <span className="text-sm text-white/70">{t("overwriteExisting")}</span>
        </label>

        {/* Validation hint */}
        {selectedIds.size === 0 && plugins.length > 0 && (
          <p className="text-xs text-yellow-300/70">{t("noPluginSelected")}</p>
        )}
      </div>
    </Modal>
  );
}
