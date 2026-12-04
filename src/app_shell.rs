use std::sync::Arc;

use serde_json::{json, Value};

use crate::app::App;
use crate::tab_shell::{self, Ctx};

impl App {
    pub fn shell_ctx(&self, uid: u64) -> Result<Ctx, String> {
        let Some((s, t)) = self.find_tab(uid) else {
            return Err("this tab is gone".into());
        };
        let tab = &self.panes[s].tabs[t];
        let cwd = tab
            .live_cwd
            .as_ref()
            .filter(|p| p.is_dir())
            .cloned()
            .unwrap_or_else(|| tab.cwd.clone());
        Ok(Ctx { uid, cwd })
    }

    pub fn shell_tool_ctx(&self, uid: u64) -> Value {
        match self.shell_ctx(uid) {
            Ok(c) => json!({
                "ok": true,
                "_shell": {
                    "uid": c.uid,
                    "cwd": c.cwd.to_string_lossy(),
                }
            }),
            Err(e) => json!({"ok": false, "error": e}),
        }
    }

    pub fn web_shell(&mut self, client: u64, v: Value) {
        let Some(c) = self.web.as_ref().and_then(|w| w.hub.client(client)) else {
            return;
        };
        let uid = v["tab"].as_u64().or_else(|| {
            v["tab"]
                .as_str()
                .and_then(|t| t.trim_start_matches('t').parse().ok())
        });
        let fail = |e: &str| {
            c.out.text(
                json!({"t": "shell", "id": v["id"], "tab": v["tab"], "op": v["op"], "ok": false, "error": e})
                    .to_string(),
            );
        };
        let Some(uid) = uid else {
            return fail("no such tab");
        };
        let ctx = match self.shell_ctx(uid) {
            Ok(c) => c,
            Err(_) if matches!(v["op"].as_str(), Some("close" | "kill" | "history")) => Ctx {
                uid,
                cwd: std::path::PathBuf::new(),
            },
            Err(e) => return fail(&e),
        };
        let out = Arc::clone(&c.out);
        let _ = std::thread::Builder::new()
            .name("tab-shell-req".into())
            .spawn(move || tab_shell::handle_web(&ctx, client, &out, &v));
    }

    pub fn shell_tick(&mut self) {
        let live: Vec<u64> = self
            .panes
            .iter()
            .flat_map(|p| p.tabs.iter().map(|t| t.uid))
            .collect();
        if tab_shell::tick(&live) {
            self.web_changed();
        }
    }
}
