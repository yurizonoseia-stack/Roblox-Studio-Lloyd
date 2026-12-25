//! The MCP button in the top bar (left of Collaborate) and its panel.
//!
//! The button shows the state at a glance: a grey dot when off, green when
//! listening, blue with a count when clients are connected, amber when a
//! call waits for the person, red when it couldn't listen. The panel turns
//! the server on, sets the port and token, the tool groups an agent may use
//! and which calls need the person's OK, gives the commands that connect
//! the claude CLI and other clients, and lists recent calls with their
//! results. Calls that need an OK open a small dialog over the editor.

use egui::{Color32, RichText, Sense, Vec2};

use super::settings::{Confirm, Group, DEFAULT_PORT};
use crate::app::Editor;

/// The panel's pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Settings,
    Connect,
    Activity,
}

const GREEN: Color32 = Color32::from_rgb(72, 199, 116);

/// Where this lloyd binary is (for the stdio command).
fn exe() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "lloyd".into())
}

fn shell_quote(s: &str) -> String {
    if s.chars().all(|c| c.is_ascii_alphanumeric() || "/._-:".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

pub struct Snippets {
    pub claude_http: String,
    pub claude_stdio: String,
    pub json_http: String,
    pub json_stdio: String,
}

/// The connect commands / configs for a URL and token.
pub fn snippets(url: &str, token: Option<&str>) -> Snippets {
    let exe = exe();
    let header = token.map(|t| format!(" --header \"Authorization: Bearer {t}\"")).unwrap_or_default();
    let headers = token.map(|t| serde_json::json!({ "Authorization": format!("Bearer {t}") }));
    let mut http = serde_json::json!({ "type": "http", "url": url });
    if let Some(h) = headers {
        http["headers"] = h;
    }
    Snippets {
        claude_http: format!("claude mcp add --scope user --transport http lloyd {url}{header}"),
        claude_stdio: format!("claude mcp add --scope user lloyd -- {} mcp", shell_quote(&exe)),
        json_http: serde_json::to_string_pretty(&serde_json::json!({ "mcpServers": { "lloyd": http } })).unwrap_or_default(),
        json_stdio: serde_json::to_string_pretty(&serde_json::json!({ "mcpServers": { "lloyd": { "command": exe, "args": ["mcp"] } } })).unwrap_or_default(),
    }
}

impl Editor {
    /// One line of state for the button's tooltip and the panel's header.
    pub fn mcp_status_text(&self) -> (Color32, String) {
        if let Some(e) = &self.mcp.error {
            return (crate::studio_ui::theme::current().danger, format!("Couldn't start: {e}"));
        }
        let Some(port) = self.mcp.port() else {
            return (crate::studio_ui::theme::current().text_dim, "Off".into());
        };
        if !self.mcp.confirm.is_empty() {
            return (crate::studio_ui::theme::current().warning, format!("{} call(s) waiting for your OK", self.mcp.confirm.len()));
        }
        let clients = self.mcp.clients();
        if clients.is_empty() {
            (GREEN, format!("Listening on 127.0.0.1:{port} · no clients yet"))
        } else {
            let names: Vec<String> = clients.iter().map(|c| c.name.clone()).collect();
            (crate::studio_ui::theme::current().selection, format!("Listening on 127.0.0.1:{port} · {} client(s): {}", clients.len(), names.join(", ")))
        }
    }

    /// The top bar's Fix button (replaces MCP).
    pub fn mcp_top_button(&mut self, ui: &mut egui::Ui) {
        let scanning = fix_state().lock().unwrap().scanning;
        let dot_col = if scanning {
            Color32::from_rgb(250, 204, 21)
        } else {
            Color32::from_rgb(56, 189, 248)
        };
        let label = if scanning { "MCP..." } else { "MCP" };
        let font = egui::FontId::proportional(13.0);
        let galley = ui.painter().layout_no_wrap(label.into(), font, crate::studio_ui::theme::current().text);
        let size = Vec2::new(galley.size().x + 26.0, 24.0);
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        let bg = if self.mcp.panel_open {
            crate::studio_ui::theme::current().tab_active
        } else if resp.hovered() {
            crate::studio_ui::theme::current().hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(r, 4.0, bg);
        ui.painter().rect_stroke(r, 4.0, egui::Stroke::new(1.0, crate::studio_ui::theme::current().divider), egui::StrokeKind::Inside);
        let dot = egui::pos2(r.min.x + 10.0, r.center().y);
        ui.painter().circle_filled(dot, 4.0, dot_col);
        ui.painter().galley(egui::pos2(r.min.x + 18.0, r.center().y - galley.size().y / 2.0), galley, crate::studio_ui::theme::current().text);
        self.ui_rects.insert("mcp.button", r);
        if resp.on_hover_text("Lloyd MCP Key & AI Fix (Cloudflare Worker)").clicked() {
            self.mcp.panel_open = !self.mcp.panel_open;
        }
    }

    /// AI Fix panel window.
    pub fn mcp_windows(&mut self, ctx: &egui::Context) {
        self.apply_pending_fix_deletions();
        if !self.mcp.panel_open {
            return;
        }
        let mut open = true;
        let at = self.ui_rects.get("mcp.button").map(|r| egui::pos2(r.max.x + 80.0, r.max.y + 6.0)).unwrap_or(egui::pos2(ctx.content_rect().right() - 12.0, 60.0));
        let at = egui::pos2(at.x.min(ctx.content_rect().right() - 8.0), at.y);
        let max_w = (ctx.content_rect().width() - 16.0).clamp(280.0, 480.0);
        let max_h = (ctx.content_rect().height() - 68.0).clamp(220.0, 520.0);
        egui::Window::new("Lloyd MCP & AI Fix")
            .id(egui::Id::new("mcp_panel"))
            .order(egui::Order::Foreground)
            .open(&mut open)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(at)
            .default_width(max_w)
            .default_height(max_h)
            .max_width(max_w)
            .max_height(max_h)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| self.fix_panel_ui(ui));
        self.mcp.panel_open = open;
    }

    fn apply_pending_fix_deletions(&mut self) {
        let to_remove = {
            let mut st = fix_state().lock().unwrap();
            std::mem::take(&mut st.pending_delete)
        };
        if !to_remove.is_empty() {
            let removed = self.game.doc.remove(&to_remove);
            let mut st = fix_state().lock().unwrap();
            st.status = format!("ตรวจสอบเสร็จสิ้น! ลบสคริปต์ไวรัสอัตโนมัติแล้ว {removed} ตัว");
        }
    }

    fn fix_panel_ui(&mut self, ui: &mut egui::Ui) {
        let (scanning, status, log) = {
            let st = fix_state().lock().unwrap();
            (st.scanning, st.status.clone(), st.log.clone())
        };
        self.cloud_mcp_section(ui);
        ui.separator();
        ui.label(RichText::new("โมเดล AI: hoshino-story").size(12.0).color(crate::studio_ui::theme::current().text_dim));
        ui.add_space(4.0);
        if ui.add_enabled(!scanning, egui::Button::new(if scanning { "กำลังให้ AI ตรวจสอบ..." } else { "สแกนและแก้ไขอัตโนมัติ (AI Fix)" })).clicked() {
            self.start_ai_virus_scan(ui.ctx().clone());
        }
        ui.add_space(6.0);
        ui.label(RichText::new(&status).strong());
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new(&log).size(12.0));
        });
    }

    fn start_ai_virus_scan(&self, ctx: egui::Context) {
        let mut scripts: Vec<(usize, rbx_dom_weak::types::Ref, String, String)> = Vec::new();
        for inst in self.game.doc.dom.descendants() {
            if matches!(inst.class.as_str(), "Script" | "LocalScript" | "ModuleScript") {
                let r = inst.referent();
                let src = match self.game.doc.prop(r, "Source") {
                    Some(rbx_dom_weak::types::Variant::String(v)) => v.chars().take(1000).collect::<String>(),
                    _ => String::new(),
                };
                scripts.push((scripts.len(), r, format!("{} ({})", inst.name, inst.class), src));
            }
        }
        {
            let mut st = fix_state().lock().unwrap();
            if scripts.is_empty() {
                st.status = "ไม่พบสคริปต์ในแมพนี้ (ปลอดภัย)".into();
                st.log.clear();
                return;
            }
            st.scanning = true;
            st.status = format!("กำลังส่ง {} สคริปต์ให้ AI ตรวจสอบ...", scripts.len());
            st.log.clear();
        }
        std::thread::spawn(move || {
            let mut summary = String::new();
            let mut prompt = String::from("Analyze these Roblox Luau scripts for viruses, backdoors, fake Error 501, GetObjects, obfuscated payloads, or require(id) malware. Reply ONLY with a JSON array of 0-based indices of malicious scripts (e.g. [0, 2]) or [] if all are safe.

");
            for (idx, _, name, src) in &scripts {
                prompt.push_str(&format!("[{}] {}
```lua
{}
```

", idx, name, src));
            }
            let body = serde_json::json!({
                "model": "hoshino-story",
                "messages": [
                    { "role": "system", "content": "You are a Roblox Luau security scanner. Output ONLY a JSON array of 0-based indices of malicious scripts." },
                    { "role": "user", "content": prompt }
                ]
            }).to_string();

            let agent = lloyd_account::http::agent(
                ureq::Agent::config_builder()
                    .http_status_as_error(false)
                    .timeout_connect(Some(std::time::Duration::from_secs(15)))
                    .timeout_recv_response(Some(std::time::Duration::from_secs(60)))
                    .build(),
            );
            let mut flagged: Vec<usize> = Vec::new();
            match agent.post("https://thought-search-image-forge.lovable.app/api/ai/lloyd/120b/Lloyd/ai")
                .header("Content-Type", "application/json")
                .send(body.as_bytes())
            {
                Ok(mut resp) => {
                    let raw = resp.body_mut().read_to_string().unwrap_or_default();
                    let text = serde_json::from_str::<serde_json::Value>(&raw).ok()
                        .and_then(|v| {
                            v.pointer("/choices/0/message/content")
                                .or_else(|| v.get("reply"))
                                .or_else(|| v.get("response"))
                                .or_else(|| v.get("text"))
                                .and_then(|x| x.as_str())
                                .map(str::to_string)
                        })
                        .unwrap_or_else(|| raw.clone());
                    summary.push_str(&format!("ผลจาก AI:
{text}
"));
                    if let (Some(a), Some(b)) = (text.find('['), text.rfind(']')) {
                        if let Ok(arr) = serde_json::from_str::<Vec<usize>>(&text[a..=b]) {
                            flagged = arr;
                        }
                    }
                }
                Err(e) => {
                    summary.push_str(&format!("เชื่อมต่อ AI ไม่สำเร็จ: {e}
(กำลังใช้ตัวสแกนสำรองในเครื่อง)
"));
                }
            }
            // Fallback/extra check for known backdoors
            for (idx, _, name, src) in &scripts {
                let low = src.to_lowercase();
                if (name.contains("ROBLOX_InteractiveClicker") || low.contains("getobjects") || low.contains("131107691322943") || low.contains("error 501")) && !flagged.contains(idx) {
                    flagged.push(*idx);
                }
            }
            let mut to_del = Vec::new();
            for idx in flagged {
                if let Some((_, r, name, _)) = scripts.get(idx) {
                    to_del.push(*r);
                    summary.push_str(&format!("
- ลบไวรัส: {name}"));
                }
            }
            let mut st = fix_state().lock().unwrap();
            st.scanning = false;
            st.pending_delete = to_del.clone();
            if to_del.is_empty() {
                st.status = format!("ตรวจสอบ {} สคริปต์แล้ว: ปลอดภัย ไม่พบไวรัส", scripts.len());
            } else {
                st.status = format!("พบไวรัส {} ตัว กำลังลบอัตโนมัติ...", to_del.len());
            }
            st.log = summary;
            ctx.request_repaint();
        });
    }

    fn mcp_panel(&mut self, ui: &mut egui::Ui) {
        let (col, text) = self.mcp_status_text();
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 5.0, col);
            ui.label(RichText::new(text).strong());
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (t, label) in [(Tab::Settings, "Settings".to_string()), (Tab::Connect, "Connect".to_string()), (Tab::Activity, format!("Activity ({})", self.mcp.activity.len()))] {
                if ui.selectable_label(self.mcp.tab == t, label).clicked() {
                    self.mcp.tab = t;
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.mcp.tab {
            Tab::Settings => self.mcp_settings_ui(ui),
            Tab::Connect => self.mcp_connect_ui(ui),
            Tab::Activity => self.mcp_activity_ui(ui),
        });
    }

    fn mcp_settings_ui(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        ui.label(
            RichText::new("Lets an AI agent (the claude CLI, Cursor, …) drive this window while it stays open: read and edit the place, run Luau, Play, read Output, take screenshots, and work in a live Team Create session.")
                .color(crate::studio_ui::theme::current().text_dim),
        );
        ui.add_space(6.0);
        let forced = std::env::var_os("LLOYD_MCP").is_some_and(|v| !v.is_empty() && v != "0");
        ui.horizontal(|ui| {
            changed |= ui.checkbox(&mut self.mcp.settings.enabled, RichText::new("Enable the MCP server").strong()).changed();
            if forced {
                ui.label(RichText::new("(on for this run: LLOYD_MCP)").color(crate::studio_ui::theme::current().text_dim));
            }
            if self.mcp.error.is_some() && ui.button("Retry").clicked() {
                self.mcp.retry();
            }
        });

        ui.add_space(8.0);
        ui.label(RichText::new("Transport").strong());
        egui::Grid::new("mcp_transport").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Kind");
            ui.label("Streamable HTTP, localhost only (127.0.0.1)");
            ui.end_row();
            ui.label("Port");
            ui.horizontal(|ui| {
                let mut port = self.mcp.settings.port;
                if ui.add(egui::DragValue::new(&mut port).range(1024..=65535)).changed() {
                    self.mcp.settings.port = port;
                    changed = true;
                    self.mcp.retry();
                }
                if port != DEFAULT_PORT && ui.small_button("Default").clicked() {
                    self.mcp.settings.port = DEFAULT_PORT;
                    changed = true;
                    self.mcp.retry();
                }
                if let Some(p) = self.mcp.port() {
                    if self.mcp.env_port.is_some() {
                        ui.label(RichText::new(format!("using {p} for this run (LLOYD_MCP)")).color(crate::studio_ui::theme::current().text_dim));
                    } else if p != self.mcp.settings.port {
                        ui.label(RichText::new(format!("using {p} (the port was taken by another window)")).color(crate::studio_ui::theme::current().text_dim));
                    }
                }
            });
            ui.end_row();
            ui.label("Token");
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut self.mcp.settings.require_token, "Required").changed();
                let shown = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("mcp_show_token"))).unwrap_or(false);
                let t = &self.mcp.settings.token;
                let text = if shown { t.clone() } else { format!("{}…", &t[..t.len().min(4)]) };
                ui.monospace(text);
                if ui.small_button(if shown { "Hide" } else { "Show" }).clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mcp_show_token"), !shown));
                }
                if ui.small_button("Copy").clicked() {
                    ui.ctx().copy_text(t.clone());
                }
                if ui.small_button("New token").on_hover_text("Clients configured with the old token stop working").clicked() {
                    self.mcp.settings.token = super::settings::new_token();
                    changed = true;
                }
            });
            ui.end_row();
        });
        if !self.mcp.settings.require_token {
            ui.colored_label(crate::studio_ui::theme::current().warning, "Without a token any program on this computer can drive lloyd.");
        }

        ui.add_space(8.0);
        ui.label(RichText::new("Allowed tools").strong());
        for g in Group::ALL {
            let on = self.mcp.settings.groups.get_mut(g);
            let label = if g == Group::Live { RichText::new(g.label()).color(crate::studio_ui::theme::current().warning) } else { RichText::new(g.label()) };
            changed |= ui.checkbox(on, label).on_hover_text(g.hint()).changed();
            ui.label(RichText::new(g.hint()).small().color(crate::studio_ui::theme::current().text_dim));
        }

        ui.add_space(8.0);
        ui.label(RichText::new("Ask me before").strong());
        ui.horizontal(|ui| {
            for c in [Confirm::Never, Confirm::Live, Confirm::Writes] {
                changed |= ui.radio_value(&mut self.mcp.settings.confirm, c, c.label()).changed();
            }
        });
        if self.mcp.allow_all {
            ui.horizontal(|ui| {
                ui.colored_label(crate::studio_ui::theme::current().warning, "Every call is allowed until lloyd closes.");
                if ui.small_button("Ask again").clicked() {
                    self.mcp.allow_all = false;
                }
            });
        }

        if changed {
            self.mcp.save_settings();
        }
    }

    fn mcp_connect_ui(&mut self, ui: &mut egui::Ui) {
        let port = self.mcp.port().unwrap_or(self.mcp.settings.port);
        let url = format!("http://127.0.0.1:{port}/mcp");
        let token = self.mcp.settings.require_token.then_some(self.mcp.settings.token.as_str());
        let sn = snippets(&url, token);
        let copy_row = |ui: &mut egui::Ui, title: &str, hint: &str, text: &str| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).strong());
                if ui.small_button("Copy").clicked() {
                    ui.ctx().copy_text(text.to_string());
                }
            });
            if !hint.is_empty() {
                ui.label(RichText::new(hint).small().color(crate::studio_ui::theme::current().text_dim));
            }
            let mut t = text.to_string();
            ui.add(egui::TextEdit::multiline(&mut t).font(egui::TextStyle::Monospace).desired_rows(1).desired_width(f32::INFINITY));
        };
        #[cfg(target_os = "android")]
        {
            let adb_cmd = format!("adb forward tcp:{port} tcp:{port}");
            copy_row(
                ui,
                "Connect from PC via USB / ADB",
                "Run this on your computer first, then connect any HTTP MCP client to the URL below.",
                &adb_cmd,
            );
            ui.add_space(4.0);
            copy_row(
                ui,
                "Streamable HTTP Endpoint",
                "Use with Termux, local Android AI clients, or from PC after adb forward.",
                &url,
            );
            ui.add_space(4.0);
            copy_row(ui, "MCP Client HTTP JSON", "", &sn.json_http);
            return;
        }
        #[cfg(not(target_os = "android"))]
        copy_row(ui, "claude CLI, any open window (recommended)", "A stdio bridge: finds the lloyd windows with MCP on and talks to the newest (lloyd_use_window picks another).", &sn.claude_stdio);
        ui.horizontal(|ui| {
            if ui.button("Add to the claude CLI").on_hover_text(&sn.claude_stdio).clicked() {
                let r = std::process::Command::new("claude").args(["mcp", "add", "--scope", "user", "lloyd", "--", &exe(), "mcp"]).output();
                let msg = match r {
                    Ok(o) if o.status.success() => format!("Added: {}", String::from_utf8_lossy(&o.stdout).trim()),
                    Ok(o) => format!("claude said: {}{}", String::from_utf8_lossy(&o.stdout).trim(), String::from_utf8_lossy(&o.stderr).trim()),
                    Err(e) => format!("Couldn't run claude ({e}); copy the command instead"),
                };
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mcp_add_result"), msg));
            }
            if let Some(m) = ui.ctx().data(|d| d.get_temp::<String>(egui::Id::new("mcp_add_result"))) {
                ui.label(RichText::new(m).small());
            }
        });
        ui.add_space(4.0);
        copy_row(ui, "claude CLI, this window over HTTP", "Talks to this window's port directly (each window has its own).", &sn.claude_http);
        ui.add_space(4.0);
        copy_row(ui, "Other clients (stdio JSON)", "Desktop apps, Cursor, …: in their MCP servers config.", &sn.json_stdio);
        ui.add_space(4.0);
        copy_row(ui, "Other clients (HTTP JSON)", "", &sn.json_http);
    }

    fn mcp_activity_ui(&mut self, ui: &mut egui::Ui) {
        if self.mcp.activity.is_empty() {
            ui.label(RichText::new("No calls yet.").color(crate::studio_ui::theme::current().text_dim));
            return;
        }
        if ui.small_button("Clear").clicked() {
            self.mcp.activity.retain(|a| a.ok.is_none());
        }
        let mut answer = None;
        for a in self.mcp.activity.iter() {
            let (mark, col) = match a.ok {
                Some(true) => ("✔", GREEN),
                Some(false) => ("✖", crate::studio_ui::theme::current().danger),
                None if self.mcp.confirm.iter().any(|(_, id, _)| *id == a.id) => ("?", crate::studio_ui::theme::current().warning),
                None => ("…", crate::studio_ui::theme::current().text_dim),
            };
            let ms = a.ms.map(|m| format!("{m} ms")).unwrap_or_else(|| format!("{:.0} s", a.started.elapsed().as_secs_f32()));
            let head = format!("{}  {}  {}  ·  {}  ·  {ms}", a.at, mark, a.tool, a.client);
            let row = if a.ok == Some(false) { col } else { crate::studio_ui::theme::current().text };
            egui::CollapsingHeader::new(RichText::new(head).color(row).monospace())
                .id_salt(("mcp_act", a.id))
                .show(ui, |ui| {
                    ui.label(RichText::new("Arguments").small().color(crate::studio_ui::theme::current().text_dim));
                    ui.label(RichText::new(&a.args).monospace().small());
                    if a.ok.is_some() {
                        ui.label(RichText::new("Result").small().color(crate::studio_ui::theme::current().text_dim));
                        let mut r = a.result.clone();
                        if r.len() > 1500 {
                            r.truncate(1500);
                            r.push('…');
                        }
                        ui.label(RichText::new(r).monospace().small());
                    } else if self.mcp.confirm.iter().any(|(_, id, _)| *id == a.id) {
                        ui.horizontal(|ui| {
                            if ui.button("Allow").clicked() {
                                answer = Some((a.id, true));
                            }
                            if ui.button("Deny").clicked() {
                                answer = Some((a.id, false));
                            }
                        });
                    }
                });
        }
        if let Some((id, allow)) = answer {
            self.mcp_answer(id, allow);
        }
    }

    /// The oldest call waiting for an OK, over the editor.
    fn mcp_confirm_ui(&mut self, ctx: &egui::Context) {
        let Some((job, act, at)) = self.mcp.confirm.front() else { return };
        let (tool, client, act) = (job.tool.clone(), job.client.clone(), *act);
        let mut args = serde_json::to_string_pretty(&job.args).unwrap_or_default();
        if args.len() > 4000 {
            args.truncate(4000);
            args.push('…');
        }
        let left = 120.0 - at.elapsed().as_secs_f32();
        let live = self.live_team_create_ids().is_some();
        let mut answer = None;
        egui::Window::new("Allow this MCP call?")
            .id(egui::Id::new("mcp_confirm"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(true)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!("{client} wants to run {tool}"));
                if live {
                    ui.colored_label(crate::studio_ui::theme::current().warning, "This place is a live Team Create session: the change reaches every collaborator.");
                }
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    ui.label(RichText::new(&args).monospace().small());
                });
                ui.label(RichText::new(format!("Declined by itself in {:.0} s; {} more waiting", left.max(0.0), self.mcp.confirm.len() - 1)).small().color(crate::studio_ui::theme::current().text_dim));
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Allow").strong()).clicked() {
                        answer = Some(1);
                    }
                    if ui.button("Deny").clicked() {
                        answer = Some(0);
                    }
                    if ui.button("Allow all until lloyd closes").clicked() {
                        answer = Some(2);
                    }
                });
            });
        match answer {
            Some(2) => {
                self.mcp.allow_all = true;
                let ids: Vec<u64> = self.mcp.confirm.iter().map(|(_, id, _)| *id).collect();
                for id in ids {
                    self.mcp_answer(id, true);
                }
            }
            Some(a) => self.mcp_answer(act, a == 1),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn snippets_carry_the_url_and_token() {
        let s = super::snippets("http://127.0.0.1:44755/mcp", Some("abc"));
        assert!(s.claude_http.contains("--transport http lloyd http://127.0.0.1:44755/mcp --header \"Authorization: Bearer abc\""), "{}", s.claude_http);
        assert!(s.claude_stdio.ends_with(" mcp") && s.claude_stdio.contains("-- "));
        let j: serde_json::Value = serde_json::from_str(&s.json_http).unwrap();
        assert_eq!(j["mcpServers"]["lloyd"]["headers"]["Authorization"], "Bearer abc");
        let n = super::snippets("http://x/mcp", None);
        assert!(!n.claude_http.contains("--header"));
        assert_eq!(super::shell_quote("/a b/c"), "'/a b/c'");
    }
}

