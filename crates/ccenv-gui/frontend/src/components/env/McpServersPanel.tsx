import { useTranslation } from "react-i18next";
import { useMcpServers } from "../../hooks/useMcpServers";
import Spinner from "../ui/Spinner";

interface McpServersPanelProps {
  envName: string;
  onCopyClick?: () => void;
}

export default function McpServersPanel({ envName, onCopyClick }: McpServersPanelProps) {
  const { t } = useTranslation("component");
  const { servers, loading, error, toggle } = useMcpServers(envName);

  const handleToggle = async (serverName: string, isCurrentlyDisabled: boolean) => {
    try {
      await toggle(serverName, isCurrentlyDisabled); // enable if currently disabled
    } catch {
      // error is surfaced via hook state
    }
  };

  if (loading) {
    return (
      <div className="flex items-center justify-center h-24">
        <Spinner size="md" />
      </div>
    );
  }

  if (error) {
    return (
      <div className="text-red-400 text-sm">{error}</div>
    );
  }

  if (servers.length === 0) {
    return (
      <div className="text-center py-8">
        <p className="text-white/50">{t("noMcpServers", "No MCP servers configured")}</p>
        <p className="text-white/30 text-sm mt-1">{t("mcpConfigHint", "Configure MCP servers in .mcp.json")}</p>
      </div>
    );
  }

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between mb-3">
        <h3 className="text-sm font-medium text-white/70">
          {t("mcpServers", "MCP Servers")} ({servers.length})
        </h3>
        {onCopyClick && servers.length > 0 && (
          <button
            onClick={onCopyClick}
            className="text-xs text-sky-400 hover:text-sky-300 transition-colors"
          >
            {t("mcpCopyTo", "Copy To")}
          </button>
        )}
      </div>

      {servers.map((server) => (
        <div
          key={server.name}
          className={`flex items-center justify-between py-3 px-4 rounded-lg border ${
            server.isDisabled
              ? "bg-white/[0.02] border-white/[0.06]"
              : "bg-white/5 border-white/10"
          }`}
        >
          <div className="flex-1 min-w-0">
            <div className="flex items-center gap-2">
              <span
                className={`text-sm font-medium ${
                  server.isDisabled ? "text-white/40 line-through" : "text-white"
                }`}
              >
                {server.name}
              </span>
              {/* Server type badge */}
              <span
                className={`px-1.5 py-0.5 text-xs rounded font-mono ${
                  server.serverType === "stdio"
                    ? "bg-blue-900/30 text-blue-400 border border-blue-800/50"
                    : server.serverType === "sse"
                      ? "bg-purple-900/30 text-purple-400 border border-purple-800/50"
                      : "bg-orange-900/30 text-orange-400 border border-orange-800/50"
                }`}
              >
                {server.serverType}
              </span>
            </div>
            {/* Command or URL */}
            <p className="text-xs text-white/30 mt-1 truncate">
              {server.command || server.url || "(no command/url)"}
              {server.args.length > 0 && ` ${server.args.join(" ")}`}
            </p>
          </div>

          {/* Toggle switch */}
          <button
            onClick={() => handleToggle(server.name, server.isDisabled)}
            className={`relative inline-flex h-5 w-9 flex-shrink-0 items-center rounded-full transition-colors ${
              server.isDisabled
                ? "bg-white/20 hover:bg-white/30"
                : "bg-green-600 hover:bg-green-500"
            }`}
          >
            <span
              className={`inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform ${
                server.isDisabled ? "translate-x-1" : "translate-x-[18px]"
              }`}
            />
          </button>
        </div>
      ))}
    </div>
  );
}
