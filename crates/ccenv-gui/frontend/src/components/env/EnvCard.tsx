import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import type { EnvironmentDto } from "../../lib/commands";
import GlassCard from "../layout/GlassCard";
import Badge from "../ui/Badge";
import Button from "../ui/Button";

interface EnvCardProps {
  env: EnvironmentDto;
  onSwitch: (name: string) => Promise<void>;
  onDelete: (name: string) => void;
  onRename: (name: string) => void;
  switching: string | null;
}

export default function EnvCard({ env, onSwitch, onDelete, onRename, switching }: EnvCardProps) {
  const navigate = useNavigate();
  const { t } = useTranslation("env");
  const { t: tc } = useTranslation("common");
  const isSwitching = switching === env.name;

  const handleCardClick = () => {
    navigate(`/environments/${env.name}`);
  };

  const handleSwitchClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    onSwitch(env.name);
  };

  const handleRenameClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    onRename(env.name);
  };

  const handleDeleteClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    onDelete(env.name);
  };

  return (
    <GlassCard
      className="flex flex-col gap-3 hover:border-blue-500/50 transition-colors"
      onClick={handleCardClick}
    >
      <div className="flex items-start justify-between">
        <div>
          <h3 className="font-semibold text-base">{env.name}</h3>
          {env.description && (
            <p className="text-sm text-white/60 mt-1">
              {env.description ===
              "Default environment created from current ~/.claude/ configuration"
                ? t("defaultEnvDescription")
                : env.description}
            </p>
          )}
        </div>
        <div className="flex items-center gap-2">
          <Badge variant={env.isActive ? "active" : "disabled"}>
            {env.isActive ? tc("status.active") : tc("status.inactive")}
          </Badge>
          <span className="text-white/30 text-lg">&rsaquo;</span>
        </div>
      </div>

      <div className="text-xs text-white/50 space-y-1">
        {env.parentEnv && <p>{t("clonedFrom", { name: env.parentEnv })}</p>}
        <p>{t("createdAt", { date: new Date(env.createdAt).toLocaleDateString() })}</p>
      </div>

      {/* grid cols match button count; update if buttons change */}
      <div className={`grid ${env.isActive ? 'grid-cols-1' : 'grid-cols-3'} gap-1.5 mt-auto pt-2 border-t border-white/10`}>
        {!env.isActive && (
          <Button
            variant="primary"
            size="sm"
            className="!px-2 truncate"
            onClick={handleSwitchClick}
            disabled={switching !== null}
          >
            {isSwitching ? t("switching") : tc("action.switch")}
          </Button>
        )}
        <Button size="sm" className="!px-2 truncate" onClick={handleRenameClick}>
          {tc("action.rename")}
        </Button>
        {!env.isActive && (
          <Button
            variant="danger"
            size="sm"
            className="!px-2 truncate"
            onClick={handleDeleteClick}
          >
            {tc("action.delete")}
          </Button>
        )}
      </div>
    </GlassCard>
  );
}