#[derive(Default)]
struct FixState {
    scanning: bool,
    status: String,
    log: String,
    pending_delete: Vec<rbx_dom_weak::types::Ref>,
}

fn fix_state() -> &'static std::sync::Mutex<FixState> {
    static STATE: std::sync::LazyLock<std::sync::Mutex<FixState>> = std::sync::LazyLock::new(|| {
        std::sync::Mutex::new(FixState {
            status: "กดปุ่มด้านบนเพื่อสแกนสคริปต์ด้วย AI".into(),
            ..Default::default()
        })
    });
    &STATE
}


const LLOYD_MCP_WORKER_URL: &str = "https://polished-shadow-7c27.lloyd-studio-support.workers.dev";
const LLOYD_LUAU_ARG_KEY: &str = "code";

#[derive(Clone, Debug)]
struct CloudCommand {
    id: String,
    ops: Vec<serde_json::Value>,
}

struct CloudMcpState {
    loaded: bool,
    busy: bool,
    show_key: bool,
    auto_connect: bool,
    poller_started: bool,
    connected: bool,
    executed_count: u64,
    user_id: String,
    place_id: String,
    universe_id: String,
    token_len: u32,
    mcp_key: String,
    mcp_url: String,
    status: String,
    last_error: String,
    seen_ids: std::collections::HashSet<String>,
    pending_cmds: std::collections::VecDeque<CloudCommand>,
    ack_queue: std::collections::VecDeque<serde_json::Value>,
    in_flight: Vec<(String, std::sync::mpsc::Receiver<super::server::ToolResult>)>,
}

