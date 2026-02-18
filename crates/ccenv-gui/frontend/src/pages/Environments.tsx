import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useEnvironmentContext } from "../contexts/EnvironmentContext";
import { useToast } from "../components/ui/Toast";
import { extractErrorMessage } from "../lib/utils";
import EnvCard from "../components/env/EnvCard";
import EnvCreateModal from "../components/env/EnvCreateModal";
import Button from "../components/ui/Button";
import Modal from "../components/ui/Modal";
import Spinner from "../components/ui/Spinner";

export default function Environments() {
  const { environments, loading, error, create, switchTo, remove, rename, snapshot } =
    useEnvironmentContext();
  const { addToast } = useToast();
  const { t } = useTranslation("env");
  const { t: tc } = useTranslation("common");
  const [createOpen, setCreateOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<string | null>(null);
  const [renameTarget, setRenameTarget] = useState<string | null>(null);
  const [newName, setNewName] = useState("");
  const [switching, setSwitching] = useState<string | null>(null);

  const handleSwitch = async (name: string) => {
    setSwitching(name);
    try {
      await switchTo(name);
      addToast(t("switchedTo", { name }), "success");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    } finally {
      setSwitching(null);
    }
  };

  const handleDelete = async () => {
    if (!deleteTarget) return;
    try {
      await remove(deleteTarget);
      addToast(t("deleted", { name: deleteTarget }), "success");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
    setDeleteTarget(null);
  };

  const handleRename = async () => {
    if (!renameTarget || !newName.trim()) return;
    try {
      await rename(renameTarget, newName.trim());
      addToast(t("renamed", { name: newName.trim() }), "success");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
    setRenameTarget(null);
    setNewName("");
  };

  const handleCreate = async (
    name: string,
    from?: string,
    empty?: boolean,
    description?: string
  ) => {
    try {
      const env = await create(name, from, empty, description);
      addToast(t("created", { name }), "success");
      return env;
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
      throw e;
    }
  };

  const handleSnapshot = async () => {
    try {
      await snapshot();
      addToast(t("snapshotSaved"), "success");
    } catch (e: unknown) {
      addToast(extractErrorMessage(e), "error");
    }
  };

  if (loading) {
    return (
      <div className="flex items-center justify-center h-64">
        <Spinner size="lg" />
      </div>
    );
  }

  if (error) {
    return (
      <div className="glass-card p-6 bg-red-500/10 border-red-400/30">
        <p className="text-red-200">{error}</p>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <p className="text-sm text-white/60">{t("count", { count: environments.length })}</p>
        <div className="flex gap-3">
          <Button onClick={handleSnapshot}>{tc("action.snapshot")}</Button>
          <Button variant="primary" onClick={() => setCreateOpen(true)}>
            {tc("action.create")}
          </Button>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {environments.map((env) => (
          <EnvCard
            key={env.id}
            env={env}
            onSwitch={handleSwitch}
            onDelete={setDeleteTarget}
            onRename={(name) => {
              setRenameTarget(name);
              setNewName(name);
            }}
            switching={switching}
          />
        ))}
      </div>

      <EnvCreateModal
        isOpen={createOpen}
        onClose={() => setCreateOpen(false)}
        onCreate={handleCreate}
        existingEnvs={environments.map((e) => e.name)}
      />

      <Modal
        isOpen={!!deleteTarget}
        onClose={() => setDeleteTarget(null)}
        title={t("deleteConfirmTitle")}
        actions={
          <>
            <Button onClick={() => setDeleteTarget(null)}>{tc("action.cancel")}</Button>
            <Button variant="danger" onClick={handleDelete}>
              {tc("action.delete")}
            </Button>
          </>
        }
      >
        <p
          className="text-white/80"
          dangerouslySetInnerHTML={{ __html: t("deleteConfirmMessage", { name: deleteTarget }) }}
        />
      </Modal>

      <Modal
        isOpen={!!renameTarget}
        onClose={() => setRenameTarget(null)}
        title={t("renameTitle")}
        actions={
          <>
            <Button onClick={() => setRenameTarget(null)}>{tc("action.cancel")}</Button>
            <Button
              variant="primary"
              onClick={handleRename}
              disabled={!newName.trim() || newName === renameTarget}
            >
              {tc("action.rename")}
            </Button>
          </>
        }
      >
        <div>
          <label className="block text-sm text-white/70 mb-1">{t("newName")}</label>
          <input
            className="glass-input"
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
            autoFocus
          />
        </div>
      </Modal>
    </div>
  );
}
