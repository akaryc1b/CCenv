import { useTranslation } from "react-i18next";
import type { PluginRecordDto } from "../../lib/commands";
import GlassCard from "../layout/GlassCard";
import Badge from "../ui/Badge";
import Toggle from "../ui/Toggle";

interface PluginCardProps {
  plugin: PluginRecordDto;
  onToggle: (pluginId: string, enable: boolean) => void;
  onClick: (pluginId: string) => void;
  toggling?: boolean;
}

export default function PluginCard({ plugin, onToggle, onClick, toggling }: PluginCardProps) {
  const { t } = useTranslation("plugin");
  const { t: tc } = useTranslation("common");
  const isEnabled = plugin.status === "enabled";

  return (
    <GlassCard className="flex flex-col gap-3 cursor-pointer" onClick={() => onClick(plugin.pluginId)}>
      <div className="flex items-start justify-between">
        <div className="flex-1 min-w-0">
          <h3 className="font-semibold text-base truncate">{plugin.displayName}</h3>
          <p className="text-xs text-white/50 mt-0.5 truncate">{plugin.pluginId}</p>
        </div>
        <div onClick={(e) => e.stopPropagation()}>
          <Toggle
            checked={isEnabled}
            onChange={(checked) => onToggle(plugin.pluginId, checked)}
            disabled={toggling}
          />
        </div>
      </div>

      <div className="flex flex-wrap gap-2">
        {plugin.version && (
          <Badge variant="info">v{plugin.version}</Badge>
        )}
        <Badge variant={isEnabled ? "enabled" : "disabled"}>
          {isEnabled ? tc("status.enabled") : tc("status.disabled")}
        </Badge>
        <Badge variant="info">{plugin.pluginType}</Badge>
      </div>

      <div className="flex gap-4 text-xs text-white/50">
        {plugin.hooksCount > 0 && <span>{plugin.hooksCount} {t("hooks")}</span>}
        {plugin.skillsCount > 0 && <span>{plugin.skillsCount} {t("skills")}</span>}
        {plugin.commandsCount > 0 && <span>{plugin.commandsCount} {t("commands")}</span>}
        {plugin.agentsCount > 0 && <span>{plugin.agentsCount} {t("agents")}</span>}
        {plugin.claudeMdLines > 0 && <span>{plugin.claudeMdLines} lines</span>}
      </div>
    </GlassCard>
  );
}
