import { useEffect, useState, useCallback } from "react";
import { useTranslation } from "react-i18next";
import {
  listTemplatesCmd,
  applyTemplate,
  createTemplateCmd,
  updateTemplateCmd,
  deleteTemplateCmd,
  type TemplateDto,
  type CreateTemplateInput,
  type UpdateTemplateInput,
} from "../lib/commands";
import { useEnvironmentContext } from "../contexts/EnvironmentContext";
import { useToast } from "../components/ui/Toast";
import { extractErrorMessage } from "../lib/utils";
import GlassCard from "../components/layout/GlassCard";
import Badge from "../components/ui/Badge";
import Button from "../components/ui/Button";
import Modal from "../components/ui/Modal";
import Spinner from "../components/ui/Spinner";
import TemplateFormModal from "../components/template/TemplateFormModal";

export default function Templates() {
  const [templates, setTemplates] = useState<TemplateDto[]>([]);
  const [loading, setLoading] = useState(true);
  const { environments } = useEnvironmentContext();
  const { addToast } = useToast();
  const { t } = useTranslation("template");
  const { t: tc } = useTranslation("common");

  // Apply modal state
  const [applyTarget, setApplyTarget] = useState<string | null>(null);
  const [envName, setEnvName] = useState("");
  const [applying, setApplying] = useState(false);

  // Form modal state (create / edit / clone)
  const [formOpen, setFormOpen] = useState(false);
  const [formTarget, setFormTarget] = useState<TemplateDto | null>(null);
  const [formIsClone, setFormIsClone] = useState(false);

  // Delete confirmation state
  const [deleteTarget, setDeleteTarget] = useState<string | null>(null);
  const [deleting, setDeleting] = useState(false);

  const refreshTemplates = useCallback(() => {
    listTemplatesCmd()
      .then(setTemplates)
      .catch((e: unknown) => addToast(extractErrorMessage(e), "error"))
      .finally(() => setLoading(false));
  }, [addToast]);

  useEffect(() => {
    refreshTemplates();
  }, [refreshTemplates]);

  // ── Actions ────────────────────────────────────────────────────

  const handleApply = async () => {
    if (!applyTarget || !envName.trim()) return;
    setApplying(true);
    try {
      const res = await applyTemplate(envName.trim(), applyTarget);
      addToast(
        t("applySuccess", {
          template: res.templateName,
          env: res.envName,
          count: res.filesWritten,
        }),
        "success"
      );
      setApplyTarget(null);
      setEnvName("");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setApplying(false);
    }
  };

  const handleCreate = async (input: CreateTemplateInput) => {
    try {
      await createTemplateCmd(input);
      addToast(t("createSuccess", { name: input.name }), "success");
      refreshTemplates();
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
      throw e;
    }
  };

  const handleUpdate = async (name: string, input: UpdateTemplateInput) => {
    try {
      await updateTemplateCmd(name, input);
      addToast(t("updateSuccess", { name }), "success");
      refreshTemplates();
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
      throw e;
    }
  };

  const handleDelete = async () => {
    if (!deleteTarget) return;
    setDeleting(true);
    try {
      await deleteTemplateCmd(deleteTarget);
      addToast(t("deleteSuccess", { name: deleteTarget }), "success");
      setDeleteTarget(null);
      refreshTemplates();
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setDeleting(false);
    }
  };

  const openCreate = () => {
    setFormTarget(null);
    setFormIsClone(false);
    setFormOpen(true);
  };

  const openEdit = (tpl: TemplateDto) => {
    setFormTarget(tpl);
    setFormIsClone(false);
    setFormOpen(true);
  };

  const openClone = (tpl: TemplateDto) => {
    setFormTarget(tpl);
    setFormIsClone(true);
    setFormOpen(true);
  };

  // ── Render ─────────────────────────────────────────────────────

  if (loading) {
    return (
      <div className="flex items-center justify-center h-64">
        <Spinner size="lg" />
      </div>
    );
  }

  const existingNames = templates.map((t) => t.name);

  return (
    <div className="space-y-6">
      {/* Header with create button */}
      <div className="flex items-center justify-end">
        <Button variant="primary" size="sm" onClick={openCreate}>
          + {t("createTemplate")}
        </Button>
      </div>

      {/* Template cards grid */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {templates.map((tpl) => (
          <GlassCard key={tpl.name}>
            <div className="flex items-start justify-between mb-2">
              <h3 className="font-semibold text-base capitalize">
                {tpl.name}
              </h3>
              <Badge variant={tpl.isBuiltin ? "info" : "active"}>
                {tpl.isBuiltin ? t("builtin") : t("custom")}
              </Badge>
            </div>
            <p className="text-sm text-white/60 mb-3">{tpl.description}</p>
            <div className="flex gap-2 mb-4">
              {tpl.hasClaudeMd && <Badge variant="info">CLAUDE.md</Badge>}
              {tpl.hasSettingsJson && (
                <Badge variant="info">settings.json</Badge>
              )}
            </div>
            {/* grid cols match button count; update if buttons change */}
            <div className={`grid ${tpl.isBuiltin ? 'grid-cols-2' : 'grid-cols-3'} gap-1.5 mt-auto pt-2 border-t border-white/10`}>
              <Button
                variant="primary"
                size="sm"
                className="!px-2 truncate"
                onClick={() => setApplyTarget(tpl.name)}
              >
                {tc("action.apply")}
              </Button>
              {tpl.isBuiltin ? (
                <Button size="sm" className="!px-2 truncate" onClick={() => openClone(tpl)}>
                  {tc("action.clone")}
                </Button>
              ) : (
                <>
                  <Button size="sm" className="!px-2 truncate" onClick={() => openEdit(tpl)}>
                    {tc("action.edit")}
                  </Button>
                  <Button
                    variant="danger"
                    size="sm"
                    className="!px-2 truncate"
                    onClick={() => setDeleteTarget(tpl.name)}
                  >
                    {tc("action.delete")}
                  </Button>
                </>
              )}
            </div>
          </GlassCard>
        ))}
      </div>

      {/* Apply modal */}
      <Modal
        isOpen={!!applyTarget}
        onClose={() => setApplyTarget(null)}
        title={t("applyTemplate", { name: applyTarget })}
        actions={
          <>
            <Button onClick={() => setApplyTarget(null)}>
              {tc("action.cancel")}
            </Button>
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
          <label className="block text-sm text-white/70 mb-1">
            {t("targetEnv")}
          </label>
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

      {/* Delete confirmation modal */}
      <Modal
        isOpen={!!deleteTarget}
        onClose={() => setDeleteTarget(null)}
        title={t("deleteTemplate")}
        actions={
          <>
            <Button onClick={() => setDeleteTarget(null)}>
              {tc("action.cancel")}
            </Button>
            <Button
              variant="danger"
              onClick={handleDelete}
              disabled={deleting}
            >
              {deleting ? t("deleting") : tc("action.delete")}
            </Button>
          </>
        }
      >
        <p className="text-sm text-white/70">
          {t("deleteConfirm", { name: deleteTarget })}
        </p>
      </Modal>

      {/* Create / Edit / Clone form modal */}
      <TemplateFormModal
        isOpen={formOpen}
        onClose={() => setFormOpen(false)}
        editTarget={formTarget}
        isClone={formIsClone}
        existingNames={existingNames}
        onSave={handleCreate}
        onUpdate={handleUpdate}
      />
    </div>
  );
}
