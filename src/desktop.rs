use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use muda::MenuEvent;
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Fullscreen, Icon, Window, WindowBuilder, WindowId};
use tray_icon::{MouseButton, TrayIconBuilder, TrayIconEvent};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "windows")]
use wry::WebViewBuilderExtWindows;

use crate::ai_center::{format_ai_center_render_js, AiCenterIpcMessage, AI_CENTER_HTML};
use crate::ai_proxy::{
    analyze_rejection_and_no_interview, auto_rewrite_resume_from_jd_stats, diagnose_ai_models,
    discover_local_magpie, execute_ai_hr_reply, execute_ai_quick_assist, execute_ai_resume_chat,
    execute_streaming_ai_fetch, generate_interview_prep, generate_tailored_resume_html,
    optimize_resume_from_jd_stats, render_plain_resume_to_a4_html, AiQuickAssistRequest,
    AiTailorResumeRequest,
};
use crate::amap::{AmapCommuteRequest, AmapService};
use crate::app_settings::{AppSettings, DeliveryLedger, ProxyMode, ScheduleConfig};
use crate::audit::{AuditEvent, AuditLogger};
use crate::backup::{
    default_app_data_dir, default_backup_filename, export_backup_zip, restore_backup_zip,
};
use crate::bridge::{
    format_comctx_delivery_js, format_pdf_result_delivery_js, resolve_app_icon_path,
    resolve_extension_dir, ExtensionBundle, IpcRequest, EMBEDDED_ICON_PNG,
};
use crate::comctx::ComctxProvider;
use crate::dashboard::{format_dashboard_render_js, DashboardIpcMessage, DASHBOARD_HTML};
use crate::dialogs::{
    show_message_box, show_open_backup_dialog, show_open_resume_dialog, show_save_backup_dialog,
    show_save_csv_dialog, show_save_pdf_dialog,
};
use crate::resume_parser::{extract_text_from_pdf_bytes, extract_text_from_resume_file};
use crate::http_client::BackgroundHttpClient;
use crate::image_store::ImageStore;
use crate::installer::{create_desktop_shortcut_for_current_exe, export_editable_extension_dir};
use crate::logger::RuntimeLogger;
use crate::menu::{build_tray_menu, AppMenuAction};
use crate::multi_platform::MULTI_PLATFORM_HELPER_JS;
use crate::notify::{play_alert_beep, send_windows_notification};
use crate::pdf::{
    handle_save_pdf_with_picker, render_html_to_pdf_file, PdfSaveRequest, PdfSaveResult,
};
use crate::power_hotkey::{set_prevent_sleep, spawn_boss_key_listener};
use crate::proxy::{build_webview_browser_args_for_mode, detect_system_proxy};
use crate::remote_hub::{search_remote_hub, RemoteHubIpcMessage, REMOTE_HUB_HTML};
use crate::storage::ExtensionStorage;
use crate::tabs::{
    content_bounds, format_tab_sync_js, tab_bar_bounds, PlatformTab, TabBarIpcMessage,
    TAB_BAR_HTML,
};
use crate::url_policy::{
    classify_ai_window_open, classify_main_window_open, is_boss_login_oauth_url,
    is_supported_job_platform_url, is_trusted_ai_console_url, WindowOpenDisposition, AI_PARTITION,
    CHAT_URL, JOBS_URL, PARTITION, RESUME_URL, START_URL,
};
use crate::window_state::WindowState;

#[derive(Debug, Clone)]
pub enum UserEvent {
    /// Evaluate JavaScript in the Boss main WebView
    EvaluateMainJs(String),
    /// Evaluate JavaScript in a specific platform tab WebView
    EvaluatePlatformJs(PlatformTab, String),
    /// Evaluate JavaScript in the detail preview WebView
    EvaluateDetailJs(String),
    /// Switch to (and lazily create) a platform tab while keeping other tabs alive in background
    SwitchTab(PlatformTab),
    NavigatePlatformUrl(PlatformTab, String),
    /// Evaluate `boss.js` in the Boss WebView when a Boss直聘 page finishes DOM init
    InjectBossJs,
    /// Navigate main WebView to a URL
    NavigateMain(String),
    /// Open or focus a separate Boss detail preview window (job/company/settings)
    OpenDetailWindow(String),
    /// Open or focus the AI Console window at the specified URL
    OpenAiConsole(String),
    /// Focus and flash the main window for human verification
    FocusVerificationWindow(Option<String>),
    /// Reset always-on-top state after verification flash duration (1800ms)
    ClearVerificationTopmost,
    /// Native menu action
    MenuAction(AppMenuAction),
    /// Global Boss Key (Alt+Shift+B) pressed to toggle hide/show
    ToggleBossKey,
    /// Records a delivery into the cross-platform ledger and refreshes dedup/dashboard
    RecordDelivery {
        platform: String,
        company: String,
        job_title: String,
        salary: String,
        job_desc: String,
    },
    UpdateDeliveryGreeting {
        platform: String,
        company: String,
        job_title: String,
        greeting: String,
    },
    UpdateDeliveryStage {
        platform: String,
        company: String,
        job_title: String,
        stage: String,
        hr_note: String,
    },
    /// Triggers a scheduled low-frequency auto-delivery round on BOSS
    TriggerScheduledDelivery { max_per_run: u32 },
    /// Remote control command issued by JobPilot MCP Server / Antigravity Workbench
    RemoteCommand { action: String, max_per_run: u32 },
    /// Lazily spawns/controls the dedicated concurrent BossChat WebView without interrupting Boss job delivery
    EnsureBossChatAutoReply(bool),
    /// Shows a non-intrusive update badge on the top Tab Bar
    NotifyUpdateAvailable { tag: String, url: String },
    /// Dashboard panel IPC action
    DashboardAction(DashboardIpcMessage),
    /// AI & Amap Center panel IPC action
    AiCenterAction(AiCenterIpcMessage),
    /// RemoteHub (GitHub / V2EX / RemoteOK) panel IPC action
    RemoteHubAction(RemoteHubIpcMessage),
    /// BOSS WebView finished fetching online resume
    BossResumeSynced {
        ok: bool,
        text: String,
        error: Option<String>,
    },
    /// Pushes updated custom blacklist & applied companies to all open platform tabs
    BroadcastRuntimeConfig,
}

pub fn load_window_icon() -> Option<Icon> {
    let icon_path = resolve_app_icon_path();
    let img = image::open(&icon_path)
        .or_else(|_| image::load_from_memory(EMBEDDED_ICON_PNG))
        .ok()?
        .into_rgba8();
    let (width, height) = img.dimensions();
    Icon::from_rgba(img.into_raw(), width, height).ok()
}

fn partition_data_dir(partition_name: &str) -> PathBuf {
    let base = dirs::data_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("BossHelper")
        .join("partitions")
        .join(partition_name)
}

pub fn load_tray_icon() -> Option<tray_icon::Icon> {
    let icon_path = resolve_app_icon_path();
    let img = image::open(&icon_path)
        .or_else(|_| image::load_from_memory(EMBEDDED_ICON_PNG))
        .ok()?
        .into_rgba8();
    let (width, height) = img.dimensions();
    tray_icon::Icon::from_rgba(img.into_raw(), width, height).ok()
}

fn save_current_window_state(window: &Window) {
    if window.is_minimized() || window.fullscreen().is_some() {
        return;
    }
    let scale = window.scale_factor();
    let size = window.inner_size().to_logical::<f64>(scale);
    let state = WindowState {
        width: size.width,
        height: size.height,
    };
    state.save_to(&WindowState::default_file_path());
}

fn restore_and_focus_window(window: &Window) {
    if window.is_minimized() {
        window.set_minimized(false);
    }
    window.set_visible(true);
    window.set_focus();
}

fn focus_verification_window(
    window: &Window,
    proxy: &EventLoopProxy<UserEvent>,
    detail: Option<&str>,
) {
    restore_and_focus_window(window);
    window.request_user_attention(Some(tao::window::UserAttentionType::Critical));
    window.set_always_on_top(true);
    play_alert_beep();
    let alert_msg = detail
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("触发 BOSS 安全/人机验证，请手动完成后继续投递");
    send_windows_notification("BossHelper 需要人机验证", alert_msg);

    let proxy_clone = proxy.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(1800));
        let _ = proxy_clone.send_event(UserEvent::ClearVerificationTopmost);
    });
}

fn write_runtime_status(state: &str, detail: &str) {
    let dir = default_app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let payload = serde_json::json!({
        "state": state,
        "detail": detail,
        "updatedAt": chrono::Local::now().format("%H:%M:%S").to_string()
    });
    let _ = std::fs::write(dir.join("runtime-status.json"), payload.to_string());
}

pub fn run_desktop_app() -> Result<()> {
    run_desktop_app_with_options(false)
}