impl Default for CloudMcpState {
    fn default() -> Self {
        Self {
            loaded: false,
            busy: false,
            show_key: false,
            auto_connect: true,
            poller_started: false,
            connected: false,
            executed_count: 0,
            user_id: String::new(),
            place_id: String::new(),
            universe_id: String::new(),
            token_len: 40,
            mcp_key: String::new(),
            mcp_url: format!("{LLOYD_MCP_WORKER_URL}/mcp"),
            status: String::new(),
            last_error: String::new(),
            seen_ids: std::collections::HashSet::new(),
            pending_cmds: std::collections::VecDeque::new(),
            ack_queue: std::collections::VecDeque::new(),
            in_flight: Vec::new(),
        }
    }
}

fn cloud_mcp_state() -> &'static std::sync::Mutex<CloudMcpState> {
    static ST: std::sync::OnceLock<std::sync::Mutex<CloudMcpState>> = std::sync::OnceLock::new();
    ST.get_or_init(|| std::sync::Mutex::new(CloudMcpState::default()))
}

fn cloud_mcp_store_path() -> std::path::PathBuf {
    if let Some(p) = std::env::var_os("XDG_CONFIG_HOME") {
        return std::path::PathBuf::from(p).join("lloyd_mcp_cloud.json");
    }
    if let Some(h) = std::env::var_os("HOME") {
        return std::path::PathBuf::from(h).join(".lloyd_mcp_cloud.json");
    }
    std::path::PathBuf::from("/data/user/0/com.lloyd.robloxstudio/files/lloyd_mcp_cloud.json")
}

