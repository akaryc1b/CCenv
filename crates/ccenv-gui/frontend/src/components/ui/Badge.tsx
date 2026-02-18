import { ReactNode } from "react";

interface BadgeProps {
  variant?: "active" | "enabled" | "disabled" | "warning" | "info";
  children: ReactNode;
}

const variantStyles: Record<string, string> = {
  active: "bg-green-500/30 text-green-200 border-green-400/30",
  enabled: "bg-blue-500/30 text-blue-200 border-blue-400/30",
  disabled: "bg-gray-500/30 text-gray-300 border-gray-400/30",
  warning: "bg-yellow-500/30 text-yellow-200 border-yellow-400/30",
  info: "bg-indigo-500/30 text-indigo-200 border-indigo-400/30",
};

export default function Badge({ variant = "info", children }: BadgeProps) {
  return (
    <span
      className={`inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium border whitespace-nowrap ${variantStyles[variant]}`}
    >
      {children}
    </span>
  );
}