pub fn run_desktop_app_with_options(start_hidden: bool) -> Result<()> {
    let logger = RuntimeLogger::default_app_logger();
    logger.log(
        "app-starting",
        if start_hidden {
            "JobPilot silent hidden WebView2 runtime initializing"
        } else {
            "JobPilot Rust desktop runtime initializing"
        },
    );
    write_runtime_status("ready", if start_hidden { "后台静默引擎已就绪" } else { "桌面引擎已就绪" });

    let mut app_settings = AppSettings::load_from(&AppSettings::default_file_path());
    set_prevent_sleep(app_settings.prevent_sleep);
    let ledger = DeliveryLedger::default_app_ledger();
    let audit_logger = AuditLogger::default_app_audit_logger();
    let ipc_audit = audit_logger.clone();

    let storage = ExtensionStorage::default_app_storage()
        .context("初始化本地存储失败")?;
    let image_store = ImageStore::default_app_store()
        .context("初始化图片缓存库失败")?;
    let http_client = BackgroundHttpClient::new();
    http_client.set_proxy_mode(app_settings.proxy_mode);
    let ipc_http_client = http_client.clone();
    let diag_http_client = http_client.clone();
    let settings_http_client = http_client.clone();
    let comctx_provider = Arc::new(
        ComctxProvider::new(storage.clone(), image_store, http_client, logger.clone())
            .with_notify_handler(Arc::new(|payload| {
                let title = payload.title.as_deref().unwrap_or("BossHelper");
                let message = payload.message.as_deref().unwrap_or("");
                send_windows_notification(title, message);
            })),
    );

    let extension_bundle = Arc::new(
        ExtensionBundle::load_default()
            .context("未找到或无法加载桌面版扩展 resources/extension")?,
    );
    let init_script = extension_bundle.build_init_script();
    let boss_eval_script = Arc::new(extension_bundle.build_boss_js_eval_script());

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Shared schedule config for the background golden-hour delivery ticker
    let shared_schedule = Arc::new(parking_lot::RwLock::new(app_settings.schedule.clone()));
    {
        let sched_ref = Arc::clone(&shared_schedule);
        let sched_proxy = proxy.clone();
        thread::spawn(move || {
            let mut last_fired_key = String::new();
            loop {
                thread::sleep(Duration::from_secs(15));
                let cfg: ScheduleConfig = sched_ref.read().clone();
                if !cfg.enabled || cfg.slots.is_empty() {
                    continue;
                }
                let now = chrono::Local::now();
                let hhmm = now.format("%H:%M").to_string();
                let key = format!("{} {}", now.format("%Y-%m-%d"), hhmm);
                if key == last_fired_key {
                    continue;
                }
                let matched = cfg.slots.iter().any(|s| {
                    let clean = s.trim().replace('：', ":");
                    let mut parts = clean.split(':');
                    if let (Some(h), Some(m)) = (parts.next(), parts.next()) {
                        if let (Ok(hn), Ok(mn)) = (h.parse::<u32>(), m.parse::<u32>()) {
                            return format!("{hn:02}:{mn:02}") == hhmm;
                        }
                    }
                    false
                });
                if matched {
                    last_fired_key = key;
                    let _ = sched_proxy.send_event(UserEvent::TriggerScheduledDelivery {
                        max_per_run: cfg.max_per_run.clamp(1, 100),
                    });
                }
            }
        });
    }

    // Background remote-command file watcher for JobPilot MCP / Antigravity Workbench
    {
        let remote_proxy = proxy.clone();
        thread::spawn(move || {
            let cmd_path = default_app_data_dir().join("remote-cmd.json");
            thread::sleep(Duration::from_secs(3));
            loop {
                thread::sleep(Duration::from_millis(1500));
                if let Ok(raw) = std::fs::read_to_string(&cmd_path) {
                    let _ = std::fs::remove_file(&cmd_path);
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        let action = val["action"].as_str().unwrap_or("").trim().to_string();
                        let max_per_run = val["maxPerRun"].as_u64().unwrap_or(20).clamp(1, 120) as u32;
                        if !action.is_empty() {
                            let _ = remote_proxy.send_event(UserEvent::RemoteCommand {
                                action,
                                max_per_run,
                            });
                        }
                    }
                }
            }
        });
    }

    // Silent background update check against GitHub Releases (5s after launch)
    {
        let upd_client = diag_http_client.clone();
        let upd_proxy = proxy.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(5));
            let url = "https://api.github.com/repos/hanyuana/JobPilot/releases/latest";
            let client = upd_client.client_for_url(url);
            if let Ok(resp) = client
                .get(url)
                .header("User-Agent", "JobPilot-Updater")
                .timeout(Duration::from_secs(8))
                .send()
            {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<serde_json::Value>() {
                        let tag = json["tag_name"].as_str().unwrap_or("").trim();
                        let html_url = json["html_url"].as_str().unwrap_or("").trim();
                        let cur = env!("CARGO_PKG_VERSION");
                        let remote_ver = tag.trim_start_matches('v');
                        if !remote_ver.is_empty() && remote_ver != cur && !html_url.is_empty() {
                            let _ = upd_proxy.send_event(UserEvent::NotifyUpdateAvailable {
                                tag: tag.to_string(),
                                url: html_url.to_string(),
                            });
                        }
                    }
                }
            }
        });
    }

    // Register global Boss Key (Alt + Shift + B) to toggle window visibility instantly
    let boss_key_proxy = proxy.clone();
    spawn_boss_key_listener(move || {
        let _ = boss_key_proxy.send_event(UserEvent::ToggleBossKey);
    });

    // Forward muda menu events (tray context menu) into tao event loop
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if let Some(action) = AppMenuAction::from_menu_id(event.id().0.as_str()) {
            let _ = menu_proxy.send_event(UserEvent::MenuAction(action));
        }
    }));

    // System tray icon for background auto-delivery mode
    let tray_menu = build_tray_menu().context("创建系统托盘菜单失败")?;
    let mut tray_builder = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip("JobPilot (右键菜单 / 双击显示主窗口)");
    if let Some(tray_ico) = load_tray_icon() {
        tray_builder = tray_builder.with_icon(tray_ico);
    }
    let _tray_icon = tray_builder.build().ok();
    let tray_proxy = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } = event
        {
            let _ = tray_proxy.send_event(UserEvent::MenuAction(AppMenuAction::ShowMainWindow));
        }
    }));

    let app_icon = load_window_icon();
    let saved_win_state = WindowState::load_from(&WindowState::default_file_path());

    // Main window (restores last saved size, default 1440x920, min 1024x680)
    let main_window = WindowBuilder::new()
        .with_title("JobPilot")
        .with_inner_size(LogicalSize::new(saved_win_state.width, saved_win_state.height))
        .with_min_inner_size(LogicalSize::new(1024.0, 680.0))
        .with_visible(!start_hidden)
        .with_window_icon(app_icon.clone())
        .build(&event_loop)
        .context("创建主窗口失败")?;

    // Top legacy Win32 menu bar intentionally removed in favor of the Apple HIG Tab Bar + Dashboard tools.
    if !app_settings.ai.preference_prompt.trim().is_empty() {
        let _ = storage.storage_set(
            "local:ai-preference",
            serde_json::Value::String(app_settings.ai.preference_prompt.clone()),
        );
    }

    let main_window_id: WindowId = main_window.id();
    let mut main_web_context = WebContext::new(Some(partition_data_dir(PARTITION)));
    let mut overseas_web_context = WebContext::new(Some(partition_data_dir("persist-boss-helper-overseas")));

    let ipc_proxy = proxy.clone();
    let ipc_provider = Arc::clone(&comctx_provider);
    let ipc_logger = logger.clone();
    let ipc_storage = storage.clone();
    let amap_service = AmapService::new();
    let ipc_amap = amap_service.clone();

    let nav_proxy = proxy.clone();
    let popup_proxy = proxy.clone();

    // Domestic recruitment platforms ALWAYS connect directly (--no-proxy-server) so delivery never hits a proxy.
    // Overseas platforms (LinkedIn) and background AI/GitHub APIs follow the Windows system proxy.
    let system_proxy = detect_system_proxy();
    let browser_args = build_webview_browser_args_for_mode(ProxyMode::Direct, None);
    let overseas_browser_args = build_webview_browser_args_for_mode(ProxyMode::SystemProxy, system_proxy.as_ref());
    logger.log(
        "proxy-policy",
        &format!(
            "mode={:?} args={browser_args}",
            app_settings.proxy_mode
        ),
    );

    let initial_scale = main_window.scale_factor();
    let initial_logical = main_window.inner_size().to_logical::<f64>(initial_scale);
    let mut cur_width = initial_logical.width;
    let mut cur_height = initial_logical.height;

    let tab_ipc_proxy = proxy.clone();
    let tab_bar_builder = WebViewBuilder::new_with_web_context(&mut main_web_context)
        .with_html(TAB_BAR_HTML)
        .with_bounds(tab_bar_bounds(cur_width))
        .with_ipc_handler(move |req| {
            if let Ok(msg) = serde_json::from_str::<TabBarIpcMessage>(req.body()) {
                match msg {
                    TabBarIpcMessage::Switch { tab } => {
                        if let Some(target) = PlatformTab::from_id(&tab) {
                            let _ = tab_ipc_proxy.send_event(UserEvent::SwitchTab(target));
                        }
                    }
                    TabBarIpcMessage::Reload => {
                        let _ = tab_ipc_proxy.send_event(UserEvent::MenuAction(AppMenuAction::Reload));
                    }
                    TabBarIpcMessage::OpenUpdate { url } => {
                        let _ = open::that(&url);
                    }
                }
            }
        });
    #[cfg(target_os = "windows")]
    let tab_bar_builder = tab_bar_builder.with_additional_browser_args(&browser_args);

    let tab_bar_webview = tab_bar_builder
        .build_as_child(&main_window)
        .context("初始化顶部标签栏失败")?;

    let main_webview_builder = WebViewBuilder::new_with_web_context(&mut main_web_context)
        .with_url(START_URL)
        .with_bounds(content_bounds(cur_width, cur_height))
        .with_devtools(true)
        .with_initialization_script(&init_script)
        .with_ipc_handler(move |req| {
            let body = req.body();
            let Ok(ipc_msg) = serde_json::from_str::<IpcRequest>(body) else {
                ipc_logger.log("invalid-ipc-message", body);
                return;
            };
            match ipc_msg {
                IpcRequest::Comctx { payload } => {
                    let is_network_call = matches!(
                        payload.path.last().map(String::as_str),
                        Some("request" | "fetch")
                    );
                    if is_network_call {
                        let provider = Arc::clone(&ipc_provider);
                        let proxy_clone = ipc_proxy.clone();
                        thread::spawn(move || {
                            if let Some(resp) = provider.handle_message(payload) {
                                if let Ok(js) = format_comctx_delivery_js(&resp) {
                                    let _ = proxy_clone.send_event(UserEvent::EvaluateMainJs(js));
                                }
                            }
                        });
                    } else if let Some(resp) = ipc_provider.handle_message(payload) {
                        if let Ok(js) = format_comctx_delivery_js(&resp) {
                            let _ = ipc_proxy.send_event(UserEvent::EvaluateMainJs(js));
                        }
                    }
                }
                IpcRequest::VerificationRequired { message } => {
                    let _ = ipc_proxy.send_event(UserEvent::FocusVerificationWindow(message));
                }
                IpcRequest::FocusVerification => {
                    let _ = ipc_proxy.send_event(UserEvent::FocusVerificationWindow(None));
                }
                IpcRequest::SavePdf {
                    request_id,
                    html,
                    file_name,
                } => {
                    let proxy_clone = ipc_proxy.clone();
                    thread::spawn(move || {
                        let result = handle_save_pdf_with_picker(
                            PdfSaveRequest { html, file_name },
                            show_save_pdf_dialog,
                            render_html_to_pdf_file,
                        );
                        if let Ok(js) = format_pdf_result_delivery_js(&request_id, &result) {
                            let _ = proxy_clone.send_event(UserEvent::EvaluateMainJs(js));
                        }
                    });
                }
                IpcRequest::PageReady { url: _ } => {
                    let _ = ipc_proxy.send_event(UserEvent::InjectBossJs);
                }
                IpcRequest::Shortcut { action } => {
                    let mapped = match action.as_str() {
                        "home" => Some(AppMenuAction::NavigateHome),
                        "edit_extension" => Some(AppMenuAction::OpenExtensionEditor),
                        "fullscreen" => Some(AppMenuAction::ToggleFullscreen),
                        _ => None,
                    };
                    if let Some(menu_act) = mapped {
                        let _ = ipc_proxy.send_event(UserEvent::MenuAction(menu_act));
                    }
                }
                IpcRequest::AiFetch(ai_req) => {
                    let client = ipc_http_client.clone();
                    let proxy_clone = ipc_proxy.clone();
                    thread::spawn(move || {
                        execute_streaming_ai_fetch(&client, ai_req, |js| {
                            let _ = proxy_clone.send_event(UserEvent::EvaluateMainJs(js));
                        });
                    });
                }
                IpcRequest::AiQuickAssist(req) => {
                    let st = ipc_storage.clone();
                    let client = ipc_http_client.clone();
                    let proxy_clone = ipc_proxy.clone();
                    thread::spawn(move || {
                        let req_id_json = serde_json::to_string(&req.request_id)
                            .unwrap_or_else(|_| "\"\"".to_string());
                        let (ok, text) = match execute_ai_quick_assist(&st, &client, &req) {
                            Ok(reply) => (true, reply),
                            Err(err) => (false, err),
                        };
                        let text_json =
                            serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".to_string());
                        let js = format!(
                            "window.__BOSS_HELPER_MULTI_AI_RESULT__ && window.__BOSS_HELPER_MULTI_AI_RESULT__({req_id_json}, {ok}, {text_json}); window.__BH_NATIVE_CALLBACK__ && window.__BH_NATIVE_CALLBACK__({req_id_json}, {{ ok: {ok}, text: {text_json} }});"
                        );
                        let _ = proxy_clone.send_event(UserEvent::EvaluateMainJs(js));
                    });
                }
                IpcRequest::AiReplyHr(hr_req) => {
                    let st = ipc_storage.clone();
                    let client = ipc_http_client.clone();
                    let proxy_clone = ipc_proxy.clone();
                    thread::spawn(move || {
                        let req_id_json = serde_json::to_string(&hr_req.request_id)
                            .unwrap_or_else(|_| "\"\"".to_string());
                        let res = execute_ai_hr_reply(&st, &client, &hr_req);
                        if res.ok && res.need_attention {
                            play_alert_beep();
                            let who = if hr_req.company.trim().is_empty() {
                                hr_req.hr_name.trim().to_string()
                            } else {
                                format!("{} · {}", hr_req.hr_name.trim(), hr_req.company.trim())
                            };
                            let preview: String = hr_req
                                .messages
                                .last()
                                .map(|s| s.chars().take(60).collect())
                                .unwrap_or_default();
                            send_windows_notification(
                                &format!("📌 JobPilot {}提醒", res.intent),
                                &format!("{who}\n{preview}"),
                            );
                        }
                        let res_json = serde_json::to_string(&res).unwrap_or_else(|_| {
                            r#"{"ok":false,"action":"ignore","reply":"","intent":"错误","needAttention":false,"error":"序列化失败"}"#.to_string()
                        });
                        let js = format!(
                            "window.__BH_NATIVE_CALLBACK__ && window.__BH_NATIVE_CALLBACK__({req_id_json}, {res_json});"
                        );
                        let _ = proxy_clone.send_event(UserEvent::EvaluateMainJs(js));
                    });
                }
                IpcRequest::AmapCommute(amap_req) => {
                    let client = ipc_http_client.clone();
                    let amap = ipc_amap.clone();
                    let proxy_clone = ipc_proxy.clone();
                    thread::spawn(move || {
                        let req_id_json = serde_json::to_string(&amap_req.request_id)
                            .unwrap_or_else(|_| "\"\"".to_string());
                        let res = amap.evaluate_commute(&client, &amap_req);
                        let res_json = serde_json::to_string(&res)
                            .unwrap_or_else(|_| r#"{"ok":false,"passed":true,"summary":"序列化失败"}"#.to_string());
                        let js = format!(
                            "window.__BH_NATIVE_CALLBACK__ && window.__BH_NATIVE_CALLBACK__({req_id_json}, {res_json});"
                        );
                        let _ = proxy_clone.send_event(UserEvent::EvaluateMainJs(js));
                    });
                }
                IpcRequest::AiTailorPdf(mut tailor_req) => {
                    let st = ipc_storage.clone();
                    let client = ipc_http_client.clone();
                    let proxy_clone = ipc_proxy.clone();
                    thread::spawn(move || {
                        if tailor_req.base_resume.trim().len() < 20 {
                            if let Ok(val) = st.storage_get("local:base-resume", None) {
                                if let Some(saved) = val.as_str() {
                                    tailor_req.base_resume = saved.to_string();
                                }
                            }
                        }
                        let req_id_json = serde_json::to_string(&tailor_req.request_id)
                            .unwrap_or_else(|_| "\"\"".to_string());
                        let result = match generate_tailored_resume_html(&st, &client, &tailor_req) {
                            Ok((html, default_file_name)) => handle_save_pdf_with_picker(
                                PdfSaveRequest {
                                    html,
                                    file_name: Some(default_file_name),
                                },
                                show_save_pdf_dialog,
                                render_html_to_pdf_file,
                            ),
                            Err(err) => PdfSaveResult::err(err),
                        };
                        let res_json = serde_json::to_string(&result)
                            .unwrap_or_else(|_| r#"{"success":false,"error":"序列化失败"}"#.to_string());
                        let js = format!(
                            "window.__BH_NATIVE_CALLBACK__ && window.__BH_NATIVE_CALLBACK__({req_id_json}, {res_json});"
                        );
                        let _ = proxy_clone.send_event(UserEvent::EvaluateMainJs(js));
                    });
                }
                IpcRequest::AiSaveModel {
                    provider,
                    base_url,
                    api_key,
                    model,
                } => {
                    let entry = serde_json::json!([{
                        "key": "default",
                        "name": provider,
                        "data": {
                            "provider": provider,
                            "base_url": base_url,
                            "api_key": api_key,
                            "model": model
                        }
                    }]);
                    let _ = ipc_storage.storage_set("local:conf-model", entry);
                    let _ = ipc_storage.flush();
                }
                IpcRequest::DeliveryRecord {
                    platform,
                    company,
                    job_title,
                    salary,
                    job_desc,
                } => {
                    let _ = ipc_proxy.send_event(UserEvent::RecordDelivery {
                        platform,
                        company,
                        job_title,
                        salary,
                        job_desc,
                    });
                }
                IpcRequest::DeliveryUpdateGreeting {
                    platform,
                    company,
                    job_title,
                    greeting,
                } => {
                    let _ = ipc_proxy.send_event(UserEvent::UpdateDeliveryGreeting {
                        platform,
                        company,
                        job_title,
                        greeting,
                    });
                }
                IpcRequest::DeliveryUpdateStage {
                    platform,
                    company,
                    job_title,
                    stage,
                    hr_note,
                } => {
                    let _ = ipc_proxy.send_event(UserEvent::UpdateDeliveryStage {
                        platform,
                        company,
                        job_title,
                        stage,
                        hr_note,
                    });
                }
                IpcRequest::ResumeSynced { ok, text, error } => {
                    let _ = ipc_proxy.send_event(UserEvent::BossResumeSynced { ok, text, error });
                }
                IpcRequest::ResumePdfSynced {
                    base64_pdf,
                    file_name: _,
                } => {
                    let proxy_clone = ipc_proxy.clone();
                    thread::spawn(move || {
                        use base64::Engine;
                        let result = base64::engine::general_purpose::STANDARD
                            .decode(base64_pdf.trim())
                            .map_err(|e| format!("解码 PDF 数据失败: {e}"))
                            .and_then(|bytes| {
                                extract_text_from_pdf_bytes(&bytes).map_err(|e| e.to_string())
                            });
                        match result {
                            Ok(text) => {
                                let _ = proxy_clone.send_event(UserEvent::BossResumeSynced {
                                    ok: true,
                                    text,
                                    error: None,
                                });
                            }
                            Err(err) => {
                                let _ = proxy_clone.send_event(UserEvent::BossResumeSynced {
                                    ok: false,
                                    text: String::new(),
                                    error: Some(err),
                                });
                            }
                        }
                    });
                }
                IpcRequest::ImportLocalResume => {
                    let _ = ipc_proxy.send_event(UserEvent::DashboardAction(
                        DashboardIpcMessage::ImportLocalResume,
                    ));
                }
                IpcRequest::BossToggleHrAuto { enabled } => {
                    write_runtime_status(
                        if enabled { "hr_auto" } else { "idle" },
                        if enabled {
                            "后台并发自动回复 HR 巡检中"
                        } else {
                            "已暂停后台自动回复 HR"
                        },
                    );
                    let _ = ipc_proxy.send_event(UserEvent::EnsureBossChatAutoReply(enabled));
                }
                IpcRequest::AuditLog {
                    platform,
                    page_url,
                    company,
                    job_title,
                    state_from,
                    state_to,
                    decision_reason,
                    final_action,
                    retry_count,
                    error,
                } => {
                    if let Err(err) = ipc_audit.append(AuditEvent {
                        timestamp: String::new(),
                        timestamp_ms: 0,
                        platform,
                        page_url,
                        company,
                        job_title,
                        state_from,
                        state_to,
                        decision_reason,
                        final_action,
                        retry_count,
                        screenshot_path: String::new(),
                        error,
                    }) {
                        ipc_logger.log("audit-write-failed", &err);
                    }
                }
            }
        })
        .with_navigation_handler(move |url: String| {
            if url == "about:blank"
                || url.starts_with("data:")
                || is_supported_job_platform_url(&url)
                || is_boss_login_oauth_url(&url)
            {
                true
            } else if is_trusted_ai_console_url(&url) {
                let _ = nav_proxy.send_event(UserEvent::OpenAiConsole(url));
                false
            } else {
                let _ = open::that(&url);
                false
            }
        })
        .with_new_window_req_handler(move |url: String, _features| {
            match classify_main_window_open(&url) {
                WindowOpenDisposition::LoadInMainWindow(target) => {
                    let _ = popup_proxy.send_event(UserEvent::NavigateMain(target));
                }
                WindowOpenDisposition::OpenInDetailWindow(target) => {
                    let _ = popup_proxy.send_event(UserEvent::OpenDetailWindow(target));
                }
                WindowOpenDisposition::OpenInAiConsole(target) => {
                    let _ = popup_proxy.send_event(UserEvent::OpenAiConsole(target));
                }
                WindowOpenDisposition::OpenExternal(target) => {
                    let _ = open::that(&target);
                }
            }
            NewWindowResponse::Deny
        });

    #[cfg(target_os = "windows")]
    let main_webview_builder = main_webview_builder.with_additional_browser_args(&browser_args);

    let boss_webview = main_webview_builder
        .build_as_child(&main_window)
        .context("初始化主 WebView 失败")?;

    let mut platform_webviews: HashMap<PlatformTab, WebView> = HashMap::new();
    platform_webviews.insert(PlatformTab::Boss, boss_webview);
    let mut active_tab = PlatformTab::Boss;

    // State for optional secondary windows (AI Console & Boss detail preview)
    let mut ai_console_window: Option<(Window, WebView, WebContext)> = None;
    let mut detail_preview_window: Option<(Window, WebView)> = None;
    let mut zoom_factor: f64 = 1.0;
    let mut has_notified_tray_hide = false;
    let has_tray = _tray_icon.is_some();

    event_loop.run(move |event, event_loop_target, control_flow| {
        *control_flow = ControlFlow::Wait;
        let _keep_tray_alive = &_tray_icon;

        match event {
            Event::NewEvents(StartCause::Init) => {
                logger.log("app-ready", START_URL);
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Resized(physical_size),
                ..
            } if window_id == main_window_id => {
                let scale = main_window.scale_factor();
                let logical = physical_size.to_logical::<f64>(scale);
                if logical.width > 100.0 && logical.height > 100.0 {
                    cur_width = logical.width;
                    cur_height = logical.height;
                    let _ = tab_bar_webview.set_bounds(tab_bar_bounds(cur_width));
                    let c_rect = content_bounds(cur_width, cur_height);
                    for wv in platform_webviews.values() {
                        let _ = wv.set_bounds(c_rect);
                    }
                }
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if window_id == main_window_id {
                    save_current_window_state(&main_window);
                    if has_tray {
                        main_window.set_visible(false);
                        logger.log("main-window-hidden-to-tray", "");
                        if !has_notified_tray_hide {
                            has_notified_tray_hide = true;
                            send_windows_notification(
                                "JobPilot 已隐藏到系统托盘",
                                "程序仍在后台运行，双击右下角托盘图标可恢复窗口，右键可彻底退出。",
                            );
                        }
                    } else {
                        let _ = storage.flush();
                        logger.log("main-window-closed", "");
                        ai_console_window = None;
                        detail_preview_window = None;
                        *control_flow = ControlFlow::Exit;
                    }
                } else if ai_console_window
                    .as_ref()
                    .map(|(w, _, _)| w.id() == window_id)
                    == Some(true)
                {
                    ai_console_window = None;
                } else if detail_preview_window
                    .as_ref()
                    .map(|(w, _)| w.id() == window_id)
                    == Some(true)
                {
                    detail_preview_window = None;
                }
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::EvaluateMainJs(script) => {
                    if let Some(boss_wv) = platform_webviews.get(&PlatformTab::Boss) {
                        let _ = boss_wv.evaluate_script(&script);
                    }
                }
                UserEvent::EvaluatePlatformJs(tab, script) => {
                    if let Some(wv) = platform_webviews.get(&tab) {
                        let _ = wv.evaluate_script(&script);
                    }
                }
                UserEvent::EvaluateDetailJs(script) => {
                    if let Some((_, ref detail_wv)) = detail_preview_window {
                        let _ = detail_wv.evaluate_script(&script);
                    }
                }
                UserEvent::SwitchTab(target_tab) => {
                    // Lazily create target platform child WebView so unused platforms cost 0 MB RAM,
                    // while opened platforms stay alive in background for concurrent auto-delivery.
                    if !platform_webviews.contains_key(&target_tab) {
                        if target_tab == PlatformTab::Dashboard {
                            let dash_proxy = proxy.clone();
                            let dash_builder = WebViewBuilder::new_with_web_context(&mut main_web_context)
                                .with_html(DASHBOARD_HTML)
                                .with_bounds(content_bounds(cur_width, cur_height))
                                .with_ipc_handler(move |req| {
                                    if let Ok(msg) = serde_json::from_str::<DashboardIpcMessage>(req.body()) {
                                        let _ = dash_proxy.send_event(UserEvent::DashboardAction(msg));
                                    }
                                });
                            #[cfg(target_os = "windows")]
                            let dash_builder = dash_builder.with_additional_browser_args(&browser_args);
                            if let Ok(wv) = dash_builder.build_as_child(&main_window) {
                                platform_webviews.insert(PlatformTab::Dashboard, wv);
                            }
                        } else if target_tab == PlatformTab::AiCenter {
                            let ac_proxy = proxy.clone();
                            let ac_builder = WebViewBuilder::new_with_web_context(&mut main_web_context)
                                .with_html(AI_CENTER_HTML)
                                .with_bounds(content_bounds(cur_width, cur_height))
                                .with_ipc_handler(move |req| {
                                    if let Ok(msg) = serde_json::from_str::<AiCenterIpcMessage>(req.body()) {
                                        let _ = ac_proxy.send_event(UserEvent::AiCenterAction(msg));
                                    }
                                });
                            #[cfg(target_os = "windows")]
                            let ac_builder = ac_builder.with_additional_browser_args(&browser_args);
                            if let Ok(wv) = ac_builder.build_as_child(&main_window) {
                                platform_webviews.insert(PlatformTab::AiCenter, wv);
                            }
                        } else if target_tab == PlatformTab::RemoteHub {
                            let rh_proxy = proxy.clone();
                            let rh_builder = WebViewBuilder::new_with_web_context(&mut main_web_context)
                                .with_html(REMOTE_HUB_HTML)
                                .with_bounds(content_bounds(cur_width, cur_height))
                                .with_ipc_handler(move |req| {
                                    if let Ok(msg) = serde_json::from_str::<RemoteHubIpcMessage>(req.body()) {
                                        let _ = rh_proxy.send_event(UserEvent::RemoteHubAction(msg));
                                    }
                                });
                            #[cfg(target_os = "windows")]
                            let rh_builder = rh_builder.with_additional_browser_args(&browser_args);
                            if let Ok(wv) = rh_builder.build_as_child(&main_window) {
                                platform_webviews.insert(PlatformTab::RemoteHub, wv);
                            }
                        } else {
                            let p_proxy = proxy.clone();
                            let p_nav_proxy = proxy.clone();
                            let p_popup_proxy = proxy.clone();
                            let p_storage = storage.clone();
                            let p_http = diag_http_client.clone();

                            let target_ctx = if target_tab.uses_system_proxy() {
                                &mut overseas_web_context
                            } else {
                                &mut main_web_context
                            };
                            let target_args = if target_tab.uses_system_proxy() {
                                &overseas_browser_args
                            } else {
                                &browser_args
                            };

                            let tab_init_script = if target_tab == PlatformTab::BossChat {
                                init_script.as_str()
                            } else {
                                MULTI_PLATFORM_HELPER_JS
                            };
                            let builder = WebViewBuilder::new_with_web_context(target_ctx)
                                .with_url(target_tab.home_url())
                                .with_bounds(content_bounds(cur_width, cur_height))
                                .with_devtools(true)
                                .with_initialization_script(tab_init_script)
                                .with_ipc_handler(move |req| {
                                    let Ok(ipc_msg) = serde_json::from_str::<IpcRequest>(req.body()) else {
                                        return;
                                    };
                                    match ipc_msg {
                                        IpcRequest::AiQuickAssist(ai_req) => {
                                            let st = p_storage.clone();
                                            let client = p_http.clone();
                                            let proxy_clone = p_proxy.clone();
                                            thread::spawn(move || {
                                                let req_id_json = serde_json::to_string(&ai_req.request_id)
                                                    .unwrap_or_else(|_| "\"\"".to_string());
                                                let (ok, text) = match execute_ai_quick_assist(&st, &client, &ai_req) {
                                                    Ok(reply) => (true, reply),
                                                    Err(err) => (false, err),
                                                };
                                                let text_json = serde_json::to_string(&text)
                                                    .unwrap_or_else(|_| "\"\"".to_string());
                                                let js = format!(
                                                    "window.__BOSS_HELPER_MULTI_AI_RESULT__ && window.__BOSS_HELPER_MULTI_AI_RESULT__({req_id_json}, {ok}, {text_json});"
                                                );
                                                let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(target_tab, js));
                                            });
                                        }
                                        IpcRequest::AiReplyHr(hr_req) => {
                                            let st = p_storage.clone();
                                            let client = p_http.clone();
                                            let proxy_clone = p_proxy.clone();
                                            thread::spawn(move || {
                                                let req_id_json = serde_json::to_string(&hr_req.request_id)
                                                    .unwrap_or_else(|_| "\"\"".to_string());
                                                let res = execute_ai_hr_reply(&st, &client, &hr_req);
                                                if res.ok && res.need_attention {
                                                    play_alert_beep();
                                                    let who = if hr_req.company.trim().is_empty() {
                                                        hr_req.hr_name.trim().to_string()
                                                    } else {
                                                        format!("{} · {}", hr_req.hr_name.trim(), hr_req.company.trim())
                                                    };
                                                    let preview: String = hr_req
                                                        .messages
                                                        .last()
                                                        .map(|s| s.chars().take(60).collect())
                                                        .unwrap_or_default();
                                                    send_windows_notification(
                                                        &format!("📌 JobPilot {}提醒", res.intent),
                                                        &format!("{who}\n{preview}"),
                                                    );
                                                }
                                                let res_json = serde_json::to_string(&res).unwrap_or_else(|_| {
                                                    r#"{"ok":false,"action":"ignore","reply":"","intent":"错误","needAttention":false,"error":"序列化失败"}"#.to_string()
                                                });
                                                let js = format!(
                                                    "window.__BH_NATIVE_CALLBACK__ && window.__BH_NATIVE_CALLBACK__({req_id_json}, {res_json});"
                                                );
                                                let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(target_tab, js));
                                            });
                                        }
                                        IpcRequest::DeliveryUpdateStage {
                                            platform,
                                            company,
                                            job_title,
                                            stage,
                                            hr_note,
                                        } => {
                                            let _ = p_proxy.send_event(UserEvent::UpdateDeliveryStage {
                                                platform,
                                                company,
                                                job_title,
                                                stage,
                                                hr_note,
                                            });
                                        }
                                        IpcRequest::DeliveryRecord {
                                            platform,
                                            company,
                                            job_title,
                                            salary,
                                            job_desc,
                                        } => {
                                            let _ = p_proxy.send_event(UserEvent::RecordDelivery {
                                                platform,
                                                company,
                                                job_title,
                                                salary,
                                                job_desc,
                                            });
                                        }
                                        IpcRequest::VerificationRequired { message } => {
                                            let _ = p_proxy.send_event(UserEvent::FocusVerificationWindow(message));
                                        }
                                        _ => {}
                                    }
                                })
                            .with_navigation_handler(move |url: String| {
                                if url == "about:blank"
                                    || url.starts_with("data:")
                                    || is_supported_job_platform_url(&url)
                                    || is_boss_login_oauth_url(&url)
                                {
                                    true
                                } else if is_trusted_ai_console_url(&url) {
                                    let _ = p_nav_proxy.send_event(UserEvent::OpenAiConsole(url));
                                    false
                                } else {
                                    let _ = open::that(&url);
                                    false
                                }
                            })
                            .with_new_window_req_handler(move |url: String, _features| {
                                match classify_main_window_open(&url) {
                                    WindowOpenDisposition::OpenInDetailWindow(target) => {
                                        let _ = p_popup_proxy.send_event(UserEvent::OpenDetailWindow(target));
                                    }
                                    WindowOpenDisposition::OpenInAiConsole(target) => {
                                        let _ = p_popup_proxy.send_event(UserEvent::OpenAiConsole(target));
                                    }
                                    WindowOpenDisposition::LoadInMainWindow(target) => {
                                        let _ = p_popup_proxy.send_event(UserEvent::OpenDetailWindow(target));
                                    }
                                    WindowOpenDisposition::OpenExternal(target) => {
                                        let _ = open::that(&target);
                                    }
                                }
                                NewWindowResponse::Deny
                            });
                        #[cfg(target_os = "windows")]
                        let builder = builder.with_additional_browser_args(target_args);

                        if let Ok(wv) = builder.build_as_child(&main_window) {
                            platform_webviews.insert(target_tab, wv);
                            let sync_proxy = proxy.clone();
                            thread::spawn(move || {
                                thread::sleep(Duration::from_millis(2500));
                                let _ = sync_proxy.send_event(UserEvent::BroadcastRuntimeConfig);
                            });
                        }
                        }
                    }

                    let c_rect = content_bounds(cur_width, cur_height);
                    for (&tab, wv) in &platform_webviews {
                        if tab == target_tab {
                            let _ = wv.set_bounds(c_rect);
                            let _ = wv.set_visible(true);
                            let _ = wv.focus();
                        } else {
                            let _ = wv.set_visible(false);
                        }
                    }
                    active_tab = target_tab;
                    main_window.set_title(target_tab.window_title());
                    let loaded: Vec<PlatformTab> = platform_webviews.keys().copied().collect();
                    let sync_js = format_tab_sync_js(active_tab, &loaded);
                    let _ = tab_bar_webview.evaluate_script(&sync_js);
                    if target_tab == PlatformTab::Dashboard {
                        let _ = proxy.send_event(UserEvent::DashboardAction(DashboardIpcMessage::Refresh));
                    } else if target_tab == PlatformTab::AiCenter {
                        let _ = proxy.send_event(UserEvent::AiCenterAction(AiCenterIpcMessage::Refresh));
                    } else {
                        let _ = proxy.send_event(UserEvent::BroadcastRuntimeConfig);
                    }
                }
                UserEvent::NavigatePlatformUrl(target_tab, target_url) => {
                    if let Some(wv) = platform_webviews.get(&target_tab) {
                        let _ = wv.load_url(&target_url);
                    }
                }
                UserEvent::InjectBossJs => {
                    let Some(boss_wv) = platform_webviews.get(&PlatformTab::Boss) else {
                        return;
                    };
                    let ext_dir = resolve_extension_dir();
                    let has_external_override = ext_dir.join("boss.js").exists()
                        || ext_dir.join("content-scripts").join("content.css").exists()
                        || ext_dir.join("assets").join("boss.css").exists();
                    if has_external_override {
                        if let Ok(bundle) = ExtensionBundle::load_default() {
                            let _ = boss_wv.evaluate_script(&bundle.build_boss_js_eval_script());
                            return;
                        }
                    }
                    let _ = boss_wv.evaluate_script(&boss_eval_script);
                    let _ = proxy.send_event(UserEvent::BroadcastRuntimeConfig);
                }
                UserEvent::NavigateMain(url) => {
                    if let Some(wv) = platform_webviews.get(&active_tab) {
                        let _ = wv.load_url(&url);
                    }
                }
                UserEvent::OpenDetailWindow(url) => {
                    if let Some((ref win, ref webview)) = detail_preview_window {
                        restore_and_focus_window(win);
                        let _ = webview.load_url(&url);
                        return;
                    }
                    let detail_win_res = WindowBuilder::new()
                        .with_title("职位详情预览")
                        .with_inner_size(LogicalSize::new(1120.0, 800.0))
                        .with_min_inner_size(LogicalSize::new(800.0, 600.0))
                        .with_window_icon(app_icon.clone())
                        .build(event_loop_target);
                    let Ok(detail_win) = detail_win_res else {
                        let _ = open::that(&url);
                        return;
                    };
                    let detail_popup_proxy = proxy.clone();
                    let detail_ipc_proxy = proxy.clone();
                    let detail_ipc_storage = storage.clone();
                    let detail_ipc_http = diag_http_client.clone();
                    let detail_builder = WebViewBuilder::new_with_web_context(&mut main_web_context)
                        .with_url(&url)
                        .with_initialization_script(MULTI_PLATFORM_HELPER_JS)
                        .with_ipc_handler(move |req| {
                            if let Ok(IpcRequest::AiQuickAssist(ai_req)) =
                                serde_json::from_str::<IpcRequest>(req.body())
                            {
                                let st = detail_ipc_storage.clone();
                                let client = detail_ipc_http.clone();
                                let proxy_clone = detail_ipc_proxy.clone();
                                thread::spawn(move || {
                                    let req_id_json = serde_json::to_string(&ai_req.request_id)
                                        .unwrap_or_else(|_| "\"\"".to_string());
                                    let (ok, text) = match execute_ai_quick_assist(&st, &client, &ai_req) {
                                        Ok(reply) => (true, reply),
                                        Err(err) => (false, err),
                                    };
                                    let text_json = serde_json::to_string(&text)
                                        .unwrap_or_else(|_| "\"\"".to_string());
                                    let js = format!(
                                        "window.__BOSS_HELPER_MULTI_AI_RESULT__ && window.__BOSS_HELPER_MULTI_AI_RESULT__({req_id_json}, {ok}, {text_json});"
                                    );
                                    let _ = proxy_clone.send_event(UserEvent::EvaluateDetailJs(js));
                                });
                            }
                        })
                        .with_new_window_req_handler(move |next_url: String, _features| {
                            if is_supported_job_platform_url(&next_url) {
                                let _ = detail_popup_proxy
                                    .send_event(UserEvent::OpenDetailWindow(next_url));
                            } else {
                                let _ = open::that(&next_url);
                            }
                            NewWindowResponse::Deny
                        });
                    #[cfg(target_os = "windows")]
                    let detail_builder = detail_builder.with_additional_browser_args(&browser_args);

                    match detail_builder.build(&detail_win) {
                        Ok(detail_wv) => {
                            detail_preview_window = Some((detail_win, detail_wv));
                        }
                        Err(_) => {
                            let _ = open::that(&url);
                        }
                    }
                }
                UserEvent::FocusVerificationWindow(detail) => {
                    if let Some(ref msg) = detail {
                        logger.log("human-verification-required", msg);
                    }
                    focus_verification_window(&main_window, &proxy, detail.as_deref());
                }
                UserEvent::ClearVerificationTopmost => {
                    main_window.set_always_on_top(false);
                    main_window.request_user_attention(None);
                }
                UserEvent::OpenAiConsole(url) => {
                    if let Some((ref win, ref webview, _)) = ai_console_window {
                        win.set_minimized(false);
                        win.set_visible(true);
                        win.set_focus();
                        let _ = webview.load_url(&url);
                        return;
                    }

                    // Create AI console window (1180x820, min 900x640) matching openAiConsole in main.cjs
                    let ai_win_res = WindowBuilder::new()
                        .with_title("AI 模型登录与配置")
                        .with_inner_size(LogicalSize::new(1180.0, 820.0))
                        .with_min_inner_size(LogicalSize::new(900.0, 640.0))
                        .with_window_icon(app_icon.clone())
                        .build(event_loop_target);

                    let Ok(ai_win) = ai_win_res else {
                        show_message_box("AI 平台页面加载失败", "无法创建 AI 配置窗口", true);
                        return;
                    };

                    let mut ai_ctx = WebContext::new(Some(partition_data_dir(AI_PARTITION)));
                    let ai_popup_proxy = proxy.clone();
                    let ai_webview_res = WebViewBuilder::new_with_web_context(&mut ai_ctx)
                        .with_url(&url)
                        .with_new_window_req_handler(move |next_url: String, _features| {
                            match classify_ai_window_open(&next_url) {
                                WindowOpenDisposition::OpenInAiConsole(target) => {
                                    let _ = ai_popup_proxy
                                        .send_event(UserEvent::OpenAiConsole(target));
                                }
                                _ => {
                                    let _ = open::that(&next_url);
                                }
                            }
                            NewWindowResponse::Deny
                        })
                        .build(&ai_win);

                    match ai_webview_res {
                        Ok(ai_wv) => {
                            ai_console_window = Some((ai_win, ai_wv, ai_ctx));
                        }
                        Err(err) => {
                            show_message_box(
                                "AI 平台页面加载失败",
                                &format!("{url}\n错误：{err}"),
                                true,
                            );
                        }
                    }
                }
                UserEvent::MenuAction(action) => match action {
                    AppMenuAction::NavigateHome => {
                        restore_and_focus_window(&main_window);
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Boss));
                        if let Some(wv) = platform_webviews.get(&PlatformTab::Boss) {
                            let _ = wv.load_url(START_URL);
                        }
                    }
                    AppMenuAction::NavigateJobs => {
                        restore_and_focus_window(&main_window);
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Boss));
                        if let Some(wv) = platform_webviews.get(&PlatformTab::Boss) {
                            let _ = wv.load_url(JOBS_URL);
                        }
                    }
                    AppMenuAction::NavigateChat => {
                        restore_and_focus_window(&main_window);
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Boss));
                        if let Some(wv) = platform_webviews.get(&PlatformTab::Boss) {
                            let _ = wv.load_url(CHAT_URL);
                        }
                    }
                    AppMenuAction::NavigateResume => {
                        restore_and_focus_window(&main_window);
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Boss));
                        if let Some(wv) = platform_webviews.get(&PlatformTab::Boss) {
                            let _ = wv.load_url(RESUME_URL);
                        }
                    }
                    AppMenuAction::SwitchLiepin => {
                        restore_and_focus_window(&main_window);
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Liepin));
                    }
                    AppMenuAction::SwitchIGuopin => {
                        restore_and_focus_window(&main_window);
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::IGuopin));
                    }
                    AppMenuAction::SwitchYingjiesheng => {
                        restore_and_focus_window(&main_window);
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Yingjiesheng));
                    }
                    AppMenuAction::SwitchZhaopin => {
                        restore_and_focus_window(&main_window);
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Zhaopin));
                    }
                    AppMenuAction::Switch51Job => {
                        restore_and_focus_window(&main_window);
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Job51));
                    }
                    AppMenuAction::Reload => {
                        if let Some(wv) = platform_webviews.get(&active_tab) {
                            let _ = wv.evaluate_script("location.reload();");
                        }
                    }
                    AppMenuAction::ForceReload => {
                        if let Some(wv) = platform_webviews.get(&active_tab) {
                            let _ = wv.evaluate_script("location.reload(true);");
                        }
                    }
                    AppMenuAction::ToggleDevTools => {
                        if let Some(wv) = platform_webviews.get(&active_tab) {
                            if wv.is_devtools_open() {
                                wv.close_devtools();
                            } else {
                                wv.open_devtools();
                            }
                        }
                    }
                    AppMenuAction::OpenExtensionEditor => {
                        let base_dir = std::env::current_exe()
                            .ok()
                            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                            .unwrap_or_else(|| PathBuf::from("."));
                        match export_editable_extension_dir(&base_dir) {
                            Ok(ext_dir) => {
                                let _ = open::that(&ext_dir);
                            }
                            Err(err) => {
                                show_message_box(
                                    "导出扩展目录失败",
                                    &format!("{err:#}"),
                                    true,
                                );
                            }
                        }
                    }
                    AppMenuAction::CreateDesktopShortcut => {
                        match create_desktop_shortcut_for_current_exe() {
                            Ok(path) => {
                                show_message_box(
                                    "BossHelper",
                                    &format!("已在桌面创建快捷方式：\n{}", path.display()),
                                    false,
                                );
                            }
                            Err(err) => {
                                show_message_box(
                                    "创建快捷方式失败",
                                    &format!("{err:#}"),
                                    true,
                                );
                            }
                        }
                    }
                    AppMenuAction::ExportBackup => {
                        let _ = storage.flush();
                        let default_name = default_backup_filename();
                        if let Some(dest_zip) = show_save_backup_dialog(&default_name) {
                            match export_backup_zip(&default_app_data_dir(), &dest_zip) {
                                Ok(()) => show_message_box(
                                    "备份成功",
                                    &format!("已将配置与简历图片备份至：\n{}", dest_zip.display()),
                                    false,
                                ),
                                Err(err) => show_message_box("备份失败", &format!("{err:#}"), true),
                            }
                        }
                    }
                    AppMenuAction::RestoreBackup => {
                        if let Some(src_zip) = show_open_backup_dialog() {
                            match restore_backup_zip(&src_zip, &default_app_data_dir()) {
                                Ok(()) => {
                                    let _ = storage.reload_from_disk();
                                    if let Some(wv) = platform_webviews.get(&active_tab) {
                                        let _ = wv.evaluate_script("location.reload();");
                                    }
                                    show_message_box(
                                        "恢复成功",
                                        "已恢复备份数据并刷新页面。",
                                        false,
                                    );
                                }
                                Err(err) => show_message_box("恢复失败", &format!("{err:#}"), true),
                            }
                        }
                    }
                    AppMenuAction::OpenLogsDir => {
                        let _ = open::that(logger.log_dir());
                    }
                    AppMenuAction::OpenDataDir => {
                        let _ = open::that(default_app_data_dir());
                    }
                    AppMenuAction::DiagnoseAiModels => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        thread::spawn(move || {
                            let report = diagnose_ai_models(&st, &client);
                            show_message_box("AI 模型一键诊断与测速", &report, false);
                        });
                    }
                    AppMenuAction::OpenDeepSeekConsole => {
                        let _ = proxy.send_event(UserEvent::OpenAiConsole(
                            "https://platform.deepseek.com/api_keys".to_string(),
                        ));
                    }
                    AppMenuAction::OpenDoubaoConsole => {
                        let _ = proxy.send_event(UserEvent::OpenAiConsole(
                            "https://console.volcengine.com/ark/apiKey".to_string(),
                        ));
                    }
                    AppMenuAction::HideToTray => {
                        save_current_window_state(&main_window);
                        main_window.set_visible(false);
                    }
                    AppMenuAction::ShowMainWindow => {
                        restore_and_focus_window(&main_window);
                    }
                    AppMenuAction::Quit => {
                        save_current_window_state(&main_window);
                        set_prevent_sleep(false);
                        let _ = storage.flush();
                        logger.log("app-quit", "menu quit requested");
                        ai_console_window = None;
                        detail_preview_window = None;
                        *control_flow = ControlFlow::Exit;
                    }
                    AppMenuAction::ZoomReset => {
                        zoom_factor = 1.0;
                        if let Some(wv) = platform_webviews.get(&active_tab) {
                            let _ = wv.zoom(zoom_factor);
                        }
                    }
                    AppMenuAction::ZoomIn => {
                        zoom_factor = (zoom_factor + 0.1).min(3.0);
                        if let Some(wv) = platform_webviews.get(&active_tab) {
                            let _ = wv.zoom(zoom_factor);
                        }
                    }
                    AppMenuAction::ZoomOut => {
                        zoom_factor = (zoom_factor - 0.1).max(0.5);
                        if let Some(wv) = platform_webviews.get(&active_tab) {
                            let _ = wv.zoom(zoom_factor);
                        }
                    }
                    AppMenuAction::ToggleFullscreen => {
                        if main_window.fullscreen().is_some() {
                            main_window.set_fullscreen(None);
                        } else {
                            main_window
                                .set_fullscreen(Some(Fullscreen::Borderless(None)));
                        }
                    }
                },
                UserEvent::ToggleBossKey => {
                    if main_window.is_visible() && !main_window.is_minimized() {
                        save_current_window_state(&main_window);
                        main_window.set_visible(false);
                    } else {
                        restore_and_focus_window(&main_window);
                    }
                }
                UserEvent::RecordDelivery {
                    platform,
                    company,
                    job_title,
                    salary,
                    job_desc,
                } => {
                    ledger.record_delivery(&platform, &company, &job_title, &salary, &job_desc);
                    let _ = proxy.send_event(UserEvent::BroadcastRuntimeConfig);
                    if platform_webviews.contains_key(&PlatformTab::Dashboard) {
                        let _ = proxy.send_event(UserEvent::DashboardAction(
                            DashboardIpcMessage::Refresh,
                        ));
                    }
                }
                UserEvent::UpdateDeliveryGreeting {
                    platform,
                    company,
                    job_title,
                    greeting,
                } => {
                    ledger.update_latest_greeting(&platform, &company, &job_title, &greeting);
                    if platform_webviews.contains_key(&PlatformTab::Dashboard) {
                        let _ = proxy.send_event(UserEvent::DashboardAction(
                            DashboardIpcMessage::Refresh,
                        ));
                    }
                }
                UserEvent::UpdateDeliveryStage {
                    platform,
                    company,
                    job_title,
                    stage,
                    hr_note,
                } => {
                    ledger.update_stage_from_hr_chat(&platform, &company, &job_title, &stage, &hr_note);
                    if platform_webviews.contains_key(&PlatformTab::Dashboard) {
                        let _ = proxy.send_event(UserEvent::DashboardAction(
                            DashboardIpcMessage::Refresh,
                        ));
                    }
                }
                UserEvent::TriggerScheduledDelivery { max_per_run } => {
                    let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Boss));
                    if let Err(err) = audit_logger.append(AuditEvent {
                        timestamp: String::new(),
                        timestamp_ms: 0,
                        platform: "BOSS 直聘".to_string(),
                        page_url: "scheduled".to_string(),
                        company: String::new(),
                        job_title: String::new(),
                        state_from: "draft".to_string(),
                        state_to: "pending_confirm".to_string(),
                        decision_reason: format!("定时分批投递触发（本轮上限 {max_per_run}）"),
                        final_action: "trigger_scheduled_delivery".to_string(),
                        retry_count: 0,
                        screenshot_path: String::new(),
                        error: String::new(),
                    }) {
                        logger.log("audit-write-failed", &err);
                    }
                    send_windows_notification(
                        "⏰ JobPilot 定时投递已启动",
                        &format!("已自动切到 BOSS 直聘开启轻投递（本轮上限 {max_per_run} 个，防风控）"),
                    );
                    let js = format!(
                        "window.__BH_START_SCHEDULED_RUN__ && window.__BH_START_SCHEDULED_RUN__({max_per_run});"
                    );
                    let _ = proxy.send_event(UserEvent::EvaluateMainJs(js));
                }
                UserEvent::RemoteCommand {
                    action,
                    max_per_run,
                } => match action.as_str() {
                    "show_window" | "launch" => {
                        restore_and_focus_window(&main_window);
                        write_runtime_status("login", "已打开扫码登录窗口");
                    }
                    "start_boss_delivery" => {
                        let _ = proxy.send_event(UserEvent::SwitchTab(PlatformTab::Boss));
                        write_runtime_status(
                            "delivering",
                            &format!("后台静默投递中（上限 {max_per_run}）"),
                        );
                        let js = format!(
                            "window.__BH_START_SCHEDULED_RUN__ && window.__BH_START_SCHEDULED_RUN__({max_per_run});"
                        );
                        let _ = proxy.send_event(UserEvent::EvaluateMainJs(js));
                    }
                    "stop_boss_delivery" => {
                        write_runtime_status("idle", "已停止投递");
                        let js = "window.__BH_STOP_BOSS_RUN__ && window.__BH_STOP_BOSS_RUN__();".to_string();
                        let _ = proxy.send_event(UserEvent::EvaluateMainJs(js));
                    }
                    "start_hr_auto_reply" => {
                        write_runtime_status("hr_auto", "独立 BOSS 消息通道 · 后台自动回 HR 中");
                        let _ = proxy.send_event(UserEvent::EnsureBossChatAutoReply(true));
                    }
                    "stop_hr_auto_reply" => {
                        write_runtime_status("idle", "已暂停自动回复 HR");
                        let _ = proxy.send_event(UserEvent::EnsureBossChatAutoReply(false));
                    }
                    "start_both" => {
                        write_runtime_status(
                            "delivering",
                            &format!("双开并发中：投递(上限 {max_per_run}) + 自动回 HR"),
                        );
                        let js = format!(
                            "window.__BH_START_SCHEDULED_RUN__ && window.__BH_START_SCHEDULED_RUN__({max_per_run});"
                        );
                        let _ = proxy.send_event(UserEvent::EvaluateMainJs(js));
                        let _ = proxy.send_event(UserEvent::EnsureBossChatAutoReply(true));
                    }
                    _ => {}
                },
                UserEvent::EnsureBossChatAutoReply(enable) => {
                    let was_created = platform_webviews.contains_key(&PlatformTab::BossChat);
                    if !was_created && enable {
                        let p_proxy = proxy.clone();
                        let p_storage = storage.clone();
                        let p_http = diag_http_client.clone();
                        let builder = WebViewBuilder::new_with_web_context(&mut main_web_context)
                            .with_url(PlatformTab::BossChat.home_url())
                            .with_bounds(content_bounds(cur_width, cur_height))
                            .with_visible(false)
                            .with_devtools(true)
                            .with_initialization_script(&init_script)
                            .with_ipc_handler(move |req| {
                                let Ok(ipc_msg) = serde_json::from_str::<IpcRequest>(req.body()) else {
                                    return;
                                };
                                match ipc_msg {
                                    IpcRequest::AiReplyHr(hr_req) => {
                                        let st = p_storage.clone();
                                        let client = p_http.clone();
                                        let proxy_clone = p_proxy.clone();
                                        thread::spawn(move || {
                                            let req_id_json = serde_json::to_string(&hr_req.request_id)
                                                .unwrap_or_else(|_| "\"\"".to_string());
                                            let res = execute_ai_hr_reply(&st, &client, &hr_req);
                                            if res.ok && res.need_attention {
                                                play_alert_beep();
                                                let who = if hr_req.company.trim().is_empty() {
                                                    hr_req.hr_name.trim().to_string()
                                                } else {
                                                    format!("{} · {}", hr_req.hr_name.trim(), hr_req.company.trim())
                                                };
                                                let preview: String = hr_req
                                                    .messages
                                                    .last()
                                                    .map(|s| s.chars().take(60).collect())
                                                    .unwrap_or_default();
                                                send_windows_notification(
                                                    &format!("📌 JobPilot {}提醒", res.intent),
                                                    &format!("{who}\n{preview}"),
                                                );
                                            }
                                            let res_json = serde_json::to_string(&res).unwrap_or_else(|_| {
                                                r#"{"ok":false,"action":"ignore","reply":"","intent":"错误","needAttention":false,"error":"序列化失败"}"#.to_string()
                                            });
                                            let js = format!(
                                                "window.__BH_NATIVE_CALLBACK__ && window.__BH_NATIVE_CALLBACK__({req_id_json}, {res_json});"
                                            );
                                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(PlatformTab::BossChat, js));
                                        });
                                    }
                                    IpcRequest::DeliveryUpdateStage {
                                        platform,
                                        company,
                                        job_title,
                                        stage,
                                        hr_note,
                                    } => {
                                        let _ = p_proxy.send_event(UserEvent::UpdateDeliveryStage {
                                            platform,
                                            company,
                                            job_title,
                                            stage,
                                            hr_note,
                                        });
                                    }
                                    _ => {}
                                }
                            });
                        #[cfg(target_os = "windows")]
                        let builder = builder.with_additional_browser_args(&browser_args);
                        if let Ok(wv) = builder.build_as_child(&main_window) {
                            platform_webviews.insert(PlatformTab::BossChat, wv);
                            let loaded: Vec<PlatformTab> = platform_webviews.keys().copied().collect();
                            let sync_js = format_tab_sync_js(active_tab, &loaded);
                            let _ = tab_bar_webview.evaluate_script(&sync_js);
                            let delayed_proxy = proxy.clone();
                            thread::spawn(move || {
                                thread::sleep(Duration::from_secs(4));
                                let _ = delayed_proxy.send_event(UserEvent::EvaluatePlatformJs(
                                    PlatformTab::BossChat,
                                    "window.__BH_SET_HR_AUTO_REPLY__ && window.__BH_SET_HR_AUTO_REPLY__(true);".to_string(),
                                ));
                            });
                        }
                    } else if platform_webviews.contains_key(&PlatformTab::BossChat) {
                        let js = format!(
                            "window.__BH_SET_HR_AUTO_REPLY__ && window.__BH_SET_HR_AUTO_REPLY__({});",
                            if enable { "true" } else { "false" }
                        );
                        let _ = proxy.send_event(UserEvent::EvaluatePlatformJs(PlatformTab::BossChat, js));
                    }
                    if !enable {
                        let _ = proxy.send_event(UserEvent::EvaluateMainJs(
                            "window.__BH_SET_HR_AUTO_REPLY__ && window.__BH_SET_HR_AUTO_REPLY__(false);".to_string(),
                        ));
                    }
                }
                UserEvent::NotifyUpdateAvailable { tag, url } => {
                    let tag_json = serde_json::to_string(&tag).unwrap_or_else(|_| "\"\"".to_string());
                    let url_json = serde_json::to_string(&url).unwrap_or_else(|_| "\"\"".to_string());
                    let js = format!(
                        "window.__BH_SHOW_UPDATE__ && window.__BH_SHOW_UPDATE__({tag_json}, {url_json});"
                    );
                    let _ = tab_bar_webview.evaluate_script(&js);
                }
                UserEvent::DashboardAction(msg) => match msg {
                    DashboardIpcMessage::Refresh => {
                        if let Some(dash_wv) = platform_webviews.get(&PlatformTab::Dashboard) {
                            let detected = detect_system_proxy().map(|c| c.raw_server);
                            let mut snap = ledger.snapshot(&app_settings, detected);
                            if let Ok(val) = storage.storage_get("local:base-resume", None) {
                                if let Some(s) = val.as_str() {
                                    snap.saved_resume = s.to_string();
                                }
                            }
                            let js = format_dashboard_render_js(&snap);
                            let _ = dash_wv.evaluate_script(&js);
                        }
                    }
                    DashboardIpcMessage::SaveSettings { settings } => {
                        // Preserve AI & Amap configs managed in AI Center while updating Dashboard fields
                        app_settings.proxy_mode = settings.proxy_mode;
                        app_settings.prevent_sleep = settings.prevent_sleep;
                        app_settings.daily_limit_per_platform = settings.daily_limit_per_platform;
                        app_settings.custom_blacklist = settings.custom_blacklist;
                        app_settings.schedule = settings.schedule.clone();
                        *shared_schedule.write() = app_settings.schedule.clone();
                        app_settings.save_to(&AppSettings::default_file_path());
                        settings_http_client.set_proxy_mode(app_settings.proxy_mode);
                        set_prevent_sleep(app_settings.prevent_sleep);
                        logger.log(
                            "settings-updated",
                            &format!(
                                "proxy={:?} prevent_sleep={} daily_limit={} custom_blacklist={}",
                                app_settings.proxy_mode,
                                app_settings.prevent_sleep,
                                app_settings.daily_limit_per_platform,
                                app_settings.custom_blacklist.len()
                            ),
                        );
                        let _ = proxy.send_event(UserEvent::BroadcastRuntimeConfig);
                        let _ = proxy.send_event(UserEvent::DashboardAction(
                            DashboardIpcMessage::Refresh,
                        ));
                    }
                    DashboardIpcMessage::ClearToday => {
                        ledger.clear_today();
                        let _ = proxy.send_event(UserEvent::BroadcastRuntimeConfig);
                        let _ = proxy.send_event(UserEvent::DashboardAction(
                            DashboardIpcMessage::Refresh,
                        ));
                    }
                    DashboardIpcMessage::SwitchPlatform { tab } => {
                        if let Some(target) = PlatformTab::from_id(&tab) {
                            let _ = proxy.send_event(UserEvent::SwitchTab(target));
                        }
                    }
                    DashboardIpcMessage::ExportCsv => {
                        let ledger_clone = ledger.clone();
                        thread::spawn(move || {
                            let default_name = format!(
                                "JobPilot-投递公司记录-{}.csv",
                                chrono::Local::now().format("%Y%m%d")
                            );
                            if let Some(dest) = show_save_csv_dialog(&default_name) {
                                match ledger_clone.export_csv(&dest) {
                                    Ok(count) => show_message_box(
                                        "导出成功",
                                        &format!(
                                            "已导出 {} 条投递公司记录到：\n{}\n\n（可直接用 Excel / WPS 打开）",
                                            count,
                                            dest.display()
                                        ),
                                        false,
                                    ),
                                    Err(err) => show_message_box(
                                        "导出失败",
                                        &format!("导出 CSV 失败：{err}"),
                                        true,
                                    ),
                                }
                            }
                        });
                    }
                    DashboardIpcMessage::ExportAuditCsv => {
                        let audit_clone = audit_logger.clone();
                        thread::spawn(move || {
                            let default_name = format!(
                                "JobPilot-全量审计日志-{}.csv",
                                chrono::Local::now().format("%Y%m%d_%H%M")
                            );
                            if let Some(dest) = show_save_csv_dialog(&default_name) {
                                match audit_clone.export_csv(&dest) {
                                    Ok(count) => show_message_box(
                                        "审计日志导出成功",
                                        &format!(
                                            "已导出 {} 条全量审计日志到：\n{}",
                                            count,
                                            dest.display()
                                        ),
                                        false,
                                    ),
                                    Err(err) => show_message_box(
                                        "导出失败",
                                        &format!("写入审计 CSV 失败：{err}"),
                                        true,
                                    ),
                                }
                            }
                        });
                    }
                    DashboardIpcMessage::TestScheduleNow { max_per_run } => {
                        let cap = if max_per_run == 0 {
                            app_settings.schedule.max_per_run.clamp(1, 100)
                        } else {
                            max_per_run.clamp(1, 100)
                        };
                        let _ = proxy.send_event(UserEvent::TriggerScheduledDelivery {
                            max_per_run: cap,
                        });
                    }
                    DashboardIpcMessage::AnalyzeRejections => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let ledger_clone = ledger.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (total, _no_reply, _rej, brief) =
                                ledger_clone.build_rejection_diagnosis_brief();
                            let (ok, text) = if total == 0 {
                                (false, "当前台账暂无投递记录，先投递一批岗位后再来分析原因。".to_string())
                            } else {
                                let base_resume = st
                                    .storage_get("local:base-resume", None)
                                    .ok()
                                    .and_then(|v| v.as_str().map(String::from))
                                    .unwrap_or_default();
                                match analyze_rejection_and_no_interview(
                                    &st,
                                    &client,
                                    &base_resume,
                                    &brief,
                                ) {
                                    Ok(report) => (true, report),
                                    Err(err) => (false, err),
                                }
                            };
                            let text_json = serde_json::to_string(&text)
                                .unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!(
                                "window.__BH_DASH_REJECTION_REPORT__ && window.__BH_DASH_REJECTION_REPORT__({ok}, {text_json});"
                            );
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(
                                PlatformTab::Dashboard,
                                js,
                            ));
                        });
                    }
                    DashboardIpcMessage::OptimizeResume { base_resume } => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let ledger_clone = ledger.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (_cnt, brief) = ledger_clone.build_aggregated_jd_brief();
                            let (ok, text) = match optimize_resume_from_jd_stats(
                                &st,
                                &client,
                                &base_resume,
                                &brief,
                            ) {
                                Ok(reply) => (true, reply),
                                Err(err) => (false, err),
                            };
                            let text_json = serde_json::to_string(&text)
                                .unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!(
                                "window.__BH_DASH_AI_RESULT__ && window.__BH_DASH_AI_RESULT__({ok}, {text_json});"
                            );
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(
                                PlatformTab::Dashboard,
                                js,
                            ));
                        });
                    }
                    DashboardIpcMessage::ExportOptimizedPdf { base_resume } => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let ledger_clone = ledger.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (_cnt, brief) = ledger_clone.build_aggregated_jd_brief();
                            let req = AiTailorResumeRequest {
                                request_id: "dash-opt-pdf".to_string(),
                                company: "高频目标岗位通用优化版".to_string(),
                                job_title: "按已投递岗位统计优化".to_string(),
                                jd_text: brief,
                                base_resume,
                            };
                            let (ok, msg) = match generate_tailored_resume_html(&st, &client, &req)
                            {
                                Ok((html, default_file_name)) => {
                                    let res = handle_save_pdf_with_picker(
                                        PdfSaveRequest {
                                            html,
                                            file_name: Some(default_file_name),
                                        },
                                        show_save_pdf_dialog,
                                        render_html_to_pdf_file,
                                    );
                                    if res.success {
                                        (
                                            true,
                                            format!(
                                                "✅ 已根据统计的高频招聘要求生成优化版 A4 PDF 简历：\n{}",
                                                res.file_path.unwrap_or_default()
                                            ),
                                        )
                                    } else if res.canceled == Some(true) {
                                        (true, "已取消保存 PDF".to_string())
                                    } else {
                                        (
                                            false,
                                            res.error.unwrap_or_else(|| "生成 PDF 失败".to_string()),
                                        )
                                    }
                                }
                                Err(err) => (false, err),
                            };
                            let msg_json = serde_json::to_string(&msg)
                                .unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!(
                                "window.__BH_DASH_AI_RESULT__ && window.__BH_DASH_AI_RESULT__({ok}, {msg_json});"
                            );
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(
                                PlatformTab::Dashboard,
                                js,
                            ));
                        });
                    }
                    DashboardIpcMessage::SyncBossResume => {
                        let js = "window.__BH_FETCH_BOSS_RESUME__ && window.__BH_FETCH_BOSS_RESUME__();".to_string();
                        let _ = proxy.send_event(UserEvent::EvaluateMainJs(js));
                    }
                    DashboardIpcMessage::ImportLocalResume => {
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            if let Some(path) = show_open_resume_dialog() {
                                match extract_text_from_resume_file(&path) {
                                    Ok(text) => {
                                        let _ = proxy_clone.send_event(
                                            UserEvent::BossResumeSynced {
                                                ok: true,
                                                text,
                                                error: None,
                                            },
                                        );
                                    }
                                    Err(err) => {
                                        let _ = proxy_clone.send_event(
                                            UserEvent::BossResumeSynced {
                                                ok: false,
                                                text: String::new(),
                                                error: Some(err.to_string()),
                                            },
                                        );
                                    }
                                }
                            } else {
                                let _ = proxy_clone.send_event(UserEvent::BossResumeSynced {
                                    ok: false,
                                    text: String::new(),
                                    error: Some("canceled".to_string()),
                                });
                            }
                        });
                    }
                    DashboardIpcMessage::SaveBaseResume { text } => {
                        let _ = storage.storage_set("local:base-resume", serde_json::Value::String(text));
                        let _ = storage.flush();
                    }
                    DashboardIpcMessage::ExportBackup => {
                        let _ = proxy.send_event(UserEvent::MenuAction(AppMenuAction::ExportBackup));
                    }
                    DashboardIpcMessage::RestoreBackup => {
                        let _ = proxy.send_event(UserEvent::MenuAction(AppMenuAction::RestoreBackup));
                    }
                    DashboardIpcMessage::OpenDataDir => {
                        let _ = proxy.send_event(UserEvent::MenuAction(AppMenuAction::OpenDataDir));
                    }
                    DashboardIpcMessage::CreateShortcut => {
                        let _ = proxy.send_event(UserEvent::MenuAction(AppMenuAction::CreateDesktopShortcut));
                    }
                    DashboardIpcMessage::UpdateStage {
                        timestamp_ms,
                        stage,
                    } => {
                        ledger.update_record_stage_by_ts(timestamp_ms, &stage);
                        let _ = proxy.send_event(UserEvent::DashboardAction(
                            DashboardIpcMessage::Refresh,
                        ));
                    }
                    DashboardIpcMessage::InterviewPrep {
                        idx,
                        company,
                        job_title,
                        job_desc,
                    } => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (ok, text) = match generate_interview_prep(
                                &st,
                                &client,
                                &company,
                                &job_title,
                                &job_desc,
                            ) {
                                Ok(reply) => (true, reply),
                                Err(err) => (false, err),
                            };
                            let t_json =
                                serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!(
                                "window.__BH_DASH_INTERVIEW_PREP__ && window.__BH_DASH_INTERVIEW_PREP__({idx}, {ok}, {t_json});"
                            );
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(
                                PlatformTab::Dashboard,
                                js,
                            ));
                        });
                    }
                },
                UserEvent::RemoteHubAction(msg) => match msg {
                    RemoteHubIpcMessage::Search { query, source } => {
                        let client = diag_http_client.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let items = search_remote_hub(&client, &query, &source);
                            let json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string());
                            let js = format!(
                                "window.__BH_RENDER_REMOTE_JOBS__ && window.__BH_RENDER_REMOTE_JOBS__({json});"
                            );
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(
                                PlatformTab::RemoteHub,
                                js,
                            ));
                        });
                    }
                    RemoteHubIpcMessage::AiAnalyze {
                        job_id,
                        title,
                        company,
                        summary,
                        mode,
                    } => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let req = AiQuickAssistRequest {
                                request_id: job_id.clone(),
                                mode,
                                platform: "GitHub/远程直招".to_string(),
                                page_title: format!("{title} - {company}"),
                                jd_text: summary,
                            };
                            let (ok, text) = match execute_ai_quick_assist(&st, &client, &req) {
                                Ok(reply) => (true, reply),
                                Err(err) => (false, err),
                            };
                            let id_json = serde_json::to_string(&job_id).unwrap_or_else(|_| "\"\"".to_string());
                            let text_json = serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!(
                                "window.__BH_REMOTE_AI_RESULT__ && window.__BH_REMOTE_AI_RESULT__({id_json}, {ok}, {text_json});"
                            );
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(
                                PlatformTab::RemoteHub,
                                js,
                            ));
                        });
                    }
                    RemoteHubIpcMessage::TailorPdf {
                        job_id,
                        title,
                        company,
                        summary,
                    } => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let base_resume = st
                                .storage_get("local:base-resume", None)
                                .ok()
                                .and_then(|v| v.as_str().map(String::from))
                                .unwrap_or_default();
                            let req = AiTailorResumeRequest {
                                request_id: job_id.clone(),
                                company,
                                job_title: title,
                                jd_text: summary,
                                base_resume,
                            };
                            let (ok, msg) = match generate_tailored_resume_html(&st, &client, &req) {
                                Ok((html, default_file_name)) => {
                                    let res = handle_save_pdf_with_picker(
                                        PdfSaveRequest {
                                            html,
                                            file_name: Some(default_file_name),
                                        },
                                        show_save_pdf_dialog,
                                        render_html_to_pdf_file,
                                    );
                                    if res.success {
                                        (true, format!("✅ 定制 PDF 已保存：{}", res.file_path.unwrap_or_default()))
                                    } else if res.canceled == Some(true) {
                                        (true, "已取消保存 PDF".to_string())
                                    } else {
                                        (false, res.error.unwrap_or_else(|| "生成失败".to_string()))
                                    }
                                }
                                Err(err) => (false, err),
                            };
                            let id_json = serde_json::to_string(&job_id).unwrap_or_else(|_| "\"\"".to_string());
                            let msg_json = serde_json::to_string(&msg).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!(
                                "window.__BH_REMOTE_AI_RESULT__ && window.__BH_REMOTE_AI_RESULT__({id_json}, {ok}, {msg_json});"
                            );
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(
                                PlatformTab::RemoteHub,
                                js,
                            ));
                        });
                    }
                    RemoteHubIpcMessage::OpenAndRecord {
                        url,
                        source,
                        company,
                        title,
                        summary,
                    } => {
                        let _ = open::that(&url);
                        let _ = proxy.send_event(UserEvent::RecordDelivery {
                            platform: source,
                            company,
                            job_title: title,
                            salary: String::new(),
                            job_desc: summary,
                        });
                    }
                },
                UserEvent::AiCenterAction(msg) => match msg {
                    AiCenterIpcMessage::Refresh => {
                        if let Some(ac_wv) = platform_webviews.get(&PlatformTab::AiCenter) {
                            let detected = detect_system_proxy().map(|c| c.raw_server);
                            let mut snap = ledger.snapshot(&app_settings, detected);
                            if let Ok(val) = storage.storage_get("local:base-resume", None) {
                                if let Some(s) = val.as_str() {
                                    snap.saved_resume = s.to_string();
                                }
                            }
                            let js = format_ai_center_render_js(&snap);
                            let _ = ac_wv.evaluate_script(&js);
                        }
                    }
                    AiCenterIpcMessage::SaveAiConfig { config } => {
                        app_settings.ai = config.clone();
                        app_settings.save_to(&AppSettings::default_file_path());
                        let entry = serde_json::json!([{
                            "key": "default",
                            "name": config.provider,
                            "data": {
                                "provider": config.provider,
                                "base_url": config.base_url,
                                "api_key": config.api_key,
                                "model": config.model
                            }
                        }]);
                        let _ = storage.storage_set("local:conf-model", entry);
                        let _ = storage.storage_set(
                            "local:ai-preference",
                            serde_json::Value::String(config.preference_prompt.clone()),
                        );
                        let _ = storage.flush();
                        let _ = proxy.send_event(UserEvent::BroadcastRuntimeConfig);
                    }
                    AiCenterIpcMessage::TestAiConnection { config } => {
                        app_settings.ai = config.clone();
                        app_settings.save_to(&AppSettings::default_file_path());
                        let entry = serde_json::json!([{
                            "key": "default",
                            "name": config.provider,
                            "data": {
                                "provider": config.provider,
                                "base_url": config.base_url,
                                "api_key": config.api_key,
                                "model": config.model
                            }
                        }]);
                        let _ = storage.storage_set("local:conf-model", entry);
                        let _ = storage.storage_set(
                            "local:ai-preference",
                            serde_json::Value::String(config.preference_prompt.clone()),
                        );
                        let _ = storage.flush();

                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let req = AiQuickAssistRequest {
                                request_id: "aic-test".to_string(),
                                mode: "score".to_string(),
                                platform: "连接测试".to_string(),
                                page_title: "前端开发工程师".to_string(),
                                jd_text: "熟悉 Vue / React / TypeScript，负责 Web 前端开发。".to_string(),
                            };
                            let (ok, text) = match execute_ai_quick_assist(&st, &client, &req) {
                                Ok(reply) => (true, reply.chars().take(120).collect::<String>()),
                                Err(err) => (false, err),
                            };
                            let t_json = serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!("window.__BH_AIC_TEST_AI__ && window.__BH_AIC_TEST_AI__({ok}, {t_json});");
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(PlatformTab::AiCenter, js));
                        });
                    }
                    AiCenterIpcMessage::DiscoverMagpie => {
                        let client = diag_http_client.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let res = discover_local_magpie(&client);
                            let json = serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string());
                            let js = format!(
                                "window.__BH_AIC_MAGPIE_RESULT__ && window.__BH_AIC_MAGPIE_RESULT__({json});"
                            );
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(
                                PlatformTab::AiCenter,
                                js,
                            ));
                        });
                    }
                    AiCenterIpcMessage::SaveAmapConfig { config } => {
                        app_settings.amap = config;
                        app_settings.save_to(&AppSettings::default_file_path());
                        let _ = proxy.send_event(UserEvent::BroadcastRuntimeConfig);
                    }
                    AiCenterIpcMessage::TestAmapCommute { config, destination } => {
                        app_settings.amap = config.clone();
                        app_settings.save_to(&AppSettings::default_file_path());
                        let client = diag_http_client.clone();
                        let amap = amap_service.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let req = AmapCommuteRequest {
                                request_id: "aic-amap-test".to_string(),
                                api_key: config.api_key,
                                origin: config.origin,
                                destination,
                                city: Some(config.city),
                                mode: config.mode,
                            };
                            let res = amap.evaluate_commute(&client, &req);
                            let ok = res.ok;
                            let summary = if ok {
                                format!(
                                    "高德测算成功：直线 {} km，路线 {} km，通勤约 {} 分钟",
                                    res.straight_km.map(|v| format!("{v:.1}")).unwrap_or_else(|| "-".to_string()),
                                    res.route_km.map(|v| format!("{v:.1}")).unwrap_or_else(|| "-".to_string()),
                                    res.commute_minutes.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string()),
                                )
                            } else {
                                res.error.unwrap_or_else(|| "高德通勤测算失败".to_string())
                            };
                            let s_json = serde_json::to_string(&summary).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!("window.__BH_AIC_TEST_AMAP__ && window.__BH_AIC_TEST_AMAP__({ok}, {s_json});");
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(PlatformTab::AiCenter, js));
                        });
                    }
                    AiCenterIpcMessage::SyncBossResume => {
                        let _ = proxy.send_event(UserEvent::DashboardAction(DashboardIpcMessage::SyncBossResume));
                    }
                    AiCenterIpcMessage::ImportLocalResume => {
                        let _ = proxy.send_event(UserEvent::DashboardAction(DashboardIpcMessage::ImportLocalResume));
                    }
                    AiCenterIpcMessage::SaveBaseResume { text } => {
                        let _ = proxy.send_event(UserEvent::DashboardAction(DashboardIpcMessage::SaveBaseResume { text }));
                    }
                    AiCenterIpcMessage::AutoRewriteResume { base_resume } => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let ledger_clone = ledger.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (_cnt, brief) = ledger_clone.build_aggregated_jd_brief();
                            let (ok, text) = match auto_rewrite_resume_from_jd_stats(&st, &client, &base_resume, &brief) {
                                Ok(reply) => (true, reply),
                                Err(err) => (false, err),
                            };
                            let t_json = serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!("window.__BH_AIC_REWRITE_RESULT__ && window.__BH_AIC_REWRITE_RESULT__({ok}, {t_json});");
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(PlatformTab::AiCenter, js));
                        });
                    }
                    AiCenterIpcMessage::OptimizeResume { base_resume } => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let ledger_clone = ledger.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (_cnt, brief) = ledger_clone.build_aggregated_jd_brief();
                            let (ok, text) = match optimize_resume_from_jd_stats(&st, &client, &base_resume, &brief) {
                                Ok(reply) => (true, reply),
                                Err(err) => (false, err),
                            };
                            let t_json = serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!("window.__BH_AIC_OPT_RESULT__ && window.__BH_AIC_OPT_RESULT__({ok}, {t_json});");
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(PlatformTab::AiCenter, js));
                        });
                    }
                    AiCenterIpcMessage::ExportDirectPdf { base_resume } => {
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (ok, msg) = match render_plain_resume_to_a4_html(&base_resume) {
                                Ok((html, default_file_name)) => {
                                    let res = handle_save_pdf_with_picker(
                                        PdfSaveRequest { html, file_name: Some(default_file_name) },
                                        show_save_pdf_dialog,
                                        render_html_to_pdf_file,
                                    );
                                    if res.success {
                                        (true, format!("✅ 已按当前主简历原样导出 A4 PDF：\n{}", res.file_path.unwrap_or_default()))
                                    } else if res.canceled == Some(true) {
                                        (true, "已取消保存 PDF".to_string())
                                    } else {
                                        (false, res.error.unwrap_or_else(|| "生成 PDF 失败".to_string()))
                                    }
                                }
                                Err(err) => (false, err),
                            };
                            let m_json = serde_json::to_string(&msg).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!("window.__BH_AIC_OPT_RESULT__ && window.__BH_AIC_OPT_RESULT__({ok}, {m_json});");
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(PlatformTab::AiCenter, js));
                        });
                    }
                    AiCenterIpcMessage::PrepareSyncResumePdf { base_resume } => {
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (ok, msg) = match render_plain_resume_to_a4_html(&base_resume) {
                                Ok((html, default_file_name)) => {
                                    let dir = dirs::download_dir().unwrap_or_else(default_app_data_dir);
                                    let dest = dir.join(&default_file_name);
                                    match render_html_to_pdf_file(&html, &dest) {
                                        Ok(()) => {
                                            #[cfg(target_os = "windows")]
                                            {
                                                let _ = std::process::Command::new("explorer")
                                                    .arg(format!("/select,{}", dest.display()))
                                                    .spawn();
                                            }
                                            (
                                                true,
                                                format!(
                                                    "✅ 最新主简历 PDF 已自动生成并在文件夹中选中：\n{}\n\n现在点击下方任意平台按钮（BOSS / 猎聘 / 智联 / 脉脉 / 拉勾 / 前程无忧），把该 PDF 拖进「上传附件简历」即可完成多平台同步！",
                                                    dest.display()
                                                ),
                                            )
                                        }
                                        Err(err) => (false, err.to_string()),
                                    }
                                }
                                Err(err) => (false, err),
                            };
                            let m_json = serde_json::to_string(&msg).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!("window.__BH_AIC_OPT_RESULT__ && window.__BH_AIC_OPT_RESULT__({ok}, {m_json});");
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(PlatformTab::AiCenter, js));
                        });
                    }
                    AiCenterIpcMessage::OpenPlatformResumePage { tab, url } => {
                        if let Some(target_tab) = PlatformTab::from_id(&tab) {
                            let _ = proxy.send_event(UserEvent::SwitchTab(target_tab));
                            let _ = proxy.send_event(UserEvent::NavigatePlatformUrl(target_tab, url));
                        }
                    }
                    AiCenterIpcMessage::ExportOptimizedPdf { base_resume } => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let ledger_clone = ledger.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (_cnt, brief) = ledger_clone.build_aggregated_jd_brief();
                            let req = AiTailorResumeRequest {
                                request_id: "aic-opt-pdf".to_string(),
                                company: "高频目标岗位通用优化版".to_string(),
                                job_title: "按已投递岗位统计优化".to_string(),
                                jd_text: brief,
                                base_resume,
                            };
                            let (ok, msg) = match generate_tailored_resume_html(&st, &client, &req) {
                                Ok((html, default_file_name)) => {
                                    let res = handle_save_pdf_with_picker(
                                        PdfSaveRequest { html, file_name: Some(default_file_name) },
                                        show_save_pdf_dialog,
                                        render_html_to_pdf_file,
                                    );
                                    if res.success {
                                        (true, format!("✅ 已生成优化版 A4 PDF 简历：\n{}", res.file_path.unwrap_or_default()))
                                    } else if res.canceled == Some(true) {
                                        (true, "已取消保存 PDF".to_string())
                                    } else {
                                        (false, res.error.unwrap_or_else(|| "生成 PDF 失败".to_string()))
                                    }
                                }
                                Err(err) => (false, err),
                            };
                            let m_json = serde_json::to_string(&msg).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!("window.__BH_AIC_OPT_RESULT__ && window.__BH_AIC_OPT_RESULT__({ok}, {m_json});");
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(PlatformTab::AiCenter, js));
                        });
                    }
                    AiCenterIpcMessage::ChatResume {
                        base_resume,
                        history,
                        message,
                    } => {
                        let st = storage.clone();
                        let client = diag_http_client.clone();
                        let ledger_clone = ledger.clone();
                        let proxy_clone = proxy.clone();
                        thread::spawn(move || {
                            let (_cnt, brief) = ledger_clone.build_aggregated_jd_brief();
                            let (ok, reply) = match execute_ai_resume_chat(
                                &st,
                                &client,
                                &base_resume,
                                &brief,
                                &history,
                                &message,
                            ) {
                                Ok(t) => (true, t),
                                Err(e) => (false, e),
                            };
                            let r_json = serde_json::to_string(&reply).unwrap_or_else(|_| "\"\"".to_string());
                            let js = format!(
                                "window.__BH_AIC_CHAT_RESULT__ && window.__BH_AIC_CHAT_RESULT__({ok}, {r_json});"
                            );
                            let _ = proxy_clone.send_event(UserEvent::EvaluatePlatformJs(
                                PlatformTab::AiCenter,
                                js,
                            ));
                        });
                    }
                },
                UserEvent::BossResumeSynced { ok, text, error } => {
                    if ok && !text.trim().is_empty() {
                        let _ = storage.storage_set(
                            "local:base-resume",
                            serde_json::Value::String(text.clone()),
                        );
                        let _ = storage.flush();
                        if let Ok(t_json) = serde_json::to_string(&text) {
                            let boss_js = format!(
                                "window.__BH_APPLY_RESUME_TEXT__ && window.__BH_APPLY_RESUME_TEXT__({t_json});"
                            );
                            let _ = proxy.send_event(UserEvent::EvaluateMainJs(boss_js));
                        }
                    }
                    let text_json =
                        serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".to_string());
                    let err_json = serde_json::to_string(&error.unwrap_or_default())
                        .unwrap_or_else(|_| "\"\"".to_string());
                    if platform_webviews.contains_key(&PlatformTab::Dashboard) {
                        let js = format!(
                            "window.__BH_DASH_RESUME_SYNCED__ && window.__BH_DASH_RESUME_SYNCED__({ok}, {text_json}, {err_json});"
                        );
                        let _ = proxy.send_event(UserEvent::EvaluatePlatformJs(
                            PlatformTab::Dashboard,
                            js,
                        ));
                    }
                    if platform_webviews.contains_key(&PlatformTab::AiCenter) {
                        let js = format!(
                            "window.__BH_AIC_RESUME_SYNCED__ && window.__BH_AIC_RESUME_SYNCED__({ok}, {text_json}, {err_json});"
                        );
                        let _ = proxy.send_event(UserEvent::EvaluatePlatformJs(
                            PlatformTab::AiCenter,
                            js,
                        ));
                    }
                }
                UserEvent::BroadcastRuntimeConfig => {
                    let snap = ledger.snapshot(&app_settings, None);
                    for (&tab, wv) in &platform_webviews {
                        if tab == PlatformTab::Dashboard || tab == PlatformTab::AiCenter {
                            continue;
                        }
                        let today_count = snap
                            .today_by_platform
                            .get(tab.label())
                            .copied()
                            .unwrap_or(0);
                        let payload = serde_json::json!({
                            "customBlacklist": app_settings.custom_blacklist,
                            "appliedCompanies": snap.applied_companies,
                            "dailyLimit": app_settings.daily_limit_per_platform,
                            "todayCount": today_count,
                            "aiMinScore": app_settings.ai.min_score,
                            "amap": app_settings.amap
                        });
                        if let Ok(json_str) = serde_json::to_string(&payload) {
                            let js = format!(
                                "window.__BH_SYNC_RUNTIME_CONFIG__ && window.__BH_SYNC_RUNTIME_CONFIG__({json_str});"
                            );
                            let _ = wv.evaluate_script(&js);
                        }
                    }
                }
            },
            _ => {}
        }
    });
}
