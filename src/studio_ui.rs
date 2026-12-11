//! Studio's window chrome, matched to an offline Studio (references in
//! checks/ui/studio): the menu bar (File, Edit, View, Plugins, Test, Window,
//! Help with Studio's items, order and shortcuts), the top row (run type,
//! Play / Pause / Stop on the left, the ribbon tabs in the middle, the
//! account at the right) and the ribbon tabs (Home, Model, Avatar, UI,
//! Script, Plugins). What lloyd can't do yet is shown disabled, never
//! left out or faked. Names and icons are lloyd's own (Tabler, crates/lloyd-engine/src/ti.rs).
//!
//! This file: the state and the menus' contents; studio_actions.rs: what
//! each item does; studio_ribbon.rs: the top row and the ribbon.

#[path = "theme.rs"]
pub mod theme;

use std::collections::HashSet;
use std::path::PathBuf;

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::app::Tab;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RibbonTab {
    Home,
    Model,
    Avatar,
    Ui,
    Script,
    Plugins,
}

impl RibbonTab {
    pub const ALL: [RibbonTab; 6] = [
        RibbonTab::Home,
        RibbonTab::Model,
        RibbonTab::Avatar,
        RibbonTab::Ui,
        RibbonTab::Script,
        RibbonTab::Plugins,
    ];
    pub fn label(self) -> &'static str {
        match self {
            RibbonTab::Home => "หน้าหลัก",
            RibbonTab::Model => "โมเดล",
            RibbonTab::Avatar => "อวาตาร์",
            RibbonTab::Ui => "UI",
            RibbonTab::Script => "สคริปต์",
            RibbonTab::Plugins => "ปลั๊กอิน",
        }
    }
}

/// Studio's test drop-down: what the Play button starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunType {
    Test,
    TestHere,
    Run,
    ServerClients,
}

impl RunType {
    pub const ALL: [RunType; 4] = [RunType::Test, RunType::TestHere, RunType::Run, RunType::ServerClients];
    pub fn label(self) -> &'static str {
        match self {
            RunType::Test => "Test",
            RunType::TestHere => "Test Here",
            RunType::Run => "Run",
            RunType::ServerClients => "Server & Clients",
        }
    }
    /// Server & Clients needs several client processes: not in lloyd yet.
    pub fn available(self) -> bool {
        self != RunType::ServerClients
    }
}

/// The Insert Object popup (Explorer row "+", Window > Insert Object).
pub struct InsertPopup {
    pub parent: rbx_dom_weak::types::Ref,
    pub at: egui::Pos2,
    pub query: String,
    pub opened_frame: u64,
}

