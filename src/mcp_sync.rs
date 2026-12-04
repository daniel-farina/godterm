use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerSpec {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncInventory {
    pub servers: BTreeMap<String, Vec<String>>,
    pub skills: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncAction {
    pub harness: String,
    pub path: String,
    pub added_servers: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncReport {
    pub dry_run: bool,
    pub discovered_servers: Vec<String>,
    pub actions: Vec<SyncAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetFmt {
    McpServersJson,
    OpenCodeJson,
    TomlMcpServers,
}

struct Target {
    harness: &'static str,
    rel_path: &'static str,
    fmt: TargetFmt,
}

const TARGETS: &[Target] = &[
    Target {
        harness: "claude",
        rel_path: ".claude.json",
        fmt: TargetFmt::McpServersJson,
    },
    Target {
        harness: "cursor",
        rel_path: ".cursor/mcp.json",
        fmt: TargetFmt::McpServersJson,
    },
    Target {
        harness: "antigravity",
        rel_path: ".gemini/antigravity/mcp_config.json",
        fmt: TargetFmt::McpServersJson,
    },
    Target {
        harness: "codex",
        rel_path: ".codex/config.toml",
        fmt: TargetFmt::TomlMcpServers,
    },
    Target {
        harness: "grok",
        rel_path: ".grok/config.toml",
        fmt: TargetFmt::TomlMcpServers,
    },
    Target {
        harness: "opencode",
        rel_path: ".config/opencode/opencode.json",
        fmt: TargetFmt::OpenCodeJson,
    },
];

fn is_internal_godterm(name: &str) -> bool {
    name.eq_ignore_ascii_case("godterm")
}

fn parse_json_server(v: &Value) -> Option<McpServerSpec> {
    let obj = v.as_object()?;
    let command = if let Some(c) = obj.get("command").and_then(Value::as_str) {
        c.to_string()
    } else if let Some(arr) = obj.get("command").and_then(Value::as_array) {
        arr.first()?.as_str()?.to_string()
    } else {
        return None;
    };
    let args = if let Some(arr) = obj.get("args").and_then(Value::as_array) {
        arr.iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    } else if let Some(arr) = obj.get("command").and_then(Value::as_array) {
        arr.iter()
            .skip(1)
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    } else {
        Vec::new()
    };
    let mut env = BTreeMap::new();
    let env_val = obj.get("env").or_else(|| obj.get("environment"));
    if let Some(eo) = env_val.and_then(Value::as_object) {
        for (k, v) in eo {
            if let Some(s) = v.as_str() {
                env.insert(k.clone(), s.to_string());
            }
        }
    }
    Some(McpServerSpec { command, args, env })
}

fn read_target_servers(path: &Path, fmt: TargetFmt) -> BTreeMap<String, McpServerSpec> {
    let mut out = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return out;
    };
    match fmt {
        TargetFmt::McpServersJson => {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(map) = v.get("mcpServers").and_then(Value::as_object) {
                    for (k, val) in map {
                        if is_internal_godterm(k) {
                            continue;
                        }
                        if let Some(spec) = parse_json_server(val) {
                            out.insert(k.clone(), spec);
                        }
                    }
                }
            }
        }
        TargetFmt::OpenCodeJson => {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(map) = v
                    .get("mcp")
                    .and_then(|m| m.get("servers"))
                    .and_then(Value::as_object)
                {
                    for (k, val) in map {
                        if is_internal_godterm(k) {
                            continue;
                        }
                        if let Some(spec) = parse_json_server(val) {
                            out.insert(k.clone(), spec);
                        }
                    }
                }
            }
        }
        TargetFmt::TomlMcpServers => {
            if let Ok(doc) = text.parse::<toml_edit::DocumentMut>() {
                if let Some(tbl) = doc.get("mcp_servers").and_then(|i| i.as_table()) {
                    for (k, item) in tbl.iter() {
                        if is_internal_godterm(k) {
                            continue;
                        }
                        let Some(st) = item.as_table() else { continue };
                        let Some(cmd) = st.get("command").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        let args: Vec<String> = st
                            .get("args")
                            .and_then(|v| v.as_array())
                            .map(|a| {
                                a.iter()
                                    .filter_map(|x| x.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let mut env = BTreeMap::new();
                        if let Some(et) = st.get("env").and_then(|v| v.as_inline_table()) {
                            for (ek, ev) in et.iter() {
                                if let Some(s) = ev.as_str() {
                                    env.insert(ek.to_string(), s.to_string());
                                }
                            }
                        } else if let Some(et) = st.get("env").and_then(|v| v.as_table()) {
                            for (ek, ev) in et.iter() {
                                if let Some(s) = ev.as_str() {
                                    env.insert(ek.to_string(), s.to_string());
                                }
                            }
                        }
                        out.insert(
                            k.to_string(),
                            McpServerSpec {
                                command: cmd.to_string(),
                                args,
                                env,
                            },
                        );
                    }
                }
            }
        }
    }
    out
}

fn discover_skills(home: &Path) -> Vec<String> {
    let mut names = BTreeSet::new();
    for rel in [".agents/skills", ".claude/skills"] {
        let dir = home.join(rel);
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir() && p.join("SKILL.md").is_file() {
                    if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
                        names.insert(n.to_string());
                    }
                }
            }
        }
    }
    names.into_iter().collect()
}

pub fn inventory(home: &Path) -> SyncInventory {
    let mut servers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for t in TARGETS {
        let found = read_target_servers(&home.join(t.rel_path), t.fmt);
        for name in found.keys() {
            servers
                .entry(name.clone())
                .or_default()
                .push(t.harness.to_string());
        }
    }
    SyncInventory {
        servers,
        skills: discover_skills(home),
    }
}

fn backup_file(path: &Path) -> Result<()> {
    if path.exists() {
        let bak = PathBuf::from(format!("{}.godterm.bak", path.display()));
        std::fs::copy(path, &bak)
            .with_context(|| format!("failed to create backup {}", bak.display()))?;
    }
    Ok(())
}

fn write_target_additions(
    path: &Path,
    fmt: TargetFmt,
    additions: &[(String, McpServerSpec)],
) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    backup_file(path)?;
    match fmt {
        TargetFmt::McpServersJson => {
            let mut root: Value = std::fs::read_to_string(path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| json!({}));
            if !root.is_object() {
                root = json!({});
            }
            let servers = root
                .as_object_mut()
                .unwrap()
                .entry("mcpServers")
                .or_insert_with(|| json!({}));
            if !servers.is_object() {
                *servers = json!({});
            }
            let map = servers.as_object_mut().unwrap();
            for (name, spec) in additions {
                let mut entry = json!({ "command": spec.command, "args": spec.args });
                if !spec.env.is_empty() {
                    entry["env"] = json!(spec.env);
                }
                map.insert(name.clone(), entry);
            }
            crate::config::write_private(path, serde_json::to_string_pretty(&root)?)?;
        }
        TargetFmt::OpenCodeJson => {
            let mut root: Value = std::fs::read_to_string(path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| json!({}));
            if !root.is_object() {
                root = json!({});
            }
            let mcp = root
                .as_object_mut()
                .unwrap()
                .entry("mcp")
                .or_insert_with(|| json!({}));
            if !mcp.is_object() {
                *mcp = json!({});
            }
            let servers = mcp
                .as_object_mut()
                .unwrap()
                .entry("servers")
                .or_insert_with(|| json!({}));
            if !servers.is_object() {
                *servers = json!({});
            }
            let map = servers.as_object_mut().unwrap();
            for (name, spec) in additions {
                let mut cmd = vec![spec.command.clone()];
                cmd.extend(spec.args.clone());
                let mut entry = json!({ "type": "local", "command": cmd });
                if !spec.env.is_empty() {
                    entry["environment"] = json!(spec.env);
                }
                map.insert(name.clone(), entry);
            }
            crate::config::write_private(path, serde_json::to_string_pretty(&root)?)?;
        }
        TargetFmt::TomlMcpServers => {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let mut doc = text
                .parse::<toml_edit::DocumentMut>()
                .unwrap_or_else(|_| toml_edit::DocumentMut::new());
            let servers = doc.entry("mcp_servers").or_insert(toml_edit::table());
            if let Some(tbl) = servers.as_table_mut() {
                tbl.set_implicit(true);
                for (name, spec) in additions {
                    let mut st = toml_edit::Table::new();
                    st.insert("command", toml_edit::value(spec.command.as_str()));
                    let mut arr = toml_edit::Array::new();
                    for a in &spec.args {
                        arr.push(a.as_str());
                    }
                    st.insert("args", toml_edit::value(arr));
                    if !spec.env.is_empty() {
                        let mut et = toml_edit::InlineTable::new();
                        for (k, v) in &spec.env {
                            et.insert(k.as_str(), v.as_str().into());
                        }
                        st.insert("env", toml_edit::value(et));
                    }
                    tbl.insert(name, toml_edit::Item::Table(st));
                }
            }
            crate::config::write_private(path, doc.to_string())?;
        }
    }
    Ok(())
}

