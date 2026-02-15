import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listTemplatesCmd, applyTemplate, type TemplateDto } from "../lib/commands";
import { useEnvironmentContext } from "../contexts/EnvironmentContext";
import { useToast } from "../components/ui/Toast";
import { extractErrorMessage } from "../lib/utils";
import GlassCard from "../components/layout/GlassCard";
import Badge from "../components/ui/Badge";
import Button from "../components/ui/Button";
import Modal from "../components/ui/Modal";
import Spinner from "../components/ui/Spinner";

export default function Templates() {
  const [templates, setTemplates] = useState<TemplateDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [applyTarget, setApplyTarget] = useState<string | null>(null);
  const [envName, setEnvName] = useState("");
  const [applying, setApplying] = useState(false);
  const { environments } = useEnvironmentContext();
  const { addToast } = useToast();
  const { t } = useTranslation("template");
  const { t: tc } = useTranslation("common");

  useEffect(() => {
    listTemplatesCmd()
      .then(setTemplates)
      .catch((e: unknown) => addToast(extractErrorMessage(e), "error"))
      .finally(() => setLoading(false));
  }, [addToast]);

  const handleApply = async () => {
    if (!applyTarget || !envName.trim()) return;
    setApplying(true);
    try {
      const res = await applyTemplate(envName.trim(), applyTarget);
      addToast(t("applySuccess", { template: res.templateName, env: res.envName, count: res.filesWritten }), "success");
      setApplyTarget(null);
      setEnvName("");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setApplying(false);
    }
  };

  if (loading) {
    return (
      <div className="flex items-center justify-center h-64">
        <Spinner size="lg" />
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {templates.map((tpl) => (
          <GlassCard key={tpl.name}>
            <h3 className="font-semibold text-base mb-2 capitalize">{tpl.name}</h3>
            <p className="text-sm text-white/60 mb-3">{tpl.description}</p>
            <div className="flex gap-2 mb-4">
              {tpl.hasClaudeMd && <Badge variant="info">CLAUDE.md</Badge>}
              {tpl.hasSettingsJson && <Badge variant="info">settings.json</Badge>}
            </div>
            <Button
              variant="primary"
              size="sm"
              onClick={() => setApplyTarget(tpl.name)}
            >
              {tc("action.apply")}
            </Button>
          </GlassCard>
        ))}
      </div>

      <Modal
        isOpen={!!applyTarget}
        onClose={() => setApplyTarget(null)}
        title={t("applyTemplate", { name: applyTarget })}
        actions={
          <>
            <Button onClick={() => setApplyTarget(null)}>{tc("action.cancel")}</Button>
            <Button
              variant="primary"
              onClick={handleApply}
              disabled={!envName.trim() || applying}
            >
              {applying ? t("applying") : tc("action.apply")}
            </Button>
          </>
        }
      >
        <div>
          <label className="block text-sm text-white/70 mb-1">{t("targetEnv")}</label>
          <select
            className="glass-input"
            value={envName}
            onChange={(e) => setEnvName(e.target.value)}
          >
            <option value="">{t("selectEnv")}</option>
            {environments.map((env) => (
              <option key={env.id} value={env.name}>
                {env.name}
              </option>
            ))}
          </select>
        </div>
      </Modal>
    </div>
  );
}
