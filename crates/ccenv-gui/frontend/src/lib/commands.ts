import { invoke } from "@tauri-apps/api/core";

// ── Type Definitions ────────────────────────────────────────────

export interface CommandError {
  message: string;
  code: string;
}

// Environment types
export interface EnvironmentDto {
  id: string;
  name: string;
  description: string | null;
  isActive: boolean;
  createdAt: string;
  updatedAt: string;
  lastUsedAt: string | null;
  storagePath: string;
  parentEnv: string | null;
}

export interface SwitchResultDto {
  fromEnv: string;
  toEnv: string;
  wasNoop: boolean;
  recoveryMsg: string | null;
}

// Plugin types
export interface PluginRecordDto {
  id: number;
  pluginId: string;
  envId: string;
  displayName: string;
  version: string | null;
  source: string | null;
  pluginType: string;
  status: string;
  claudeMdLines: number;
  hooksCount: number;
  skillsCount: number;
  commandsCount: number;
  agentsCount: number;
  priority: number;
}

export interface PluginInfoDto {
  pluginId: string;
  displayName: string;
  version: string | null;
  pluginType: string;
  status: string;
  detectionSources: string[];
  claudeMdLines: number;
  hooksCount: number;
  skillsCount: number;
  commandsCount: number;
  agentsCount: number;
  settingsKeys: string[];
}

export interface ScanResultDto {
  envName: string;
  pluginsFound: number;
  pluginsAdded: number;
  pluginsUpdated: number;
}

export interface SyncResultDto {
  envName: string;
  added: string[];
  removed: string[];
  updated: string[];
}

// System types
export interface SystemInfoDto {
  isInitialized: boolean;
  claudeDirExists: boolean;
  baseDir: string;
  claudeDir: string;
}

export interface CheckResultDto {
  name: string;
  passed: boolean;
  warning: boolean;
  message: string;
}

export interface DoctorReportDto {
  checks: CheckResultDto[];
  passed: number;
  failed: number;
  warnings: number;
  isHealthy: boolean;
}

// Diff types
export interface DiffResultDto {
  env1: string;
  env2: string;
  claudeMdDiff: ClaudeMdDiffDto | null;
  settingsDiff: TextDiffDto | null;
  fileDiffs: FileDiffDto[];
}

export interface ClaudeMdDiffDto {
  userLinesEnv1: number;
  userLinesEnv2: number;
  userContentChanged: boolean;
  pluginDiffs: PluginSectionDiffDto[];
}

export interface PluginSectionDiffDto {
  pluginId: string;
  linesEnv1: number | null;
  linesEnv2: number | null;
  changed: boolean;
}

export interface TextDiffDto {
  fileName: string;
  env1Size: number;
  env2Size: number;
  changed: boolean;
}

export type FileDiffDto =
  | { type: "OnlyIn"; env: string; path: string }
  | { type: "Changed"; path: string; size1: number; size2: number }
  | { type: "Same"; path: string };

// Backup types
export interface BackupResultDto {
  outputPath: string;
  filesCount: number;
  archiveSize: number;
}

export interface RestoreResultDto {
  filesRestored: number;
  filesSkipped: number;
}

export interface ExportResultDto {
  envName: string;
  outputPath: string;
  filesExported: number;
  archiveSize: number;
}

export interface ImportResultDto {
  envName: string;
  filesImported: number;
}

// Template types
export interface TemplateDto {
  name: string;
  description: string;
  hasClaudeMd: boolean;
  hasSettingsJson: boolean;
}

export interface ApplyResultDto {
  templateName: string;
  envName: string;
  filesWritten: number;
}

// ── Environment Commands ────────────────────────────────────────

export const listEnvironments = () =>
  invoke<EnvironmentDto[]>("list_environments");

export const getCurrentEnvironment = () =>
  invoke<EnvironmentDto>("get_current_environment");

export const createEnvironment = (
  name: string,
  from?: string,
  empty: boolean = false,
  description?: string
) =>
  invoke<EnvironmentDto>("create_environment", {
    name,
    from: from ?? null,
    empty,
    description: description ?? null,
  });

export const switchEnvironment = (name: string) =>
  invoke<SwitchResultDto>("switch_environment", { name });

export const deleteEnvironment = (name: string) =>
  invoke<void>("delete_environment", { name });

export const renameEnvironment = (oldName: string, newName: string) =>
  invoke<void>("rename_environment", { oldName, newName });

export const snapshotEnvironment = () =>
  invoke<EnvironmentDto>("snapshot_environment");

export const initCcenv = () => invoke<EnvironmentDto>("init_ccenv");

// ── Plugin Commands ─────────────────────────────────────────────

export const listPlugins = () =>
  invoke<PluginRecordDto[]>("list_plugins");

export const scanPlugins = () =>
  invoke<ScanResultDto>("scan_plugins");

export const getPluginInfo = (pluginId: string) =>
  invoke<PluginInfoDto>("plugin_info", { pluginId });

export const enablePlugin = (pluginId: string) =>
  invoke<void>("enable_plugin", { pluginId });

export const disablePlugin = (pluginId: string) =>
  invoke<void>("disable_plugin", { pluginId });

export const syncPlugins = () =>
  invoke<SyncResultDto>("sync_plugins");

// ── System Commands ─────────────────────────────────────────────

export const getSystemInfo = () =>
  invoke<SystemInfoDto>("get_system_info");

export const runDoctor = () =>
  invoke<DoctorReportDto>("run_doctor");

export const diffEnvironments = (env1: string, env2: string) =>
  invoke<DiffResultDto>("diff_environments", { env1, env2 });

// ── Backup Commands ─────────────────────────────────────────────

export const backupClaudeDir = (outputPath: string) =>
  invoke<BackupResultDto>("backup_claude_dir", { outputPath });

export const restoreClaudeDir = (archivePath: string) =>
  invoke<RestoreResultDto>("restore_claude_dir", { archivePath });

export const exportEnvironment = (envName: string, outputPath: string) =>
  invoke<ExportResultDto>("export_environment", { envName, outputPath });

export const importEnvironment = (archivePath: string, nameOverride?: string) =>
  invoke<ImportResultDto>("import_environment", {
    archivePath,
    nameOverride: nameOverride ?? null,
  });

// ── Template Commands ───────────────────────────────────────────

export const listTemplatesCmd = () =>
  invoke<TemplateDto[]>("list_templates");

export const applyTemplate = (envName: string, templateName: string) =>
  invoke<ApplyResultDto>("apply_template", { envName, templateName });