pub struct UiState {
    pub tab: RibbonTab,
    pub run_type: RunType,
    /// Dock panels to open / close at the end of the frame (None = toggle).
    pub panel_requests: Vec<(Tab, Option<bool>)>,
    /// Panels open in the dock last frame (their menu checkmarks).
    pub panels_open: HashSet<&'static str>,
    /// Pop out / dock back / move between panel windows, done at the end
    /// of the frame (src/panels.rs).
    pub dock_moves: Vec<crate::panels::DockMove>,
    /// Main-window tabs in a floating window inside it (their pop-out
    /// button docks them back).
    pub floating_tabs: Vec<Tab>,
    pub minimized_tabs: Vec<Tab>,
    pub minimize_requests: Vec<Tab>,
    pub restore_requests: Vec<Tab>,
    pub minimized_tray_collapsed: bool,
    /// The panel windows last frame: key and tabs (menus and the self-test).
    pub popped: Vec<(String, Vec<Tab>)>,
    /// The tabs in the 3D view's tab group last frame.
    pub viewport_group: Vec<Tab>,
    /// Another tab (a script) was in front of the 3D view last frame.
    pub viewport_hidden: bool,
    /// How the panel windows were shown last frame (`Immediate`: real OS
    /// windows; `EmbeddedWindow`: the backend can't, so inside the main one).
    pub popped_class: Option<egui::ViewportClass>,
    pub zoom: f32,
    pub show_gui: bool,
    pub show_view_selector: bool,
    /// View > Play Fills the Screen: a played game alone over the window
    /// (LloydApp::play_fills_screen); on by default on a phone or
    /// tablet, LLOYD_PLAY_FULL=1 / 0 sets it.
    pub play_full: bool,
    pub grid_size: f32,
    pub about: bool,
    /// View > GPU Driver (src/graphics_settings.rs).
    pub graphics_settings: bool,
    /// File > Studio Settings (src/studio_settings.rs).
    pub studio_settings: crate::studio_settings::Dialog,
    pub insert_popup: Option<InsertPopup>,
    pub tools: crate::studio_panels::studio_tools_panels::StudioToolsState,
    pub anim: crate::studio_panels::anim_editor::AnimEditorState,
    pub recent: Vec<PathBuf>,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            tab: RibbonTab::Home,
            run_type: RunType::Test,
            panel_requests: Vec::new(),
            panels_open: HashSet::new(),
            dock_moves: Vec::new(),
            floating_tabs: Vec::new(),
            minimized_tabs: Vec::new(),
            minimize_requests: Vec::new(),
            restore_requests: Vec::new(),
            minimized_tray_collapsed: false,
            popped: Vec::new(),
            viewport_group: Vec::new(),
            viewport_hidden: false,
            popped_class: None,
            zoom: 1.0,
            show_gui: true,
            show_view_selector: lloyd_core::lloyd_settings::show_view_selector(),
            play_full: match std::env::var("LLOYD_PLAY_FULL").ok().as_deref() {
                Some("0") => false,
                Some(_) => true,
                None => cfg!(target_os = "android"),
            },
            grid_size: lloyd_core::mech::GRID_SPACING,
            about: false,
            graphics_settings: false,
            studio_settings: Default::default(),
            insert_popup: None,
            tools: Default::default(),
            anim: Default::default(),
            recent: load_recent(),
        }
    }
}

fn recent_file() -> PathBuf {
    let base = lloyd_core::paths::config();
    base.join("lloyd").join("recent.txt")
}

fn load_recent() -> Vec<PathBuf> {
    std::fs::read_to_string(recent_file())
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .take(10)
        .collect()
}

/// Remembers an opened file or folder for File > Recent (newest first).
/// Test runs (LLOYD_NO_RECENT; the harness sets it) don't.
pub fn remember_recent(ui: &mut UiState, p: &std::path::Path) {
    if std::env::var_os("LLOYD_NO_RECENT").is_some() {
        return;
    }
    let p = p.to_path_buf();
    ui.recent.retain(|r| *r != p);
    ui.recent.insert(0, p);
    ui.recent.truncate(10);
    save_recent(ui);
}

/// Writes File > Recent (the Start Page's Remove from Recent too).
pub fn save_recent(ui: &UiState) {
    if std::env::var_os("LLOYD_NO_RECENT").is_some() {
        return;
    }
    let f = recent_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let text: String = ui.recent.iter().map(|p| format!("{}\n", p.display())).collect();
    let _ = std::fs::write(f, text);
}

