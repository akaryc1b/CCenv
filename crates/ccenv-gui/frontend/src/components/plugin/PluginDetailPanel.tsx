import { useTranslation } from "react-i18next";
import type { PluginInfoDto } from "../../lib/commands";
import Badge from "../ui/Badge";
import Button from "../ui/Button";
import Spinner from "../ui/Spinner";

interface PluginDetailPanelProps {
  info: PluginInfoDto | null;
  loading: boolean;
  onClose: () => void;
}

export default function PluginDetailPanel({ info, loading, onClose }: PluginDetailPanelProps) {
  const { t } = useTranslation("plugin");
  const { t: tc } = useTranslation("common");

  if (!info && !loading) return null;

  return (
    <div className="fixed inset-y-0 right-0 w-96 z-40 glass-sidebar flex flex-col animate-in">
      <div className="flex items-center justify-between p-5 border-b border-white/10">
        <h3 className="font-semibold text-lg">{t("details")}</h3>
        <Button size="sm" onClick={onClose}>
          {tc("action.close")}
        </Button>
      </div>

      {loading ? (
        <div className="flex-1 flex items-center justify-center">
          <Spinner size="md" />
        </div>
      ) : info ? (
        <div className="flex-1 overflow-y-auto p-5 space-y-5">
          <div>
            <h4 className="text-xl font-bold">{info.displayName}</h4>
            <p className="text-sm text-white/50 mt-1">{info.pluginId}</p>
          </div>

          <div className="flex flex-wrap gap-2">
            {info.version && <Badge variant="info">v{info.version}</Badge>}
            <Badge variant={info.status === "enabled" ? "enabled" : "disabled"}>
              {info.status === "enabled" ? tc("status.enabled") : tc("status.disabled")}
            </Badge>
            <Badge variant="info">{info.pluginType}</Badge>
          </div>

          <div className="glass-card p-4 space-y-2">
            <h5 className="text-sm font-medium text-white/70">{t("resources")}</h5>
            <div className="grid grid-cols-2 gap-2 text-sm">
              <div>{t("claudeMdLines")}: <span className="text-white">{info.claudeMdLines}</span></div>
              <div>{t("hooks")}: <span className="text-white">{info.hooksCount}</span></div>
              <div>{t("skills")}: <span className="text-white">{info.skillsCount}</span></div>
              <div>{t("commands")}: <span className="text-white">{info.commandsCount}</span></div>
              <div>{t("agents")}: <span className="text-white">{info.agentsCount}</span></div>
            </div>
          </div>

          {info.detectionSources.length > 0 && (
            <div className="glass-card p-4 space-y-2">
              <h5 className="text-sm font-medium text-white/70">{t("detectionSources")}</h5>
              <ul className="text-sm space-y-1">
                {info.detectionSources.map((src, i) => (
                  <li key={i} className="text-white/80">
                    {src}
                  </li>
                ))}
              </ul>
            </div>
          )}

          {info.settingsKeys.length > 0 && (
            <div className="glass-card p-4 space-y-2">
              <h5 className="text-sm font-medium text-white/70">{t("settingsKeys")}</h5>
              <ul className="text-sm space-y-1">
                {info.settingsKeys.map((key, i) => (
                  <li key={i} className="text-white/80 font-mono text-xs">
                    {key}
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      ) : null}
    </div>
  );
}