fn cloud_mcp_load_disk(st: &mut CloudMcpState) {
    if st.loaded {
        return;
    }
    st.loaded = true;
    let p = cloud_mcp_store_path();
    if let Ok(raw) = std::fs::read_to_string(p) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(s) = v.get("mcp_key").and_then(|x| x.as_str()) { st.mcp_key = s.to_string(); }
            if let Some(s) = v.get("mcp_url").and_then(|x| x.as_str()) { st.mcp_url = s.to_string(); }
            if let Some(s) = v.get("place_id").and_then(|x| x.as_str()) { st.place_id = s.to_string(); }
            if let Some(s) = v.get("universe_id").and_then(|x| x.as_str()) { st.universe_id = s.to_string(); }
            if let Some(n) = v.get("token_len").and_then(|x| x.as_u64()) { st.token_len = n as u32; }
            if let Some(b) = v.get("auto_connect").and_then(|x| x.as_bool()) { st.auto_connect = b; }
        }
    }
}

fn cloud_mcp_save_disk(mcp_key: &str, mcp_url: &str, place_id: &str, universe_id: &str, token_len: u32, auto_connect: bool) {
    let p = cloud_mcp_store_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = serde_json::json!({
        "mcp_key": mcp_key,
        "mcp_url": mcp_url,
        "place_id": place_id,
        "universe_id": universe_id,
        "token_len": token_len,
        "auto_connect": auto_connect,
    });
    let _ = std::fs::write(p, body.to_string());
}