/// A menu entry: (label, shortcut, action), a separator, or a submenu.
pub enum M {
    I(&'static str, &'static str, &'static str),
    S,
    Sub(&'static str, &'static [M]),
}
use M::{Sub, I, S};

pub const FILE: &[M] = &[
    I("สร้างใหม่", "Ctrl+N", "new"),
    I("เปิดจากไฟล์", "Ctrl+O", "open"),
    I("เปิดจาก Roblox", "Ctrl+Shift+O", "open_roblox"),
    I("บันทึกเป็นโฟลเดอร์โปรเจกต์…", "", "export_project"),
    I("ตั้งค่าโปรเจกต์…", "", "project_settings"),
    Sub("ล่าสุด", &[]),
    S,
    I("ปิดแมพ", "Ctrl+F4", "close_place"),
    S,
    I("นำเข้า 3D…", "Ctrl+M", "import_3d"),
    I("นำเข้าโมเดล Roblox…", "", "import_model"),
    I("นำเข้าแอนิเมชัน…", "", "import_animation"),
    I("นำเข้ารูปภาพ…", "", "import_image"),
    I("นำเข้าเสียง…", "", "import_audio"),
    I("นำเข้าสคริปต์…", "", "import_script"),
    I("ส่งออกเป็น .obj", "", "export_obj"),
    I("ส่งออกเป็น glTF", "", "export_gltf"),
    S,
    I("บันทึกลงไฟล์", "", "save"),
    I("บันทึกไฟล์เป็น…", "Ctrl+Shift+S", "save_as"),
    I("บันทึกลง Roblox", "", "save_roblox"),
    I("บันทึกลง Roblox เป็น…", "", "save_roblox_as"),
    S,
    I("เผยแพร่เกม", "Alt+P", "publish"),
    I("เผยแพร่เป็น…", "", "publish_as"),
    I("จัดการผู้เข้าเล่น", "", "manage_audience"),
    S,
    I("ตั้งค่าเกม", "", "experience_settings"),
    I("ตั้งค่าอวาตาร์", "", "avatar_settings"),
    I("เปิดการตั้งค่า", "", "open_configs"),
    S,
    I("ตั้งค่าโปรแกรม", "Alt+S", "studio_settings"),
    I("Beta Features", "", "beta_features"),
    I("Customize Shortcuts", "", "customize_shortcuts"),
    S,
    I("Open Auto Saves", "", "auto_saves"),
    S,
    I("About Lloyd Studio", "", "about"),
    I("Restart Lloyd Studio", "", "restart"),
    S,
    I("Exit", "", "exit"),
];

pub const EDIT: &[M] = &[
    I("เลิกทำ", "Ctrl+Z", "undo"),
    I("ทำซ้ำ", "Ctrl+Y", "redo"),
    S,
    I("ตัด", "Ctrl+X", "cut"),
    I("คัดลอก", "Ctrl+C", "copy"),
    I("วาง", "Ctrl+V", "paste"),
    I("วางลงใน", "Ctrl+Shift+V", "paste_into"),
    I("วางที่ตำแหน่งเดิม", "", "paste_original"),
    I("วางลงในตำแหน่งเดิม", "", "paste_into_original"),
    I("ทำซ้ำวัตถุ", "Ctrl+D", "duplicate"),
    I("ลบ", "Del", "delete"),
    S,
    Sub("จัดกลุ่ม", &[I("Group as Model", "Ctrl+G", "group"), I("Group as Folder", "Ctrl+Alt+G", "group_folder")]),
    I("แยกกลุ่ม", "Ctrl+U", "ungroup"),
    Sub("ล็อก", &[I("Lock Selection", "Alt+L", "lock"), I("Lock Tool", "", "lock_tool")]),
    I("ปลดล็อกทั้งหมด", "", "unlock_all"),
    Sub("ยึดตำแหน่ง", &[I("Anchor Selection", "Alt+A", "anchor"), I("Anchor Tool", "", "anchor_tool")]),
    I("เลือกทั้งหมด", "Ctrl+A", "select_all"),
    S,
    I("แปลงเป็นแพ็กเกจ", "", "convert_package"),
    I("อัปเดตแพ็กเกจล่าสุด", "", "latest_package"),
    S,
    I("บันทึกเป็นค่าเริ่มต้น", "", "default_instance"),
    S,
    I("จัดรูปแบบเอกสาร", "", "format_document"),
    I("จัดรูปแบบที่เลือก", "Alt+Shift+F", "format_selection"),
    I("เพิ่มย่อหน้า", "Ctrl+]", "indent"),
    I("ลดย่อหน้า", "Ctrl+[", "unindent"),
];

pub const VIEW: &[M] = &[
    I("ซูมเข้า", "Ctrl+=", "zoom_in"),
    I("ซูมออก", "Ctrl+-", "zoom_out"),
    I("เต็มหน้าจอ", "F11", "full_screen"),
    I("เล่นแบบเต็มหน้าจอ", "", "play_full"),
    // Which adapter and driver draw the 3D view; on Android the Mesa
    // driver switch (src/graphics_settings.rs). The quality settings are
    // File > Studio Settings > lloyd > Performance.
    I("ข้อมูล GPU และจอแสดงผล...", "", "graphics_settings"),
    I("แสดงค่าประสิทธิภาพ", "", "perf_overlay"),
    I("จอยสติ๊กบนหน้าจอ", "", "editor_joystick"),
    I("หน้าต่างลอยสำหรับมือถือ", "", "mobile_floating_windows"),
    I("ตัวชี้เมาส์จำลอง", "", "virtual_mouse"),
    S,
    I("แสดงลูกบาศก์มุมมอง", "", "view_selector"),
    I("แสดงทิศทางลม", "", "wind_direction"),
    Sub("แสดงเส้นตาราง", &[
        I("แสดงเส้นตาราง", "Alt+G", "show_grid"),
        I("2 Studs", "", "grid_2"),
        I("4 Studs", "", "grid_4"),
        I("16 Studs", "", "grid_16"),
    ]),
    I("แสดงพื้นผิวตาราง", "", "grid_material"),
    I("แสดงเส้นโครงลวด", "", "wireframe"),
    I("แสดง UI", "", "show_ui"),
    S,
    I("แสดงรอยเชื่อม (Weld)", "Alt+W", "show_welds"),
    I("แสดงรายละเอียดข้อต่อ", "Alt+D", "constraint_details"),
    S,
    I("กางโค้ดทั้งหมด", "Ctrl+E", "expand_folds"),
    I("พับโค้ดทั้งหมด", "Ctrl+Shift+E", "collapse_folds"),
    I("สลับคอมเมนต์", "Ctrl+/", "toggle_comment"),
    S,
    I("ถ่ายภาพหน้าจอ", "", "screenshot"),
    I("ตัววัดประสิทธิภาพ", "Ctrl+F6", "microprofiler"),
    S,
    I("ปิดเสียง", "", "mute"),
];

pub const PLUGINS: &[M] = &[
    I("จัดการปลั๊กอิน", "", "manage_plugins"),
    I("นำเข้าปลั๊กอิน...", "", "import_local_plugin"),
    I("โฟลเดอร์ปลั๊กอิน", "", "plugins_folder"),
    S,
    I("บันทึกเป็นปลั๊กอินในเครื่อง", "", "save_local_plugin"),
    I("เผยแพร่เป็นปลั๊กอิน", "", "publish_plugin"),
];

pub const TEST: &[M] = &[
    Sub("เริ่มการทดสอบ", &[
        I("Test", "F5", "test"),
        I("Test Here", "", "test_here"),
        I("Run", "F8", "run"),
        I("Server and Clients", "F7", "server_clients"),
        I("Team Test", "", "team_test"),
    ]),
    S,
    I("จำลองอุปกรณ์", "", "device_simulator"),
    I("จำลองจอยเกม", "", "controller_emulator"),
    I("จำลองผู้เล่น", "", "player_emulator"),
    S,
    Sub("ดีบักข้อผิดพลาด", &[
        I("Never", "", "break_never"),
        I("On Unhandled Exceptions", "", "break_unhandled"),
        I("On All Exceptions", "", "break_all"),
    ]),
    I("โหลดสคริปต์ใหม่", "Ctrl+R", "reload_script"),
    S,
    I("สลับมุมมอง Client/Server", "", "toggle_client_server"),
    I("แสดงหน้าจอ Client", "", "client_viewport"),
    I("แสดง/ซ่อนหน้าจอ Server", "", "server_viewport"),
    I("เพิ่มผู้เล่นจำลอง", "", "add_clients"),
    S,
    I("หยุดชั่วคราว", "", "pause"),
    I("หยุด Client/Server ชั่วคราว", "", "pause_side"),
    S,
    I("หยุดทดสอบ", "Shift+F5", "stop"),
    I("จบเซสชัน", "", "end_session"),
    I("ออกจาก Client", "", "exit_client"),
];

pub const WINDOW: &[M] = &[
    I("กล่องเครื่องมือ (Toolbox)", "", "toolbox"),
    I("ซิงก์ไฟล์", "", "file_sync"),
    I("คุณสมบัติ (Properties)", "", "panel_properties"),
    I("ตัวสำรวจ (Explorer)", "Alt+X", "panel_explorer"),
    I("หน้าต่างผลลัพธ์ (Output)", "", "panel_output"),
    I("ประวัติการทำงาน", "", "activity_history"),
    I("จัดการไฟล์ (Assets)", "", "asset_manager"),
    I("แทรกวัตถุ", "", "insert_object"),
    S,
    Sub("3D", &[
        I("Align", "", "align"),
        I("Collision Groups", "", "collision_groups"),
        I("Material", "", "material_manager"),
        I("Material Generator", "", "material_generator"),
        I("Terrain", "", "terrain_editor"),
    ]),
    Sub("Avatar", &[I("Clip Editor", "", "clip_editor"), I("Accessory", "", "accessory_editor"), I("Setup", "", "avatar_setup")]),
    Sub("Audio", &[I("View Sounds", "", "audio_discovery")]),
    Sub("Collaboration", &[I("Live Collaborators", "", "live_collaborators"), I("Invite Collaborators", "", "invite_collaborators")]),
    Sub("Debug", &[I("Breakpoints", "", "breakpoints"), I("Call Stack", "", "call_stack"), I("Watch", "", "watch")]),
    Sub("Localization", &[I("Localization Tools", "", "localization_tools")]),
    Sub("สรุปประสิทธิภาพ", &[
        I("Performance Diagnostics", "", "perf_diagnostics"),
        I("ตัววัดประสิทธิภาพ", "Ctrl+F6", "microprofiler"),
        I("Network Summary", "Ctrl+Shift+F3", "net_summary"),
        I("สรุปประสิทธิภาพ", "Ctrl+Shift+F5", "perf_summary"),
        I("Physics", "Ctrl+Shift+F4", "physics_stats"),
        I("Render", "Ctrl+Shift+F2", "render_stats"),
        I("Stats", "Ctrl+Shift+F1", "stats"),
        I("Scene Analysis", "", "scene_analysis"),
    ]),
    Sub("Script", &[
        I("Command Bar", "", "command_bar"),
        I("Drafts", "", "drafts"),
        I("Find in Place", "", "find_in_place"),
        I("Object Browser", "", "object_browser"),
        I("Analysis", "", "script_analysis"),
        I("Script Activity", "", "script_activity"),
        I("Run Script", "", "run_script"),
        I("Tag Editor", "", "tag_editor"),
        I("Task Scheduler", "", "task_scheduler"),
    ]),
    S,
    I("จัดหน้าต่างเข้าขอบทั้งหมด", "", "dock_all"),
    I("Reset Layout", "", "reset_layout"),
];

pub const HELP: &[M] = &[
    I("คู่มือการใช้งาน", "", "documentation"),
    I("บทเรียนสอนทำ", "", "tutorials"),
    I("ฟอรัมนักพัฒนา", "", "developer_forum"),
    S,
    I("ทัวร์แนะนำการใช้งาน", "", "studio_tour"),
    S,
    I("เปิดโฟลเดอร์บันทึก (Logs)", "", "logs_folder"),
];

pub const MENUS: &[(&str, &[M])] = &[
    ("ไฟล์", FILE),
    ("แก้ไข", EDIT),
    ("มุมมอง", VIEW),
    ("ปลั๊กอิน", PLUGINS),
    ("ทดสอบ", TEST),
    ("หน้าต่าง", WINDOW),
    ("ช่วยเหลือ", HELP),
];

/// A shortcut as this system writes it. The tables use Studio's Windows
/// names, and "Ctrl" is the command key (egui's COMMAND): on macOS
/// "Ctrl+Shift+S" shows as "⇧⌘S" and "Alt+P" as "Option+P", in Apple modifier
/// order, like Studio for Mac; elsewhere unchanged.
pub fn shortcut_label(s: &str) -> std::borrow::Cow<'_, str> {
    if !cfg!(target_os = "macos") || s.is_empty() {
        return s.into();
    }
    mac_shortcut_label(s).into()
}

