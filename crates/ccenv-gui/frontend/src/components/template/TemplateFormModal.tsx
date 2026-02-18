import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import Modal from "../ui/Modal";
import Button from "../ui/Button";
import type {
  TemplateDto,
  TemplateDetailDto,
  CreateTemplateInput,
  UpdateTemplateInput,
} from "../../lib/commands";
import { getTemplateCmd } from "../../lib/commands";
import Spinner from "../ui/Spinner";

const BUILTIN_NAMES = ["minimal", "developer", "clean"];
const NAME_REGEX = /^[a-zA-Z0-9][a-zA-Z0-9_-]*$/;

interface TemplateFormModalProps {
  isOpen: boolean;
  onClose: () => void;
  /** null = create mode, TemplateDto = edit/clone mode */
  editTarget: TemplateDto | null;
  /** If true, we're cloning (prefill but force new name) */
  isClone?: boolean;
  existingNames: string[];
  onSave: (input: CreateTemplateInput) => Promise<void>;
  onUpdate: (name: string, input: UpdateTemplateInput) => Promise<void>;
}

export default function TemplateFormModal({
  isOpen,
  onClose,
  editTarget,
  isClone = false,
  existingNames,
  onSave,
  onUpdate,
}: TemplateFormModalProps) {
  const { t } = useTranslation("template");
  const { t: tc } = useTranslation("common");

  const isEdit = editTarget !== null && !isClone;

  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [claudeMd, setClaudeMd] = useState("");
  const [settingsJson, setSettingsJson] = useState("");
  const [saving, setSaving] = useState(false);
  const [loading, setLoading] = useState(false);

  // Validation
  const [nameError, setNameError] = useState<string | null>(null);
  const [jsonError, setJsonError] = useState<string | null>(null);

  // Load detail when editing/cloning
  useEffect(() => {
    if (!isOpen || !editTarget) {
      return;
    }

    setLoading(true);
    getTemplateCmd(editTarget.name)
      .then((detail: TemplateDetailDto) => {
        if (isClone) {
          setName("");
        } else {
          setName(detail.name);
        }
        setDescription(detail.description);
        setClaudeMd(detail.claudeMdContent ?? "");
        setSettingsJson(detail.settingsJsonContent ?? "");
      })
      .catch(() => {
        // Fallback to summary data
        if (!isClone) setName(editTarget.name);
        setDescription(editTarget.description);
      })
      .finally(() => setLoading(false));
  }, [isOpen, editTarget, isClone]);

  // Reset form when closed
  useEffect(() => {
    if (!isOpen) {
      setName("");
      setDescription("");
      setClaudeMd("");
      setSettingsJson("");
      setNameError(null);
      setJsonError(null);
      setSaving(false);
      setLoading(false);
    }
  }, [isOpen]);

  // Validate name in real-time
  const validateName = (value: string) => {
    if (!value.trim()) {
      setNameError(t("nameRequired"));
      return false;
    }
    if (!NAME_REGEX.test(value)) {
      setNameError(t("nameInvalid"));
      return false;
    }
    if (BUILTIN_NAMES.includes(value)) {
      setNameError(t("nameReserved"));
      return false;
    }
    if (!isEdit && existingNames.includes(value)) {
      setNameError(t("nameDuplicate"));
      return false;
    }
    setNameError(null);
    return true;
  };

  // Validate JSON in real-time
  const validateJson = (value: string) => {
    if (!value.trim()) {
      setJsonError(null);
      return true;
    }
    try {
      JSON.parse(value);
      setJsonError(null);
      return true;
    } catch {
      setJsonError(t("invalidJson"));
      return false;
    }
  };

  const handleNameChange = (value: string) => {
    setName(value);
    if (value) validateName(value);
    else setNameError(null);
  };

  const handleSettingsChange = (value: string) => {
    setSettingsJson(value);
    validateJson(value);
  };

  const handleFormatJson = () => {
    if (!settingsJson.trim()) return;
    try {
      const parsed = JSON.parse(settingsJson);
      const formatted = JSON.stringify(parsed, null, 2);
      setSettingsJson(formatted);
      setJsonError(null);
    } catch {
      // JSON invalid — validation already shows error
    }
  };

  const handleSubmit = async () => {
    const nameValid = isEdit || validateName(name);
    const jsonValid = validateJson(settingsJson);
    if (!nameValid || !jsonValid) return;

    setSaving(true);
    try {
      if (isEdit && editTarget) {
        await onUpdate(editTarget.name, {
          description: description || undefined,
          claudeMd: claudeMd ? claudeMd : null,
          settingsJson: settingsJson ? settingsJson : null,
        });
      } else {
        await onSave({
          name: name.trim(),
          description: description.trim(),
          claudeMd: claudeMd.trim() || null,
          settingsJson: settingsJson.trim() || null,
        });
      }
      onClose();
    } catch {
      // Error already displayed as toast by onSave/onUpdate callers
    } finally {
      setSaving(false);
    }
  };

  const title = isEdit
    ? t("editTemplate", { name: editTarget?.name })
    : isClone
      ? t("cloneTemplate", { name: editTarget?.name })
      : t("createTemplate");

  const canSubmit =
    !saving &&
    !loading &&
    (isEdit || (name.trim() && !nameError)) &&
    !jsonError;

  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      title={title}
      actions={
        <>
          <Button onClick={onClose}>{tc("action.cancel")}</Button>
          <Button
            variant="primary"
            onClick={handleSubmit}
            disabled={!canSubmit}
          >
            {saving ? t("saving") : isEdit ? tc("action.save") : tc("action.create")}
          </Button>
        </>
      }
    >
      {loading ? (
        <div className="flex justify-center py-8">
          <Spinner size="md" />
        </div>
      ) : (
        <div className="space-y-4">
          {/* Name field */}
          <div>
            <label className="block text-sm text-white/70 mb-1">
              {t("templateName")}
            </label>
            <input
              type="text"
              className={`glass-input w-full px-3 py-2 text-sm ${nameError ? "border-red-400/50" : ""}`}
              placeholder={t("templateNamePlaceholder")}
              value={name}
              onChange={(e) => handleNameChange(e.target.value)}
              disabled={isEdit}
              maxLength={64}
            />
            {nameError && (
              <p className="text-xs text-red-400 mt-1">{nameError}</p>
            )}
          </div>

          {/* Description field */}
          <div>
            <label className="block text-sm text-white/70 mb-1">
              {t("templateDescription")}
            </label>
            <input
              type="text"
              className="glass-input w-full px-3 py-2 text-sm"
              placeholder={t("templateDescriptionPlaceholder")}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
            />
          </div>

          {/* CLAUDE.md content */}
          <div>
            <label className="block text-sm text-white/70 mb-1">
              {t("claudeMdContent")}
            </label>
            <textarea
              className="glass-input w-full px-3 py-2 text-sm font-mono min-h-[120px] resize-y"
              placeholder={t("claudeMdPlaceholder")}
              value={claudeMd}
              onChange={(e) => setClaudeMd(e.target.value)}
            />
          </div>

          {/* settings.json content */}
          <div>
            <div className="flex items-center justify-between mb-1">
              <label className="text-sm text-white/70">
                {t("settingsJsonContent")}
              </label>
              <button
                type="button"
                className="text-xs text-blue-400 hover:text-blue-300 transition-colors disabled:text-white/30 disabled:cursor-not-allowed"
                onClick={handleFormatJson}
                disabled={!settingsJson.trim() || !!jsonError}
              >
                {t("formatJson")}
              </button>
            </div>
            <textarea
              className={`glass-input w-full px-3 py-2 text-sm font-mono min-h-[80px] resize-y ${jsonError ? "border-red-400/50" : ""}`}
              placeholder={t("settingsJsonPlaceholder")}
              value={settingsJson}
              onChange={(e) => handleSettingsChange(e.target.value)}
            />
            {jsonError && (
              <p className="text-xs text-red-400 mt-1">{jsonError}</p>
            )}
          </div>
        </div>
      )}
    </Modal>
  );
}