/// Syncs discovered MCP servers across all installed CLI harness configs under `home`.
/// Only writes to harnesses whose config file or parent config directory already exists.
pub fn sync_mcps(home: &Path, server_filter: Option<&str>, dry_run: bool) -> Result<SyncReport> {
    let mut union: BTreeMap<String, McpServerSpec> = BTreeMap::new();
    let mut per_target: Vec<(&Target, PathBuf, BTreeMap<String, McpServerSpec>)> = Vec::new();
    for t in TARGETS {
        let p = home.join(t.rel_path);
        let existing = read_target_servers(&p, t.fmt);
        for (name, spec) in &existing {
            if server_filter.is_none_or(|f| f == name) {
                union.entry(name.clone()).or_insert_with(|| spec.clone());
            }
        }
        per_target.push((t, p, existing));
    }

    let mut actions = Vec::new();
    for (t, path, existing) in per_target {
        let installed = path.exists() || path.parent().is_some_and(|d| d != home && d.exists());
        if !installed {
            continue;
        }
        let additions: Vec<(String, McpServerSpec)> = union
            .iter()
            .filter(|(name, _)| !existing.contains_key(*name))
            .map(|(n, s)| (n.clone(), s.clone()))
            .collect();
        if additions.is_empty() {
            continue;
        }
        if !dry_run {
            write_target_additions(&path, t.fmt, &additions)?;
        }
        actions.push(SyncAction {
            harness: t.harness.to_string(),
            path: path.display().to_string(),
            added_servers: additions.into_iter().map(|(n, _)| n).collect(),
        });
    }

    Ok(SyncReport {
        dry_run,
        discovered_servers: union.keys().cloned().collect(),
        actions,
    })
}