fn mac_shortcut_label(s: &str) -> String {
    let parts: Vec<&str> = s.split('+').collect();
    let (key, mods) = (parts[parts.len() - 1], &parts[..parts.len() - 1]);
    let mut out = String::new();
    for (name, sym) in [("Alt", "Option+"), ("Shift", "⇧"), ("Ctrl", "⌘")] {
        if mods.contains(&name) {
            out.push_str(sym);
        }
    }
    out.push_str(match key {
        "Del" => "Delete",
        k => k,
    });
    out
}

/// Shortcut text ("Ctrl+Shift+V", "Alt+P", "F5", "Del") → egui shortcut.
pub fn parse_shortcut(s: &str) -> Option<KeyboardShortcut> {
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split('+').collect();
    let (key, mods) = (parts.last().copied().unwrap_or(""), &parts[..parts.len() - 1]);
    let mut m = Modifiers::NONE;
    for p in mods {
        match *p {
            "Ctrl" => m = m | Modifiers::COMMAND,
            "Shift" => m = m | Modifiers::SHIFT,
            "Alt" => m = m | Modifiers::ALT,
            _ => return None,
        }
    }
    let k = match key {
        "Del" => Key::Delete,
        "=" => Key::Equals,
        "-" => Key::Minus,
        "/" => Key::Slash,
        "]" => Key::CloseBracket,
        "[" => Key::OpenBracket,
        other => Key::from_name(other)?,
    };
    Some(KeyboardShortcut::new(m, k))
}