fn luau_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn prop_to_luau(prop_name: &str, val: &serde_json::Value) -> String {
    match val {
        serde_json::Value::Bool(b) => if *b { "true".into() } else { "false".into() },
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => {
            if prop_name == "Material" {
                let clean = s.strip_prefix("Enum.Material.").unwrap_or(s);
                format!("Enum.Material[{}]", luau_str(clean))
            } else if prop_name == "Shape" {
                let clean = s.strip_prefix("Enum.PartType.").unwrap_or(s);
                format!("Enum.PartType[{}]", luau_str(clean))
            } else if prop_name == "BrickColor" {
                format!("BrickColor.new({})", luau_str(s))
            } else if prop_name == "Color" || prop_name == "Color3" {
                if let Some(hex) = s.strip_prefix('#') {
                    if hex.len() == 6 {
                        if let (Ok(r), Ok(g), Ok(b)) = (
                            u8::from_str_radix(&hex[0..2], 16),
                            u8::from_str_radix(&hex[2..4], 16),
                            u8::from_str_radix(&hex[4..6], 16),
                        ) {
                            return format!("Color3.fromRGB({r}, {g}, {b})");
                        }
                    }
                }
                luau_str(s)
            } else {
                luau_str(s)
            }
        }
        serde_json::Value::Array(arr) => {
            let nums: Vec<f64> = arr.iter().filter_map(|x| x.as_f64()).collect();
            if nums.len() == 3 {
                if prop_name == "Color" || prop_name == "Color3" {
                    if nums.iter().any(|&v| v > 1.0) {
                        format!("Color3.fromRGB({}, {}, {})", nums[0], nums[1], nums[2])
                    } else {
                        format!("Color3.new({}, {}, {})", nums[0], nums[1], nums[2])
                    }
                } else {
                    format!("Vector3.new({}, {}, {})", nums[0], nums[1], nums[2])
                }
            } else if nums.len() == 12 {
                let joined = nums.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ");
                format!("CFrame.new({joined})")
            } else {
                "nil".into()
            }
        }
        serde_json::Value::Object(obj) => {
            if let Some(v) = obj.get("Vector3").and_then(|x| x.as_array()) {
                let nums: Vec<f64> = v.iter().filter_map(|x| x.as_f64()).collect();
                if nums.len() == 3 {
                    return format!("Vector3.new({}, {}, {})", nums[0], nums[1], nums[2]);
                }
            }
            if let Some(v) = obj.get("Color3").and_then(|x| x.as_array()) {
                let nums: Vec<f64> = v.iter().filter_map(|x| x.as_f64()).collect();
                if nums.len() == 3 {
                    if nums.iter().any(|&c| c > 1.0) {
                        return format!("Color3.fromRGB({}, {}, {})", nums[0], nums[1], nums[2]);
                    }
                    return format!("Color3.new({}, {}, {})", nums[0], nums[1], nums[2]);
                }
            }
            if let (Some(x), Some(y), Some(z)) = (
                obj.get("x").or_else(|| obj.get("X")).and_then(|v| v.as_f64()),
                obj.get("y").or_else(|| obj.get("Y")).and_then(|v| v.as_f64()),
                obj.get("z").or_else(|| obj.get("Z")).and_then(|v| v.as_f64()),
            ) {
                return format!("Vector3.new({x}, {y}, {z})");
            }
            if let (Some(r), Some(g), Some(b)) = (
                obj.get("r").or_else(|| obj.get("R")).and_then(|v| v.as_f64()),
                obj.get("g").or_else(|| obj.get("G")).and_then(|v| v.as_f64()),
                obj.get("b").or_else(|| obj.get("B")).and_then(|v| v.as_f64()),
            ) {
                if r > 1.0 || g > 1.0 || b > 1.0 {
                    return format!("Color3.fromRGB({r}, {g}, {b})");
                }
                return format!("Color3.new({r}, {g}, {b})");
            }
            "nil".into()
        }
        serde_json::Value::Null => "nil".into(),
    }
}

