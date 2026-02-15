import type { CheckResultDto } from "../../lib/commands";

interface CheckItemProps {
  check: CheckResultDto;
}

export default function CheckItem({ check }: CheckItemProps) {
  const icon = check.passed
    ? check.warning
      ? "⚠️"
      : "✅"
    : "❌";

  const borderColor = check.passed
    ? check.warning
      ? "border-yellow-400/30"
      : "border-green-400/30"
    : "border-red-400/30";

  const bgColor = check.passed
    ? check.warning
      ? "bg-yellow-500/10"
      : "bg-green-500/10"
    : "bg-red-500/10";

  return (
    <div className={`glass-card ${bgColor} ${borderColor} p-4 flex items-start gap-3`}>
      <span className="text-lg shrink-0">{icon}</span>
      <div className="min-w-0">
        <h4 className="font-medium text-sm">{check.name}</h4>
        <p className="text-xs text-white/60 mt-1">{check.message}</p>
      </div>
    </div>
  );
}
