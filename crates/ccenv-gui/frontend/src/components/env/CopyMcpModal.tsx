import { useState, useEffect, useCallback } from "react";
import { useTranslation } from "react-i18next";
import Modal from "../ui/Modal";
import Button from "../ui/Button";
import Spinner from "../ui/Spinner";
import { listMcpServers, copyMcpServers } from "../../lib/commands";
import { extractErrorMessage } from "../../lib/utils";
import { useToast } from "../ui/Toast";
import type { EnvironmentDto, McpServerDto } from "../../lib/commands";

interface CopyMcpModalProps {
  isOpen: boolean;
  onClose: () => void;
  sourceEnv: string;
  environments: EnvironmentDto[];
  onCopyComplete?: () => void;
}

export default function CopyMcpModal({
  isOpen,
  onClose,
  sourceEnv,
  environments,
  onCopyComplete,
}: CopyMcpModalProps) {
  const { t } = useTranslation("component");
  const { t: tc } = useTranslation("common");
  const { addToast } = useToast();

  const [targetEnv, setTargetEnv] = useState("");
  const [selectedKeys, setSelectedKeys] = useState<Set<string>>(new Set());
  const [overwrite, setOverwrite] = useState(false);
  const [copying, setCopying] = useState(false);
  const [servers, setServers] = useState<McpServerDto[]>([]);
  const [loading, setLoading] = useState(false);

  // Fetch source env MCP servers when modal opens
  const fetchServers = useCallback(async () => {
    if (!sourceEnv) return;
    setLoading(true);
    try {
      const result = await listMcpServers(sourceEnv);
      setServers(result);
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setLoading(false);
    }
  }, [sourceEnv, addToast]);

  useEffect(() => {
    if (isOpen) {
      fetchServers();
    }
  }, [isOpen, fetchServers]);

  const handleToggle = (key: string) => {
    setSelectedKeys((prev) => {
      const next = new Set(prev);
      if (next.has(key)) {
        next.delete(key);
      } else {
        next.add(key);
      }
      return next;
    });
  };

  const handleSelectAll = () => {
    if (selectedKeys.size === servers.length) {
      setSelectedKeys(new Set());
    } else {
      setSelectedKeys(new Set(servers.map((s) => s.name)));
    }
  };

  const handleCopy = async () => {
    if (selectedKeys.size === 0 || !targetEnv) return;
    setCopying(true);
    try {
      const serverNames = Array.from(selectedKeys);
      const result = await copyMcpServers(sourceEnv, targetEnv, serverNames, overwrite);
      addToast(
        t("mcpCopyComplete", {
          copied: result.copied.length,
          skipped: result.skipped.length,
          failed: result.failed.length,
        }),
        result.failed.length > 0 ? "error" : "success"
      );
      onCopyComplete?.();
      handleClose();
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setCopying(false);
    }
  };

  const handleClose = () => {
    setTargetEnv("");
    setSelectedKeys(new Set());
    setOverwrite(false);
    setServers([]);
    onClose();
  };

  const allSelected =
    selectedKeys.size === servers.length && servers.length > 0;

  return (
    <Modal
      isOpen={isOpen}
      onClose={handleClose}
      title={t("mcpCopyTitle")}
      actions={
        <>
          <Button onClick={handleClose}>{tc("action.cancel")}</Button>
          <Button
            variant="primary"
            onClick={handleCopy}
            disabled={copying || selectedKeys.size === 0 || !targetEnv}
          >
            {copying ? "..." : t("mcpCopyTo")}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        {/* Source env display */}
        <p className="text-sm text-white/50">{sourceEnv}</p>

        {/* Target environment select */}
        <div>
          <label className="block text-sm text-white/70 mb-1">
            {t("targetEnv")}
          </label>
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

        {/* Server selection */}
        <div>
          <div className="flex items-center justify-between mb-2">
            <label className="text-sm text-white/70">
              {t("selectMcpServers")}
            </label>
            {servers.length > 0 && (
              <button
                type="button"
                className="text-xs text-sky-400 hover:text-sky-300 transition-colors"
                onClick={handleSelectAll}
              >
                {allSelected ? t("deselectAll") : t("selectAll")}
              </button>
            )}
          </div>

          {loading ? (
            <div className="flex justify-center py-4">
              <Spinner size="sm" />
            </div>
          ) : (
            <div className="max-h-64 overflow-y-auto space-y-0.5 pr-1">
              {servers.map((server) => (
                <label
                  key={server.name}
                  className="flex items-center gap-2 px-2 py-1.5 rounded transition-colors hover:bg-white/5 cursor-pointer"
                >
                  <input
                    type="checkbox"
                    checked={selectedKeys.has(server.name)}
                    onChange={() => handleToggle(server.name)}
                    className="rounded border-white/30 bg-white/10 text-sky-400 focus:ring-sky-400/30"
                  />
                  <span className="text-sm truncate">{server.name}</span>
                  {/* Server type badge */}
                  <span
                    className={`px-1.5 py-0.5 text-xs rounded font-mono ${
                      server.serverType === "stdio"
                        ? "bg-blue-900/30 text-blue-400 border border-blue-800/50"
                        : server.serverType === "sse"
                          ? "bg-purple-900/30 text-purple-400 border border-purple-800/50"
                          : "bg-orange-900/30 text-orange-400 border border-orange-800/50"
                    }`}
                  >
                    {server.serverType}
                  </span>
                </label>
              ))}
            </div>
          )}
        </div>

        {/* Overwrite toggle */}
        <label className="flex items-center gap-2 cursor-pointer">
          <input
            type="checkbox"
            checked={overwrite}
            onChange={(e) => setOverwrite(e.target.checked)}
            className="rounded border-white/30 bg-white/10 text-sky-400 focus:ring-sky-400/30"
          />
          <span className="text-sm text-white/70">
            {t("overwriteExisting")}
          </span>
        </label>

        {/* Validation hint */}
        {selectedKeys.size === 0 && servers.length > 0 && (
          <p className="text-xs text-yellow-300/70">
            {t("noMcpServerSelected")}
          </p>
        )}
      </div>
    </Modal>
  );
}
