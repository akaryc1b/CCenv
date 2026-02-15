import { useState } from "react";
import { useTranslation } from "react-i18next";
import Modal from "../ui/Modal";
import Button from "../ui/Button";
import type { EnvironmentDto } from "../../lib/commands";

interface EnvCreateModalProps {
  isOpen: boolean;
  onClose: () => void;
  onCreate: (name: string, from?: string, empty?: boolean, description?: string) => Promise<EnvironmentDto>;
  existingEnvs: string[];
}

export default function EnvCreateModal({
  isOpen,
  onClose,
  onCreate,
  existingEnvs,
}: EnvCreateModalProps) {
  const { t } = useTranslation("env");
  const { t: tc } = useTranslation("common");
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [fromEnv, setFromEnv] = useState("");
  const [empty, setEmpty] = useState(false);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async () => {
    if (!name.trim()) return;
    setSubmitting(true);
    try {
      await onCreate(
        name.trim(),
        fromEnv || undefined,
        empty,
        description.trim() || undefined
      );
      setName("");
      setDescription("");
      setFromEnv("");
      setEmpty(false);
      onClose();
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      title={t("createTitle")}
      actions={
        <>
          <Button onClick={onClose}>{tc("action.cancel")}</Button>
          <Button
            variant="primary"
            onClick={handleSubmit}
            disabled={!name.trim() || submitting}
          >
            {submitting ? t("creating") : tc("action.create")}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <div>
          <label className="block text-sm text-white/70 mb-1">{t("name")}</label>
          <input
            className="glass-input"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={t("namePlaceholder")}
            autoFocus
          />
        </div>
        <div>
          <label className="block text-sm text-white/70 mb-1">{t("description")}</label>
          <input
            className="glass-input"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder={t("descriptionPlaceholder")}
          />
        </div>
        <div>
          <label className="block text-sm text-white/70 mb-1">{t("cloneFrom")}</label>
          <select
            className="glass-input"
            value={fromEnv}
            onChange={(e) => {
              setFromEnv(e.target.value);
              if (e.target.value) setEmpty(false);
            }}
          >
            <option value="">{t("currentState")}</option>
            {existingEnvs.map((e) => (
              <option key={e} value={e}>
                {e}
              </option>
            ))}
          </select>
        </div>
        <label className="flex items-center gap-2 text-sm text-white/70">
          <input
            type="checkbox"
            checked={empty}
            onChange={(e) => {
              setEmpty(e.target.checked);
              if (e.target.checked) setFromEnv("");
            }}
            className="rounded"
          />
          {t("createEmpty")}
        </label>
      </div>
    </Modal>
  );
}