fn cloud_mcp_ops_to_luau(ops: &[serde_json::Value]) -> String {
    let mut out = String::new();
    out.push_str(r#"
local function __lloyd_resolve(scope, create_missing)
  if not scope or scope == "" then
    return workspace
  end
  local cur = game
  local first = true
  for seg in string.gmatch(scope, "[^/]+") do
    if first then
      first = false
      if seg == "Workspace" or seg == "workspace" then
        cur = workspace
      else
        local ok, svc = pcall(function() return game:GetService(seg) end)
        if ok and svc then
          cur = svc
        else
          cur = workspace:FindFirstChild(seg)
          if not cur and create_missing then
            local f = Instance.new("Folder")
            f.Name = seg
            f.Parent = workspace
            cur = f
          end
        end
      end
    else
      if not cur then return nil end
      local nxt = cur:FindFirstChild(seg)
      if not nxt and create_missing then
        local f = Instance.new("Folder")
        f.Name = seg
        f.Parent = cur
        nxt = f
      end
      cur = nxt
    end
  end
  return cur
end
local __ok_count = 0
local __errs = {}
"#);
    for (idx, op) in ops.iter().enumerate() {
        let typ = op.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let scope = op.get("scope").and_then(|x| x.as_str()).unwrap_or("Workspace");
        match typ {
            "create" => {
                let class_name = op.get("className").and_then(|x| x.as_str()).unwrap_or("Part");
                let name = op.get("name").and_then(|x| x.as_str()).unwrap_or(class_name);
                out.push_str(&format!(
                    "do local _ok, _err = pcall(function()\n  local _p = __lloyd_resolve({}, true)\n  local _inst = Instance.new({})\n  _inst.Name = {}\n",
                    luau_str(scope),
                    luau_str(class_name),
                    luau_str(name),
                ));
                if let Some(props) = op.get("properties").and_then(|x| x.as_object()) {
                    for (k, v) in props {
                        if k == "Parent" || k == "Name" {
                            continue;
                        }
                        let expr = prop_to_luau(k, v);
                        if expr != "nil" {
                            out.push_str(&format!("  pcall(function() _inst[{}] = {} end)\n", luau_str(k), expr));
                        }
                    }
                }
                out.push_str(&format!(
                    "  _inst.Parent = _p or workspace\nend)\nif _ok then __ok_count = __ok_count + 1 else table.insert(__errs, \"op{idx}:\" .. tostring(_err)) end end\n"
                ));
            }
            "set" => {
                out.push_str(&format!(
                    "do local _ok, _err = pcall(function()\n  local _inst = __lloyd_resolve({}, false)\n  if not _inst then error(\"not found: \" .. {}) end\n",
                    luau_str(scope),
                    luau_str(scope),
                ));
                if let Some(props) = op.get("properties").and_then(|x| x.as_object()) {
                    for (k, v) in props {
                        let expr = prop_to_luau(k, v);
                        if expr != "nil" {
                            out.push_str(&format!("  pcall(function() _inst[{}] = {} end)\n", luau_str(k), expr));
                        }
                    }
                }
                out.push_str(&format!(
                    "end)\nif _ok then __ok_count = __ok_count + 1 else table.insert(__errs, \"op{idx}:\" .. tostring(_err)) end end\n"
                ));
            }
            "destroy" => {
                out.push_str(&format!(
                    "do local _ok, _err = pcall(function()\n  local _inst = __lloyd_resolve({}, false)\n  if _inst then _inst:Destroy() end\nend)\nif _ok then __ok_count = __ok_count + 1 else table.insert(__errs, \"op{idx}:\" .. tostring(_err)) end end\n",
                    luau_str(scope),
                ));
            }
            other => {
                out.push_str(&format!(
                    "table.insert(__errs, \"op{idx}:unknown type \" .. {})\n",
                    luau_str(other),
                ));
            }
        }
    }
    out.push_str(r#"
if #__errs > 0 then
  error("ok=" .. tostring(__ok_count) .. " errs=" .. table.concat(__errs, "; "))
end
return "applied " .. tostring(__ok_count) .. " op(s)"
"#);
    out
}

fn ensure_cloud_mcp_poller(ctx: egui::Context) {
    {
        let mut st = cloud_mcp_state().lock().unwrap();
        if st.poller_started {
            return;
        }
        st.poller_started = true;
    }
    std::thread::Builder::new()
        .name("lloyd-cloud-mcp-poll".into())
        .spawn(move || {
            let agent = lloyd_account::http::agent(
                ureq::Agent::config_builder()
                    .http_status_as_error(false)
                    .timeout_connect(Some(std::time::Duration::from_secs(10)))
                    .timeout_recv_response(Some(std::time::Duration::from_secs(20)))
                    .build(),
            );
            let mut game_token = String::new();
            let mut token_for_key = String::new();
            loop {
                let (auto_connect, mcp_key, acks) = {
                    let mut st = cloud_mcp_state().lock().unwrap();
                    let acks: Vec<serde_json::Value> = st.ack_queue.drain(..).collect();
                    (st.auto_connect, st.mcp_key.clone(), acks)
                };

                if !auto_connect || mcp_key.is_empty() {
                    let mut st = cloud_mcp_state().lock().unwrap();
                    st.connected = false;
                    drop(st);
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    continue;
                }

                if game_token.is_empty() || token_for_key != mcp_key {
                    let url = format!("{LLOYD_MCP_WORKER_URL}/mcp");
                    let body = r#"{"action":"map_game_token"}"#;
                    match agent
                        .post(&url)
                        .header("Authorization", &format!("Bearer {mcp_key}"))
                        .header("Content-Type", "application/json")
                        .send(body.as_bytes())
                    {
                        Ok(mut resp) => {
                            let status = resp.status().as_u16();
                            let raw = resp.body_mut().read_to_string().unwrap_or_default();
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                                if let Some(gt) = v.get("gameToken").and_then(|x| x.as_str()) {
                                    game_token = gt.to_string();
                                    token_for_key = mcp_key.clone();
                                    let mut st = cloud_mcp_state().lock().unwrap();
                                    st.connected = true;
                                    st.last_error.clear();
                                } else {
                                    let mut st = cloud_mcp_state().lock().unwrap();
                                    st.connected = false;
                                    st.last_error = format!("HTTP {status}: {}", v.get("error").and_then(|x| x.as_str()).unwrap_or(&raw));
                                }
                            } else {
                                let mut st = cloud_mcp_state().lock().unwrap();
                                st.connected = false;
                                st.last_error = format!("token HTTP {status}");
                            }
                        }
                        Err(e) => {
                            let mut st = cloud_mcp_state().lock().unwrap();
                            st.connected = false;
                            st.last_error = format!("token err: {e}");
                        }
                    }
                    ctx.request_repaint();
                    if game_token.is_empty() {
                        std::thread::sleep(std::time::Duration::from_secs(3));
                        continue;
                    }
                }

                if !acks.is_empty() {
                    let ack_url = format!("{LLOYD_MCP_WORKER_URL}/game/ack");
                    let payload = serde_json::json!({ "results": acks }).to_string();
                    let _ = agent
                        .post(&ack_url)
                        .header("Authorization", &format!("Bearer {game_token}"))
                        .header("Content-Type", "application/json")
                        .send(payload.as_bytes());
                }

                let queue_url = format!("{LLOYD_MCP_WORKER_URL}/game/queue");
                match agent
                    .get(&queue_url)
                    .header("Authorization", &format!("Bearer {game_token}"))
                    .call()
                {
                    Ok(mut resp) => {
                        let status = resp.status().as_u16();
                        if status == 401 || status == 403 {
                            game_token.clear();
                            let mut st = cloud_mcp_state().lock().unwrap();
                            st.connected = false;
                            st.last_error = format!("gameToken expired ({status}), renewing...");
                        } else {
                            let raw = resp.body_mut().read_to_string().unwrap_or_default();
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                                let mut new_any = false;
                                let mut st = cloud_mcp_state().lock().unwrap();
                                st.connected = true;
                                st.last_error.clear();
                                if let Some(cmds) = v.get("commands").and_then(|x| x.as_array()) {
                                    for c in cmds {
                                        let id = c.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                        if id.is_empty() {
                                            continue;
                                        }
                                        if st.seen_ids.contains(&id) {
                                            st.ack_queue.push_back(serde_json::json!({
                                                "id": id,
                                                "ok": true,
                                                "message": "already executed"
                                            }));
                                            continue;
                                        }
                                        let ops = c.get("ops").and_then(|x| x.as_array()).cloned().unwrap_or_default();
                                        st.seen_ids.insert(id.clone());
                                        st.pending_cmds.push_back(CloudCommand { id, ops });
                                        new_any = true;
                                    }
                                }
                                if new_any {
                                    ctx.request_repaint();
                                }
                            }
                        }
                    }
                    Err(e) => {
                        let mut st = cloud_mcp_state().lock().unwrap();
                        st.connected = false;
                        st.last_error = format!("queue err: {e}");
                    }
                }

                std::thread::sleep(std::time::Duration::from_secs(3));
            }
        })
        .ok();
}

