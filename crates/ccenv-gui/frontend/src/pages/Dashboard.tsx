import { useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { useEnvironmentContext } from "../contexts/EnvironmentContext";
import { useSystemInfo } from "../hooks/useSystemInfo";
import { useDoctor } from "../hooks/useDoctor";
import { useToast } from "../components/ui/Toast";
import GlassCard from "../components/layout/GlassCard";
import Badge from "../components/ui/Badge";
import Button from "../components/ui/Button";
import Spinner from "../components/ui/Spinner";
import { extractErrorMessage } from "../lib/utils";

export default function Dashboard() {
  const { environments, current, loading: envLoading, init } = useEnvironmentContext();
  const { info, loading: sysLoading } = useSystemInfo();
  const { report, loading: docLoading, check } = useDoctor();
  const { addToast } = useToast();
  const navigate = useNavigate();
  const { t } = useTranslation("dashboard");
  const { t: tc } = useTranslation("common");

  useEffect(() => {
    if (info?.isInitialized) {
      check();
    }
  }, [info?.isInitialized, check]);

  const handleInit = async () => {
    try {
      await init();
      addToast(t("initSuccess"), "success");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  if (envLoading || sysLoading) {
    return (
      <div className="flex items-center justify-center h-64">
        <Spinner size="lg" />
      </div>
    );
  }

  // Not initialized
  if (info && !info.isInitialized) {
    return (
      <div className="flex items-center justify-center h-full">
        <GlassCard className="max-w-md text-center">
          <h2 className="text-2xl font-bold mb-3">{t("welcome")}</h2>
          <p className="text-white/70 mb-6">{t("initDescription")}</p>
          <Button variant="primary" onClick={handleInit}>
            {t("initButton")}
          </Button>
        </GlassCard>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      {/* Current Environment */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <GlassCard>
          <p className="text-sm text-white/60 mb-1">{t("currentEnv")}</p>
          <p className="text-2xl font-bold">{current?.name ?? "—"}</p>
          {current?.description && (
            <p className="text-sm text-white/50 mt-1">
              {current.description ===
              "Default environment created from current ~/.claude/ configuration"
                ? t("defaultEnvDescription")
                : current.description}
            </p>
          )}
        </GlassCard>

        <GlassCard>
          <p className="text-sm text-white/60 mb-1">{t("totalEnvs")}</p>
          <p className="text-2xl font-bold">{environments.length}</p>
        </GlassCard>

        <GlassCard>
          <p className="text-sm text-white/60 mb-1">{t("healthStatus")}</p>
          {docLoading ? (
            <Spinner size="sm" />
          ) : report ? (
            <div className="flex items-center gap-2">
              <Badge variant={report.isHealthy ? "active" : "warning"}>
                {report.isHealthy ? tc("status.healthy") : t("issuesFound")}
              </Badge>
              <span className="text-sm text-white/60">
                {t("passedCount", { passed: report.passed, total: report.checks.length })}
              </span>
            </div>
          ) : (
            <p className="text-2xl font-bold">—</p>
          )}
        </GlassCard>
      </div>

      {/* System Info */}
      {info && (
        <GlassCard>
          <h3 className="text-sm font-medium text-white/70 mb-3">{t("systemInfo")}</h3>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-sm">
            <div>
              <span className="text-white/50">{t("baseDir")}</span>{" "}
              <span className="font-mono text-xs">{info.baseDir}</span>
            </div>
            <div>
              <span className="text-white/50">{t("claudeDir")}</span>{" "}
              <span className="font-mono text-xs">{info.claudeDir}</span>
            </div>
            <div className="flex items-center gap-2">
              <span className="text-white/50">{t("initialized")}</span>
              <Badge variant={info.isInitialized ? "active" : "disabled"}>
                {info.isInitialized ? tc("status.yes") : tc("status.no")}
              </Badge>
            </div>
            <div className="flex items-center gap-2">
              <span className="text-white/50">{t("claudeDirExists")}</span>
              <Badge variant={info.claudeDirExists ? "active" : "disabled"}>
                {info.claudeDirExists ? tc("status.yes") : tc("status.no")}
              </Badge>
            </div>
          </div>
        </GlassCard>
      )}

      {/* Quick Actions */}
      <GlassCard>
        <h3 className="text-sm font-medium text-white/70 mb-3">{t("quickActions")}</h3>
        <div className="flex flex-wrap gap-3">
          <Button variant="primary" onClick={() => navigate("/environments")}>
            {t("manageEnvs")}
          </Button>
          <Button onClick={() => navigate("/plugins")}>
            {t("viewPlugins")}
          </Button>
          <Button onClick={() => check()}>
            {t("runHealthCheck")}
          </Button>
        </div>
      </GlassCard>

      {/* Environments Overview */}
      {environments.length > 0 && (
        <GlassCard>
          <h3 className="text-sm font-medium text-white/70 mb-3">{t("environments")}</h3>
          <div className="space-y-2">
            {environments.map((env) => (
              <div
                key={env.id}
                className="flex items-center justify-between py-2 px-3 rounded-lg hover:bg-white/5"
              >
                <div className="flex items-center gap-3">
                  <span
                    className={`w-2 h-2 rounded-full ${env.isActive ? "bg-green-400" : "bg-white/30"}`}
                  />
                  <span className="font-medium">{env.name}</span>
                </div>
                <span className="text-xs text-white/50">
                  {new Date(env.updatedAt).toLocaleDateString()}
                </span>
              </div>
            ))}
          </div>
        </GlassCard>
      )}
    </div>
  );
}
