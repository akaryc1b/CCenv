import { useState, useEffect, useCallback } from "react";
import { useTranslation } from "react-i18next";
import Modal from "../ui/Modal";
import Button from "../ui/Button";
import Badge from "../ui/Badge";
import Spinner from "../ui/Spinner";
import { listComponents, copyComponentsToEnv } from "../../lib/commands";
import { extractErrorMessage } from "../../lib/utils";
import { useToast } from "../ui/Toast";
import type {
  EnvironmentDto,
  EnvironmentComponentsDto,
  ComponentEntryDto,
  ComponentRef,
} from "../../lib/commands";

interface CopyComponentModalProps {
  isOpen: boolean;
  onClose: () => void;
  sourceEnv: string;
  environments: EnvironmentDto[];
  onCopyComplete?: () => void;
}

export default function CopyComponentModal({
  isOpen,
  onClose,
  sourceEnv,
  environments,
  onCopyComplete,
}: CopyComponentModalProps) {
  const { t } = useTranslation("component");
  const { t: tc } = useTranslation("common");
  const { addToast } = useToast();

  const [targetEnv, setTargetEnv] = useState("");
  const [selectedKeys, setSelectedKeys] = useState<Set<string>>(new Set());
  const [overwrite, setOverwrite] = useState(false);
  const [copying, setCopying] = useState(false);
  const [components, setComponents] = useState<EnvironmentComponentsDto | null>(null);
  const [loading, setLoading] = useState(false);

  // Fetch source env components when modal opens
  const fetchComponents = useCallback(async () => {
    if (!sourceEnv) return;
    setLoading(true);
    try {
      const result = await listComponents(sourceEnv);
      setComponents(result);
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setLoading(false);
    }
  }, [sourceEnv, addToast]);

  useEffect(() => {
    if (isOpen) {
      fetchComponents();
    }
  }, [isOpen, fetchComponents]);

  // Build a flat copyable items list (exclude passthrough)
  const copyableItems: ComponentEntryDto[] = components
    ? [
        ...components.hooks,
        ...components.skills,
        ...components.commands,
        ...components.agents,
      ].filter((item) => !item.isPassthrough)
    : [];

  const itemKey = (item: ComponentEntryDto) =>
    `${item.componentType}/${item.name}`;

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
    if (selectedKeys.size === copyableItems.length) {
      setSelectedKeys(new Set());
    } else {
      setSelectedKeys(new Set(copyableItems.map(itemKey)));
    }
  };

  const handleCopy = async () => {
    if (selectedKeys.size === 0 || !targetEnv) return;
    setCopying(true);
    try {
      const refs: ComponentRef[] = Array.from(selectedKeys).map((key) => {
        const [componentType, ...nameParts] = key.split("/");
        return { componentType, name: nameParts.join("/") };
      });

      const result = await copyComponentsToEnv(sourceEnv, targetEnv, refs, overwrite);
      addToast(
        t("copyComplete", {
          copied: result.copied.length,
          skipped: result.skipped.length,
          failed: result.failed.length,
        }),
        result.failed.length > 0 ? "error" : "success"
      );

      if (result.copied.length > 0) {
        addToast(t("rescanHint"), "info");
      }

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
    setComponents(null);
    onClose();
  };

  const allSelected =
    selectedKeys.size === copyableItems.length && copyableItems.length > 0;

  // Group items by type for display
  const groupedItems = components
    ? [
        { label: t("hooks"), items: components.hooks },
        { label: t("skills"), items: components.skills },
        { label: t("commands"), items: components.commands },
        { label: t("agents"), items: components.agents },
      ].filter((g) => g.items.length > 0)
    : [];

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
            disabled={copying || selectedKeys.size === 0 || !targetEnv}
          >
            {copying ? "..." : t("copyTo")}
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

        {/* Component selection */}
        <div>
          <div className="flex items-center justify-between mb-2">
            <label className="text-sm text-white/70">
              {t("selectComponents")}
            </label>
            {copyableItems.length > 0 && (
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
            <div className="max-h-64 overflow-y-auto space-y-3 pr-1">
              {groupedItems.map((group) => (
                <div key={group.label}>
                  <p className="text-xs text-white/40 uppercase tracking-wider mb-1">
                    {group.label}
                  </p>
                  <div className="space-y-0.5">
                    {group.items.map((item) => {
                      const key = itemKey(item);
                      const disabled = item.isPassthrough;
                      return (
                        <label
                          key={key}
                          className={`flex items-center gap-2 px-2 py-1.5 rounded transition-colors ${
                            disabled
                              ? "opacity-50 cursor-not-allowed"
                              : "hover:bg-white/5 cursor-pointer"
                          }`}
                        >
                          <input
                            type="checkbox"
                            checked={selectedKeys.has(key)}
                            onChange={() => handleToggle(key)}
                            disabled={disabled}
                            className="rounded border-white/30 bg-white/10 text-sky-400 focus:ring-sky-400/30"
                          />
                          <span className="text-sm truncate">{item.name}</span>
                          {item.isPassthrough && (
                            <Badge variant="warning">{t("passthrough")}</Badge>
                          )}
                        </label>
                      );
                    })}
                  </div>
                </div>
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
        {selectedKeys.size === 0 && copyableItems.length > 0 && (
          <p className="text-xs text-yellow-300/70">
            {t("noComponentSelected")}
          </p>
        )}
      </div>
    </Modal>
  );
}
