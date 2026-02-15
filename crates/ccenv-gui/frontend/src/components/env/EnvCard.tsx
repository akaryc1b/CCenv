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
  const { t } = useTranslation("env");
  const { t: tc } = useTranslation("common");
  const isSwitching = switching === env.name;

  return (
    <GlassCard className="flex flex-col gap-3">
      <div className="flex items-start justify-between">
        <div>
          <h3 className="font-semibold text-base">{env.name}</h3>
          {env.description && (
            <p className="text-sm text-white/60 mt-1">{env.description}</p>
          )}
        </div>
        <Badge variant={env.isActive ? "active" : "disabled"}>
          {env.isActive ? tc("status.active") : tc("status.inactive")}
        </Badge>
      </div>

      <div className="text-xs text-white/50 space-y-1">
        {env.parentEnv && <p>{t("clonedFrom", { name: env.parentEnv })}</p>}
        <p>{t("createdAt", { date: new Date(env.createdAt).toLocaleDateString() })}</p>
      </div>

      <div className="flex gap-2 mt-auto pt-2 border-t border-white/10">
        {!env.isActive && (
          <Button
            variant="primary"
            size="sm"
            onClick={() => onSwitch(env.name)}
            disabled={switching !== null}
          >
            {isSwitching ? t("switching") : tc("action.switch")}
          </Button>
        )}
        <Button size="sm" onClick={() => onRename(env.name)}>
          {tc("action.rename")}
        </Button>
        {!env.isActive && (
          <Button
            variant="danger"
            size="sm"
            onClick={() => onDelete(env.name)}
          >
            {tc("action.delete")}
          </Button>
        )}
      </div>
    </GlassCard>
  );
}