pub fn command(args: &[String]) -> Result<()> {
    let home = crate::config::home_dir();
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let as_json = args.iter().any(|a| a == "--json");
    let list_only = args.iter().any(|a| a == "--list");
    let server = args
        .windows(2)
        .find(|w| w[0] == "--server")
        .map(|w| w[1].as_str());

    if list_only {
        let inv = inventory(&home);
        if as_json {
            println!("{}", serde_json::to_string_pretty(&inv)?);
        } else {
            println!("MCP servers ({}):", inv.servers.len());
            for (name, hs) in &inv.servers {
                println!("  - {name}: {}", hs.join(", "));
            }
            println!("Skills ({}): {}", inv.skills.len(), inv.skills.join(", "));
        }
        return Ok(());
    }

    let report = sync_mcps(&home, server, dry_run)?;
    if as_json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else if report.actions.is_empty() {
        println!(
            "All detected CLI harnesses already share {} MCP server(s).",
            report.discovered_servers.len()
        );
    } else {
        let verb = if dry_run { "Would sync" } else { "Synced" };
        for a in &report.actions {
            println!(
                "{verb} {} -> {} ({})",
                a.added_servers.join(", "),
                a.harness,
                a.path
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syncs_mcps_across_harnesses_skipping_internal_godterm_and_creating_backups() {
        let tmp = std::env::temp_dir().join(format!(
            "gt-mcpsync-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(tmp.join(".cursor")).unwrap();
        std::fs::create_dir_all(tmp.join(".codex")).unwrap();
        std::fs::create_dir_all(tmp.join(".gemini/antigravity")).unwrap();
        std::fs::create_dir_all(tmp.join(".config/opencode")).unwrap();
        std::fs::create_dir_all(tmp.join(".agents/skills/my-skill")).unwrap();
        std::fs::write(tmp.join(".agents/skills/my-skill/SKILL.md"), "# skill").unwrap();

        std::fs::write(
            tmp.join(".claude.json"),
            serde_json::to_string_pretty(&json!({
                "mcpServers": {
                    "linear": { "command": "npx", "args": ["-y", "linear-mcp"], "env": { "KEY": "val" } },
                    "godterm": { "command": "godterm", "args": ["mcp"] }
                }
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(tmp.join(".cursor/mcp.json"), r#"{"mcpServers":{}}"#).unwrap();

        let inv = inventory(&tmp);
        assert_eq!(inv.servers.get("linear"), Some(&vec!["claude".to_string()]));
        assert!(!inv.servers.contains_key("godterm"));
        assert_eq!(inv.skills, vec!["my-skill".to_string()]);

        // Dry run does not mutate cursor/codex
        let dry = sync_mcps(&tmp, None, true).unwrap();
        assert!(dry.dry_run);
        assert!(dry.actions.len() >= 4);
        assert!(!tmp.join(".codex/config.toml").exists());

        // Real sync writes across all installed harnesses and creates .bak for existing files
        let real = sync_mcps(&tmp, None, false).unwrap();
        assert!(!real.dry_run);
        assert!(tmp.join(".cursor/mcp.json.godterm.bak").exists());

        let after = inventory(&tmp);
        let harnesses = after.servers.get("linear").unwrap();
        for h in ["claude", "cursor", "antigravity", "codex", "opencode"] {
            assert!(
                harnesses.contains(&h.to_string()),
                "missing {h} in {harnesses:?}"
            );
        }

        // Second sync is a no-op
        let noop = sync_mcps(&tmp, None, false).unwrap();
        assert!(noop.actions.is_empty(), "{noop:?}");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
