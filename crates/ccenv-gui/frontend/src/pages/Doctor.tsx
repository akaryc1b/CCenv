import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { useDoctor } from "../hooks/useDoctor";
import CheckItem from "../components/doctor/CheckItem";
import GlassCard from "../components/layout/GlassCard";
import Badge from "../components/ui/Badge";
import Button from "../components/ui/Button";
import Spinner from "../components/ui/Spinner";

export default function Doctor() {
  const { report, loading, error, check } = useDoctor();
  const { t } = useTranslation("doctor");
  const { t: tc } = useTranslation("common");

  useEffect(() => {
    check();
  }, [check]);

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-3">
          {report && (
            <Badge variant={report.isHealthy ? "active" : "warning"}>
              {report.isHealthy ? tc("status.healthy") : t("issuesFound")}
            </Badge>
          )}
          {report && (
            <span className="text-sm text-white/60">
              {t("passedStats", { passed: report.passed, warnings: report.warnings, failed: report.failed })}
            </span>
          )}
        </div>
        <Button variant="primary" onClick={check} disabled={loading}>
          {loading ? t("checking") : t("recheck")}
        </Button>
      </div>

      {loading && !report && (
        <div className="flex items-center justify-center h-64">
          <Spinner size="lg" />
        </div>
      )}

      {error && (
        <GlassCard className="bg-red-500/10 border-red-400/30">
          <p className="text-red-200">{error}</p>
        </GlassCard>
      )}

      {report && (
        <div className="space-y-3">
          {report.checks.map((check, i) => (
            <CheckItem key={i} check={check} />
          ))}
        </div>
      )}
    </div>
  );
}
