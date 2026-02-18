import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import LanguageDetector from "i18next-browser-languagedetector";

import zhCNCommon from "./locales/zh-CN/common.json";
import zhCNDashboard from "./locales/zh-CN/dashboard.json";
import zhCNEnv from "./locales/zh-CN/env.json";
import zhCNPlugin from "./locales/zh-CN/plugin.json";
import zhCNBackup from "./locales/zh-CN/backup.json";
import zhCNTemplate from "./locales/zh-CN/template.json";
import zhCNDoctor from "./locales/zh-CN/doctor.json";
import zhCNDiff from "./locales/zh-CN/diff.json";
import zhCNComponent from "./locales/zh-CN/component.json";

import enCommon from "./locales/en/common.json";
import enDashboard from "./locales/en/dashboard.json";
import enEnv from "./locales/en/env.json";
import enPlugin from "./locales/en/plugin.json";
import enBackup from "./locales/en/backup.json";
import enTemplate from "./locales/en/template.json";
import enDoctor from "./locales/en/doctor.json";
import enDiff from "./locales/en/diff.json";
import enComponent from "./locales/en/component.json";

const resources = {
  "zh-CN": {
    common: zhCNCommon,
    dashboard: zhCNDashboard,
    env: zhCNEnv,
    plugin: zhCNPlugin,
    backup: zhCNBackup,
    template: zhCNTemplate,
    doctor: zhCNDoctor,
    diff: zhCNDiff,
    component: zhCNComponent,
  },
  en: {
    common: enCommon,
    dashboard: enDashboard,
    env: enEnv,
    plugin: enPlugin,
    backup: enBackup,
    template: enTemplate,
    doctor: enDoctor,
    diff: enDiff,
    component: enComponent,
  },
};

i18n
  .use(LanguageDetector)
  .use(initReactI18next)
  .init({
    resources,
    fallbackLng: "en",
    defaultNS: "common",
    ns: ["common", "dashboard", "env", "plugin", "backup", "template", "doctor", "diff", "component"],
    detection: {
      order: ["localStorage", "navigator"],
      lookupLocalStorage: "ccenv-lang",
      caches: ["localStorage"],
    },
    interpolation: {
      escapeValue: false,
    },
  });

export default i18n;
