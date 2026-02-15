import { useTranslation } from "react-i18next";

const languages = [
  { code: "zh-CN", label: "中文" },
  { code: "en", label: "English" },
];

export default function LanguageSwitcher() {
  const { i18n } = useTranslation();

  return (
    <select
      value={i18n.language}
      onChange={(e) => i18n.changeLanguage(e.target.value)}
      className="glass-input text-xs py-1.5 px-2 bg-white/10 border border-white/20 rounded-lg
                 text-white/80 cursor-pointer outline-none appearance-none
                 hover:bg-white/15 transition-colors"
    >
      {languages.map((lang) => (
        <option key={lang.code} value={lang.code} className="bg-gray-800 text-white">
          {lang.label}
        </option>
      ))}
    </select>
  );
}