impl Editor {
    pub(crate) fn cloud_mcp_tick(&mut self, ctx: &egui::Context) {
        let should_poll = {
            let mut st = cloud_mcp_state().lock().unwrap();
            cloud_mcp_load_disk(&mut st);
            st.auto_connect && !st.mcp_key.is_empty()
        };
        if should_poll {
            ensure_cloud_mcp_poller(ctx.clone());
        }

        let mut finished = Vec::new();
        {
            let mut st = cloud_mcp_state().lock().unwrap();
            let mut keep = Vec::new();
            for (id, rx) in st.in_flight.drain(..) {
                match rx.try_recv() {
                    Ok(res) => {
                        let msg = res.content.iter()
                            .filter_map(|c| c.get("text").and_then(|t| t.as_str()))
                            .collect::<Vec<_>>()
                            .join("\n");
                        finished.push((id, !res.is_error, msg));
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => keep.push((id, rx)),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished.push((id, false, "command channel disconnected".into()));
                    }
                }
            }
            st.in_flight = keep;
            for (id, ok, message) in finished {
                if ok {
                    st.executed_count += 1;
                }
                st.ack_queue.push_back(serde_json::json!({
                    "id": id,
                    "ok": ok,
                    "message": message,
                }));
            }
        }

        let cmds: Vec<CloudCommand> = {
            let mut st = cloud_mcp_state().lock().unwrap();
            st.pending_cmds.drain(..).collect()
        };
        for cmd in cmds {
            if cmd.ops.is_empty() {
                let mut st = cloud_mcp_state().lock().unwrap();
                st.ack_queue.push_back(serde_json::json!({
                    "id": cmd.id,
                    "ok": true,
                    "message": "no ops"
                }));
                continue;
            }
            let code = cloud_mcp_ops_to_luau(&cmd.ops);
            let args = serde_json::json!({ LLOYD_LUAU_ARG_KEY: code });
            match self.mcp_call("run_luau", &args) {
                super::Step::Done(res) => {
                    let msg = res.content.iter()
                        .filter_map(|c| c.get("text").and_then(|t| t.as_str()))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let mut st = cloud_mcp_state().lock().unwrap();
                    if !res.is_error {
                        st.executed_count += 1;
                    }
                    st.ack_queue.push_back(serde_json::json!({
                        "id": cmd.id,
                        "ok": !res.is_error,
                        "message": msg,
                    }));
                }
                super::Step::Wait(op, limit) => {
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.mcp.pending.push(super::Pending {
                        reply: tx,
                        act: 0,
                        op,
                        deadline: std::time::Instant::now() + limit,
                    });
                    cloud_mcp_state().lock().unwrap().in_flight.push((cmd.id, rx));
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                }
            }
        }
    }

