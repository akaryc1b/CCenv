import { useState, useEffect, useCallback } from "react";
import { useTranslation } from "react-i18next";
import Badge from "../ui/Badge";
import Spinner from "../ui/Spinner";
import Button from "../ui/Button";
import { listComponents, toggleComponent } from "../../lib/commands";
import { extractErrorMessage } from "../../lib/utils";
import { useToast } from "../ui/Toast";
import type { EnvironmentComponentsDto, ComponentEntryDto } from "../../lib/commands";

interface ComponentsPanelProps {
  envName: string;
  onCopyClick?: () => void;
}

export default function ComponentsPanel({ envName, onCopyClick }: ComponentsPanelProps) {
  const { t } = useTranslation("component");
  const { addToast } = useToast();
  const [components, setComponents] = useState<EnvironmentComponentsDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const fetchComponents = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const result = await listComponents(envName);
      setComponents(result);
    } catch (e: unknown) {
      setError(extractErrorMessage(e));
    } finally {
      setLoading(false);
    }
  }, [envName]);

  useEffect(() => {
    if (envName) {
      fetchComponents();
    }
  }, [envName, fetchComponents]);

  const handleToggle = async (componentType: string, name: string, isCurrentlyDisabled: boolean) => {
    try {
      await toggleComponent(envName, componentType, name, isCurrentlyDisabled); // enable if currently disabled
      await fetchComponents(); // refresh
      addToast(
        isCurrentlyDisabled ? t("enableSuccess") : t("disableSuccess"),
        "success"
      );
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  if (loading) {
    return (
      <div>
        <h3 className="text-md font-semibold mb-3">{t("envComponents")}</h3>
        <div className="flex items-center justify-center h-24">
          <Spinner size="md" />
        </div>
      </div>
    );
  }

  if (error) {
    return (
      <div className="bg-red-500/10 border border-red-400/30 rounded-lg p-4">
        <h3 className="text-md font-semibold mb-2">{t("envComponents")}</h3>
        <p className="text-red-200 text-sm">{error}</p>
      </div>
    );
  }

  if (!components) return null;

  const totalCount =
    components.hooks.length +
    components.skills.length +
    components.commands.length +
    components.agents.length;

  if (totalCount === 0) {
    return (
      <div>
        <h3 className="text-md font-semibold mb-2">{t("envComponents")}</h3>
        <p className="text-sm text-white/50">{t("noComponents")}</p>
      </div>
    );
  }

  return (
    <div>
      <div className="flex items-center justify-between mb-4">
        <h3 className="text-md font-semibold">{t("envComponents")}</h3>
        {onCopyClick && (
          <Button size="sm" onClick={onCopyClick}>
            {t("copyTo")}
          </Button>
        )}
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <ComponentSection title={t("hooks")} items={components.hooks} onToggle={handleToggle} />
        <ComponentSection title={t("skills")} items={components.skills} onToggle={handleToggle} />
        <ComponentSection title={t("commands")} items={components.commands} onToggle={handleToggle} />
        <ComponentSection title={t("agents")} items={components.agents} onToggle={handleToggle} />
      </div>
    </div>
  );
}

function ComponentSection({
  title,
  items,
  onToggle,
}: {
  title: string;
  items: ComponentEntryDto[];
  onToggle: (componentType: string, name: string, isCurrentlyDisabled: boolean) => void;
}) {
  const { t } = useTranslation("component");

  if (items.length === 0) return null;

  return (
    <div>
      <h4 className="text-sm font-medium text-white/70 mb-2">
        {title}
        <span className="text-white/40 ml-1.5">({items.length})</span>
      </h4>
      <div className="space-y-1">
        {items.map((item) => (
          <div
            key={`${item.componentType}/${item.name}`}
            className="flex items-center justify-between gap-2 px-2 py-1 rounded bg-white/5 text-sm"
          >
            <div className="flex items-center gap-2 min-w-0">
              <span className={`truncate ${item.isDisabled ? "line-through text-white/40" : ""}`}>
                {item.name}
              </span>
              {item.isPassthrough && (
                <Badge variant="warning">
                  {t("passthrough")}
                </Badge>
              )}
            </div>
            <button
              onClick={() => onToggle(item.componentType, item.name, item.isDisabled)}
              disabled={item.isPassthrough}
              className={`relative inline-flex h-5 w-9 flex-shrink-0 items-center rounded-full transition-colors ${
                item.isPassthrough
                  ? "bg-gray-700 cursor-not-allowed opacity-50"
                  : item.isDisabled
                    ? "bg-gray-600 hover:bg-gray-500"
                    : "bg-green-600 hover:bg-green-500"
              }`}
              title={item.isPassthrough ? t("toggleDisabled") : undefined}
            >
              <span
                className={`inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform ${
                  item.isDisabled ? "translate-x-1" : "translate-x-[18px]"
                }`}
              />
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
