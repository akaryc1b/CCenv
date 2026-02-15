import { NavLink } from "react-router-dom";
import { useTranslation } from "react-i18next";
import LanguageSwitcher from "../../i18n/LanguageSwitcher";

const navItems = [
  { to: "/dashboard", labelKey: "nav.dashboard", icon: "📊" },
  { to: "/environments", labelKey: "nav.environments", icon: "🔄" },
  { to: "/plugins", labelKey: "nav.plugins", icon: "🧩" },
  { to: "/backup", labelKey: "nav.backup", icon: "💾" },
  { to: "/templates", labelKey: "nav.templates", icon: "📋" },
  { to: "/doctor", labelKey: "nav.doctor", icon: "🩺" },
  { to: "/diff", labelKey: "nav.diff", icon: "🔍" },
];

export default function Sidebar() {
  const { t } = useTranslation("common");

  return (
    <aside className="glass-sidebar w-56 flex flex-col py-6 shrink-0">
      <div className="px-5 mb-8">
        <h1 className="text-xl font-bold tracking-wide">
          <span className="opacity-60">cc</span>env
        </h1>
        <p className="text-xs text-white/50 mt-1">{t("app.subtitle")}</p>
      </div>

      <nav className="flex-1 flex flex-col gap-1 px-3">
        {navItems.map((item) => (
          <NavLink
            key={item.to}
            to={item.to}
            className={({ isActive }) =>
              `flex items-center gap-3 px-3 py-2.5 rounded-xl text-sm font-medium transition-all duration-200 ${
                isActive
                  ? "bg-white/20 text-white shadow-glass"
                  : "text-white/70 hover:bg-white/10 hover:text-white"
              }`
            }
          >
            <span className="text-base">{item.icon}</span>
            {t(item.labelKey)}
          </NavLink>
        ))}
      </nav>

      <div className="px-5 mt-auto space-y-3">
        <LanguageSwitcher />
        <div className="glass-card p-3 text-xs text-white/50">
          <p>{t("app.version")}</p>
        </div>
      </div>
    </aside>
  );
}
