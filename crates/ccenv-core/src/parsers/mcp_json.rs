// .mcp.json parser — Read-only MCP server configuration parser
//
// Parses .mcp.json into a structured document listing MCP server entries.
// This parser is read-only; it never modifies the .mcp.json file.
// Disable/enable state is managed via settings.json (disabledMcpjsonServers).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// The parsed .mcp.json document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpDocument {
    /// The complete raw JSON object
    pub raw: serde_json::Value,
}

/// A single MCP server entry extracted from .mcp.json.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerEntry {
    pub name: String,
    /// Server type: "stdio", "sse", or "http"
    pub server_type: String,
    pub command: Option<String>,
    pub url: Option<String>,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
}

/// Parse a .mcp.json file from disk.
pub fn parse(path: &Path) -> std::io::Result<McpDocument> {
    let content = fs::read_to_string(path)?;
    parse_content(&content).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Parse .mcp.json content from a string.
pub fn parse_content(content: &str) -> std::result::Result<McpDocument, serde_json::Error> {
    let raw: serde_json::Value = serde_json::from_str(content)?;
    Ok(McpDocument { raw })
}

impl McpDocument {
    /// List all MCP server entries from the document.
    pub fn list_servers(&self) -> Vec<McpServerEntry> {
        let mut servers = Vec::new();

        let servers_obj = match self.raw.get("mcpServers").and_then(|v| v.as_object()) {
            Some(obj) => obj,
            None => return servers,
        };

        for (name, config) in servers_obj {
            let server_type = config
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("stdio")
                .to_string();

            let command = config
                .get("command")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let url = config
                .get("url")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let args = config
                .get("args")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            let env = config
                .get("env")
                .and_then(|v| v.as_object())
                .map(|obj| {
                    obj.iter()
                        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                        .collect()
                })
                .unwrap_or_default();

            servers.push(McpServerEntry {
                name: name.clone(),
                server_type,
                command,
                url,
                args,
                env,
            });
        }

        servers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_MCP_JSON: &str = r#"{
  "mcpServers": {
    "filesystem": {
      "type": "stdio",
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-filesystem", "/tmp"],
      "env": { "NODE_ENV": "production" }
    },
    "remote-api": {
      "type": "sse",
      "url": "http://localhost:3000/sse"
    },
    "http-server": {
      "type": "http",
      "url": "http://localhost:8080/mcp"
    }
  }
}"#;

    #[test]
    fn test_parse_mcp_json() {
        let doc = parse_content(SAMPLE_MCP_JSON).expect("parse failed");
        let servers = doc.list_servers();

        assert_eq!(servers.len(), 3);
    }

    #[test]
    fn test_stdio_server_entry() {
        let doc = parse_content(SAMPLE_MCP_JSON).expect("parse failed");
        let servers = doc.list_servers();

        let fs_server = servers.iter().find(|s| s.name == "filesystem").unwrap();
        assert_eq!(fs_server.server_type, "stdio");
        assert_eq!(fs_server.command, Some("npx".to_string()));
        assert!(fs_server.url.is_none());
        assert_eq!(fs_server.args.len(), 3);
        assert_eq!(fs_server.args[0], "-y");
        assert_eq!(
            fs_server.env.get("NODE_ENV"),
            Some(&"production".to_string())
        );
    }

    #[test]
    fn test_sse_server_entry() {
        let doc = parse_content(SAMPLE_MCP_JSON).expect("parse failed");
        let servers = doc.list_servers();

        let remote = servers.iter().find(|s| s.name == "remote-api").unwrap();
        assert_eq!(remote.server_type, "sse");
        assert!(remote.command.is_none());
        assert_eq!(
            remote.url,
            Some("http://localhost:3000/sse".to_string())
        );
        assert!(remote.args.is_empty());
        assert!(remote.env.is_empty());
    }

    #[test]
    fn test_http_server_entry() {
        let doc = parse_content(SAMPLE_MCP_JSON).expect("parse failed");
        let servers = doc.list_servers();

        let http = servers.iter().find(|s| s.name == "http-server").unwrap();
        assert_eq!(http.server_type, "http");
        assert_eq!(
            http.url,
            Some("http://localhost:8080/mcp".to_string())
        );
    }

    #[test]
    fn test_empty_mcp_servers() {
        let doc = parse_content(r#"{"mcpServers": {}}"#).expect("parse failed");
        assert!(doc.list_servers().is_empty());
    }

    #[test]
    fn test_missing_mcp_servers_key() {
        let doc = parse_content("{}").expect("parse failed");
        assert!(doc.list_servers().is_empty());
    }

    #[test]
    fn test_default_type_is_stdio() {
        let doc = parse_content(r#"{
            "mcpServers": {
                "no-type": {
                    "command": "echo"
                }
            }
        }"#)
        .expect("parse failed");

        let servers = doc.list_servers();
        assert_eq!(servers[0].server_type, "stdio");
    }

    #[test]
    fn test_parse_invalid_json() {
        let result = parse_content("not json");
        assert!(result.is_err());
    }
}