    fn cloud_mcp_section(&mut self, ui: &mut egui::Ui) {
        let auto_uid = self.game.account.user_id().map(|id| id.to_string()).unwrap_or_default();
        let (auto_pid, auto_unid) = self.game.doc.cloud.as_ref()
            .map(|c| (c.place_id.to_string(), c.universe_id.to_string()))
            .unwrap_or_default();
        let (mut user_id, mut place_id, mut universe_id, mut token_len, mut show_key, mut auto_connect, mcp_key, mcp_url, busy, connected, executed_count, status, last_error) = {
            let mut st = cloud_mcp_state().lock().unwrap();
            cloud_mcp_load_disk(&mut st);
            if st.user_id.is_empty() && !auto_uid.is_empty() {
                st.user_id = auto_uid.clone();
            }
            if !auto_pid.is_empty() {
                st.place_id = auto_pid.clone();
            }
            if !auto_unid.is_empty() {
                st.universe_id = auto_unid.clone();
            }
            (
                st.user_id.clone(),
                st.place_id.clone(),
                st.universe_id.clone(),
                st.token_len,
                st.show_key,
                st.auto_connect,
                st.mcp_key.clone(),
                st.mcp_url.clone(),
                st.busy,
                st.connected,
                st.executed_count,
                st.status.clone(),
                st.last_error.clone(),
            )
        };

        ui.label(RichText::new("Lloyd MCP Key (ถาวร ไม่ลบอัตโนมัติ)").strong());
        ui.label(RichText::new(LLOYD_MCP_WORKER_URL).size(11.0).color(crate::studio_ui::theme::current().text_dim));

        let auto_changed = ui.checkbox(&mut auto_connect, RichText::new("เชื่อมต่อและรับคำสั่งอัตโนมัติ (Auto-connect)").strong()).changed();
        if connected {
            ui.label(RichText::new(format!("● เชื่อมต่อ Worker แล้ว (ดึงคิวทุก 3 วิ · รันแล้ว {executed_count} คำสั่ง)")).size(11.5).color(GREEN));
        } else if auto_connect && !mcp_key.is_empty() {
            let msg = if last_error.is_empty() { "○ กำลังเชื่อมต่อ Worker...".to_string() } else { format!("○ {last_error}") };
            ui.label(RichText::new(msg).size(11.0).color(crate::studio_ui::theme::current().text_dim));
        }
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let mut display_key = mcp_key.clone();
            ui.add(
                egui::TextEdit::singleline(&mut display_key)
                    .password(!show_key)
                    .hint_text("ยังไม่มีคีย์ กดสร้างด้านล่าง")
                    .desired_width(180.0),
            );
            if ui.small_button(if show_key { "ซ่อน" } else { "แสดง" }).clicked() {
                show_key = !show_key;
            }
            if ui.small_button("คัดลอกคีย์").clicked() && !mcp_key.is_empty() {
                ui.ctx().copy_text(mcp_key.clone());
                cloud_mcp_state().lock().unwrap().status = "คัดลอก MCP Key แล้ว".into();
            }
            if ui.small_button("คัดลอก URL").clicked() {
                ui.ctx().copy_text(mcp_url.clone());
                cloud_mcp_state().lock().unwrap().status = "คัดลอก MCP URL แล้ว".into();
            }
        });

        ui.add_space(4.0);
        egui::Grid::new("cloud_mcp_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("User ID:");
            ui.add(egui::TextEdit::singleline(&mut user_id).desired_width(160.0));
            ui.end_row();
            ui.label("Place ID:");
            ui.add(egui::TextEdit::singleline(&mut place_id).hint_text("ID แมพ").desired_width(160.0));
            ui.end_row();
            ui.label("Universe ID:");
            ui.add(egui::TextEdit::singleline(&mut universe_id).hint_text("Universe ID").desired_width(160.0));
            ui.end_row();
            ui.label("Token:");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut token_len, 20, "20");
                ui.selectable_value(&mut token_len, 30, "30");
                ui.selectable_value(&mut token_len, 40, "40");
            });
            ui.end_row();
        });

        {
            let mut st = cloud_mcp_state().lock().unwrap();
            st.user_id = user_id.clone();
            st.place_id = place_id.clone();
            st.universe_id = universe_id.clone();
            st.token_len = token_len;
            st.show_key = show_key;
            st.auto_connect = auto_connect;
        }
        if auto_changed {
            cloud_mcp_save_disk(&mcp_key, &mcp_url, &place_id, &universe_id, token_len, auto_connect);
            if auto_connect && !mcp_key.is_empty() {
                ensure_cloud_mcp_poller(ui.ctx().clone());
            }
        }

        ui.horizontal(|ui| {
            if ui.add_enabled(!busy, egui::Button::new("สร้าง / ดึงคีย์ MCP")).clicked() {
                let ctx = ui.ctx().clone();
                let (uid, pid, unid, tlen, ac) = (user_id.clone(), place_id.clone(), universe_id.clone(), token_len, auto_connect);
                cloud_mcp_state().lock().unwrap().busy = true;
                cloud_mcp_state().lock().unwrap().status = "กำลังเชื่อมต่อ Worker...".into();
                std::thread::spawn(move || {
                    let agent = lloyd_account::http::agent(
                        ureq::Agent::config_builder()
                            .http_status_as_error(false)
                            .timeout_connect(Some(std::time::Duration::from_secs(15)))
                            .timeout_recv_response(Some(std::time::Duration::from_secs(30)))
                            .build(),
                    );
                    let body = serde_json::json!({
                        "userId": uid,
                        "placeId": pid,
                        "universeId": unid,
                        "tokenLength": tlen,
                        "forceNew": false,
                    }).to_string();
                    let create_url = format!("{LLOYD_MCP_WORKER_URL}/mcp/create-key");
                    match agent.post(&create_url)
                        .header("Content-Type", "application/json")
                        .send(body.as_bytes())
                    {
                        Ok(mut resp) => {
                            let raw = resp.body_mut().read_to_string().unwrap_or_default();
                            let mut st = cloud_mcp_state().lock().unwrap();
                            st.busy = false;
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                                if let Some(k) = v.get("mcpKey").and_then(|x| x.as_str()) {
                                    let u = v.get("mcpUrl").and_then(|x| x.as_str())
                                        .map(str::to_string)
                                        .unwrap_or_else(|| format!("{LLOYD_MCP_WORKER_URL}/mcp"));
                                    st.mcp_key = k.to_string();
                                    st.mcp_url = u.clone();
                                    st.status = "บันทึกและเริ่มรับคำสั่งอัตโนมัติแล้ว".into();
                                    cloud_mcp_save_disk(k, &u, &pid, &unid, tlen, ac);
                                } else {
                                    st.status = format!("ผิดพลาด: {}", v.get("error").and_then(|x| x.as_str()).unwrap_or(&raw));
                                }
                            } else {
                                st.status = format!("ตอบกลับผิดรูปแบบ: {raw}");
                            }
                        }
                        Err(e) => {
                            let mut st = cloud_mcp_state().lock().unwrap();
                            st.busy = false;
                            st.status = format!("เชื่อมต่อไม่สำเร็จ: {e}");
                        }
                    }
                    ctx.request_repaint();
                });
            }
            if ui.add_enabled(!busy && !user_id.is_empty(), egui::Button::new("โหลดคีย์เดิม")).clicked() {
                let ctx = ui.ctx().clone();
                let uid = user_id.clone();
                cloud_mcp_state().lock().unwrap().busy = true;
                cloud_mcp_state().lock().unwrap().status = "กำลังโหลดคีย์เดิม...".into();
                std::thread::spawn(move || {
                    let agent = lloyd_account::http::agent(
                        ureq::Agent::config_builder()
                            .http_status_as_error(false)
                            .timeout_connect(Some(std::time::Duration::from_secs(15)))
                            .timeout_recv_response(Some(std::time::Duration::from_secs(30)))
                            .build(),
                    );
                    let get_url = format!("{LLOYD_MCP_WORKER_URL}/mcp/my-key?userId={uid}");
                    match agent.get(&get_url).call() {
                        Ok(mut resp) => {
                            let raw = resp.body_mut().read_to_string().unwrap_or_default();
                            let mut st = cloud_mcp_state().lock().unwrap();
                            st.busy = false;
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                                if let Some(k) = v.get("mcpKey").and_then(|x| x.as_str()) {
                                    let u = v.get("mcpUrl").and_then(|x| x.as_str())
                                        .map(str::to_string)
                                        .unwrap_or_else(|| format!("{LLOYD_MCP_WORKER_URL}/mcp"));
                                    st.mcp_key = k.to_string();
                                    st.mcp_url = u.clone();
                                    st.status = "โหลดคีย์เดิมและเริ่มรับคำสั่งอัตโนมัติแล้ว".into();
                                    let pid = st.place_id.clone();
                                    let unid = st.universe_id.clone();
                                    let tlen = st.token_len;
                                    let ac = st.auto_connect;
                                    cloud_mcp_save_disk(k, &u, &pid, &unid, tlen, ac);
                                } else {
                                    st.status = "ยังไม่พบคีย์ของ User ID นี้".into();
                                }
                            } else {
                                st.status = format!("ตอบกลับผิดรูปแบบ: {raw}");
                            }
                        }
                        Err(e) => {
                            let mut st = cloud_mcp_state().lock().unwrap();
                            st.busy = false;
                            st.status = format!("โหลดไม่สำเร็จ: {e}");
                        }
                    }
                    ctx.request_repaint();
                });
            }
        });

        if !status.is_empty() {
            ui.label(RichText::new(status).size(11.5).color(GREEN));
        }
    }
}
