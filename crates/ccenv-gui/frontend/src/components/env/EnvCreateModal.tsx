import { useState } from "react";
import { useTranslation } from "react-i18next";
import Modal from "../ui/Modal";
import Button from "../ui/Button";
import type { EnvironmentDto } from "../../lib/commands";

const NAME_REGEX = /^[a-zA-Z0-9][a-zA-Z0-9_-]*$/;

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
  const [nameError, setNameError] = useState<string | null>(null);

  const validateName = (value: string): boolean => {
    if (!value.trim()) {
      setNameError(null);
      return false;
    }
    if (!NAME_REGEX.test(value)) {
      setNameError(t("nameInvalid"));
      return false;
    }
    if (existingEnvs.includes(value)) {
      setNameError(t("nameDuplicate"));
      return false;
    }
    setNameError(null);
    return true;
  };

  const handleNameChange = (value: string) => {
    setName(value);
    if (value.trim()) validateName(value);
    else setNameError(null);
  };

  const handleSubmit = async () => {
    if (!name.trim() || !validateName(name.trim())) return;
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
      setNameError(null);
      onClose();
    } catch {
      // Error already displayed as toast by onCreate caller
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
            disabled={!name.trim() || !!nameError || submitting}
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
            className={`glass-input ${nameError ? "border-red-400/50" : ""}`}
            value={name}
            onChange={(e) => handleNameChange(e.target.value)}
            placeholder={t("namePlaceholder")}
            autoFocus
          />
          {nameError && (
            <p className="text-xs text-red-400 mt-1">{nameError}</p>
          )}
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
