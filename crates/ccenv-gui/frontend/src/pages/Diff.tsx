import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useEnvironmentContext } from "../contexts/EnvironmentContext";
import { useToast } from "../components/ui/Toast";
import { diffEnvironments, type DiffResultDto } from "../lib/commands";
import { extractErrorMessage } from "../lib/utils";
import GlassCard from "../components/layout/GlassCard";
import Badge from "../components/ui/Badge";
import Button from "../components/ui/Button";
import Spinner from "../components/ui/Spinner";

export default function Diff() {
  const { environments } = useEnvironmentContext();
  const { addToast } = useToast();
  const { t } = useTranslation("diff");
  const { t: tc } = useTranslation("common");
  const [env1, setEnv1] = useState("");
  const [env2, setEnv2] = useState("");
  const [result, setResult] = useState<DiffResultDto | null>(null);
  const [loading, setLoading] = useState(false);

  const handleDiff = async () => {
    if (!env1 || !env2 || env1 === env2) return;
    setLoading(true);
    try {
      const res = await diffEnvironments(env1, env2);
      setResult(res);
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="space-y-6">
      {/* Selector */}
      <GlassCard>
        <div className="flex items-end gap-4">
          <div className="flex-1">
            <label className="block text-sm text-white/70 mb-1">{t("env1")}</label>
            <select
              className="glass-input"
              value={env1}
              onChange={(e) => setEnv1(e.target.value)}
            >
              <option value="">{t("select")}</option>
              {environments.map((env) => (
                <option key={env.id} value={env.name}>
                  {env.name}
                </option>
              ))}
            </select>
          </div>
          <span className="text-white/40 pb-2">{t("vs")}</span>
          <div className="flex-1">
            <label className="block text-sm text-white/70 mb-1">{t("env2")}</label>
            <select
              className="glass-input"
              value={env2}
              onChange={(e) => setEnv2(e.target.value)}
            >
              <option value="">{t("select")}</option>
              {environments.map((env) => (
                <option key={env.id} value={env.name}>
                  {env.name}
                </option>
              ))}
            </select>
          </div>
          <Button
            variant="primary"
            onClick={handleDiff}
            disabled={!env1 || !env2 || env1 === env2 || loading}
          >
            {loading ? <Spinner size="sm" /> : tc("action.compare")}
          </Button>
        </div>
      </GlassCard>

      {/* Results */}
      {result && (
        <div className="space-y-4">
          {result.claudeMdDiff && (
            <GlassCard>
              <h3 className="font-semibold mb-3">CLAUDE.md</h3>
              <div className="flex items-center gap-3 mb-3">
                <Badge variant={result.claudeMdDiff.userContentChanged ? "warning" : "active"}>
                  {result.claudeMdDiff.userContentChanged ? tc("status.changed") : tc("status.same")}
                </Badge>
                <span className="text-sm text-white/60">
                  {t("linesVs", { lines1: result.claudeMdDiff.userLinesEnv1, lines2: result.claudeMdDiff.userLinesEnv2 })}
                </span>
              </div>
              {result.claudeMdDiff.pluginDiffs.length > 0 && (
                <div className="space-y-2">
                  <h4 className="text-sm text-white/70">{t("pluginSections")}</h4>
                  {result.claudeMdDiff.pluginDiffs.map((pd) => (
                    <div
                      key={pd.pluginId}
                      className="flex items-center justify-between py-1 px-2 rounded bg-white/5"
                    >
                      <span className="text-sm font-mono">{pd.pluginId}</span>
                      <Badge variant={pd.changed ? "warning" : "active"}>
                        {pd.changed ? t("different") : tc("status.same")}
                      </Badge>
                    </div>
                  ))}
                </div>
              )}
            </GlassCard>
          )}

          {result.settingsDiff && (
            <GlassCard>
              <h3 className="font-semibold mb-2">{result.settingsDiff.fileName}</h3>
              <div className="flex items-center gap-3">
                <Badge variant={result.settingsDiff.changed ? "warning" : "active"}>
                  {result.settingsDiff.changed ? tc("status.changed") : tc("status.same")}
                </Badge>
                <span className="text-sm text-white/60">
                  {t("bytesVs", { size1: result.settingsDiff.env1Size, size2: result.settingsDiff.env2Size })}
                </span>
              </div>
            </GlassCard>
          )}

          {result.fileDiffs.length > 0 && (
            <GlassCard>
              <h3 className="font-semibold mb-3">{t("files")}</h3>
              <div className="space-y-1">
                {result.fileDiffs.map((fd, i) => (
                  <div
                    key={i}
                    className="flex items-center justify-between py-1.5 px-2 rounded bg-white/5 text-sm"
                  >
                    <span className="font-mono text-xs">{fd.path}</span>
                    <Badge
                      variant={
                        fd.type === "Same"
                          ? "active"
                          : fd.type === "OnlyIn"
                            ? "info"
                            : "warning"
                      }
                    >
                      {fd.type === "OnlyIn"
                        ? t("onlyIn", { env: fd.env })
                        : fd.type === "Changed"
                          ? tc("status.changed")
                          : tc("status.same")}
                    </Badge>
                  </div>
                ))}
              </div>
            </GlassCard>
          )}
        </div>
      )}
    </div>
  );
}