/// Every (shortcut, action) in the menus, most modifiers first (so
/// Ctrl+Shift+V is taken before Ctrl+V). The menus are a static table, so
/// this is worked out once (it was parsed every frame).
pub fn menu_shortcuts() -> &'static [(KeyboardShortcut, &'static str)] {
    static ALL: std::sync::OnceLock<Vec<(KeyboardShortcut, &'static str)>> = std::sync::OnceLock::new();
    ALL.get_or_init(build_menu_shortcuts)
}

fn build_menu_shortcuts() -> Vec<(KeyboardShortcut, &'static str)> {
    fn walk(items: &'static [M], out: &mut Vec<(KeyboardShortcut, &'static str)>) {
        for m in items {
            match m {
                I(_, sc, a) => {
                    if let Some(k) = parse_shortcut(sc) {
                        out.push((k, a));
                    }
                }
                Sub(_, items) => walk(items, out),
                S => {}
            }
        }
    }
    let mut out = Vec::new();
    for (_, items) in MENUS {
        walk(items, &mut out);
    }
    // An action listed in two menus (MicroProfiler: View and Window) binds once.
    let mut seen = Vec::new();
    out.retain(|(k, a)| {
        let dup = seen.contains(&(*k, *a));
        seen.push((*k, *a));
        !dup
    });
    out.sort_by_key(|(k, _)| {
        std::cmp::Reverse(k.modifiers.command as u8 + k.modifiers.shift as u8 + k.modifiers.alt as u8)
    });
    out
}

