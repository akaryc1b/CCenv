import { useLocation } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { useEnvironmentContext } from "../../contexts/EnvironmentContext";

const pageTitleKeys: Record<string, [string, string]> = {
  "/dashboard": ["dashboard", "title"],
  "/environments": ["env", "title"],
  "/plugins": ["plugin", "title"],
  "/backup": ["backup", "title"],
  "/templates": ["template", "title"],
  "/doctor": ["doctor", "title"],
  "/diff": ["diff", "title"],
};

export default function Header() {
  const location = useLocation();
  const { t } = useTranslation();
  const { current } = useEnvironmentContext();
  const entry = pageTitleKeys[location.pathname];
  const title = entry ? t(entry[1], { ns: entry[0] }) : "ccenv";

  return (
    <header className="h-14 flex items-center justify-between px-6 border-b border-white/10 shrink-0">
      <h2 className="text-lg font-semibold">{title}</h2>
      {current && (
        <div className="flex items-center gap-2">
          <span className="w-2 h-2 rounded-full bg-green-400 animate-pulse" />
          <span className="text-sm text-white/80">{current.name}</span>
        </div>
      )}
    </header>
  );
}