pub fn menu_rect_key(title: &str) -> &'static str {
    match title {
        "File" => "menu.File",
        "Edit" => "menu.Edit",
        "View" => "menu.View",
        "Plugins" => "menu.Plugins",
        "Test" => "menu.Test",
        "Window" => "menu.Window",
        _ => "menu.Help",
    }
}

pub fn tab_rect_key(t: RibbonTab) -> &'static str {
    match t {
        RibbonTab::Home => "tab.Home",
        RibbonTab::Model => "tab.Model",
        RibbonTab::Avatar => "tab.Avatar",
        RibbonTab::Ui => "tab.UI",
        RibbonTab::Script => "tab.Script",
        RibbonTab::Plugins => "tab.Plugins",
    }
}

pub fn run_type_key(t: RunType) -> &'static str {
    match t {
        RunType::Test => "runtype.Test",
        RunType::TestHere => "runtype.TestHere",
        RunType::Run => "runtype.Run",
        RunType::ServerClients => "runtype.ServerClients",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_shortcut_labels() {
        assert_eq!(mac_shortcut_label("Ctrl+Shift+S"), "⇧⌘S");
        assert_eq!(mac_shortcut_label("Ctrl+Alt+F6"), "Option+⌘F6");
        assert_eq!(mac_shortcut_label("Alt+P"), "Option+P");
        assert_eq!(mac_shortcut_label("F5"), "F5");
        assert_eq!(mac_shortcut_label("Del"), "Delete");
    }

    /// Every menu shortcut parses.
    #[test]
    fn shortcuts_parse() {
        fn walk(items: &[M], bad: &mut Vec<String>) {
            for m in items {
                match m {
                    I(l, sc, _) if !sc.is_empty() && parse_shortcut(sc).is_none() => bad.push(format!("{l}: {sc}")),
                    Sub(_, s) => walk(s, bad),
                    _ => {}
                }
            }
        }
        let mut bad = Vec::new();
        for (_, items) in MENUS {
            walk(items, &mut bad);
        }
        assert!(bad.is_empty(), "unparsed shortcuts: {bad:?}");
    }
}
