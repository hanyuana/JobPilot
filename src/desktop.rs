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
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "windows")]
use tao::platform::windows::WindowExtWindows;
#[cfg(target_os = "windows")]
use wry::WebViewBuilderExtWindows;

use crate::bridge::{
    format_comctx_delivery_js, format_pdf_result_delivery_js, resolve_app_icon_path,
    resolve_extension_dir, ExtensionBundle, IpcRequest, EMBEDDED_ICON_PNG,
};
use crate::comctx::ComctxProvider;
use crate::dialogs::{show_message_box, show_save_pdf_dialog};
use crate::http_client::BackgroundHttpClient;
use crate::image_store::ImageStore;
use crate::installer::{create_desktop_shortcut_for_current_exe, export_editable_extension_dir};
use crate::logger::RuntimeLogger;
use crate::menu::{build_application_menu, AppMenuAction};
use crate::pdf::{handle_save_pdf_with_picker, render_html_to_pdf_file, PdfSaveRequest};
use crate::proxy::{build_boss_webview_browser_args, detect_system_proxy};
use crate::storage::ExtensionStorage;
use crate::url_policy::{
    classify_ai_window_open, classify_main_window_open, is_boss_url, is_trusted_ai_console_url,
    WindowOpenDisposition, AI_PARTITION, PARTITION, START_URL,
};

#[derive(Debug, Clone)]
pub enum UserEvent {
    /// Evaluate JavaScript in the main WebView
    EvaluateMainJs(String),
    /// Evaluate `boss.js` in the main WebView when a Boss直聘 page finishes DOM init
    InjectBossJs,
    /// Navigate main WebView to a URL
    NavigateMain(String),
    /// Open or focus the AI Console window at the specified URL
    OpenAiConsole(String),
    /// Focus and flash the main window for human verification
    FocusVerificationWindow(Option<String>),
    /// Reset always-on-top state after verification flash duration (1800ms)
    ClearVerificationTopmost,
    /// Native menu action
    MenuAction(AppMenuAction),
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

fn focus_verification_window(window: &Window, proxy: &EventLoopProxy<UserEvent>) {
    if window.is_minimized() {
        window.set_minimized(false);
    }
    window.set_visible(true);
    window.set_focus();
    window.request_user_attention(Some(tao::window::UserAttentionType::Critical));
    window.set_always_on_top(true);

    let proxy_clone = proxy.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(1800));
        let _ = proxy_clone.send_event(UserEvent::ClearVerificationTopmost);
    });
}

pub fn run_desktop_app() -> Result<()> {
    let logger = RuntimeLogger::default_app_logger();
    logger.log("app-starting", "BossHelper Rust desktop runtime initializing");

    let storage = ExtensionStorage::default_app_storage()
        .context("初始化本地存储失败")?;
    let image_store = ImageStore::default_app_store()
        .context("初始化图片缓存库失败")?;
    let http_client = BackgroundHttpClient::new();
    let comctx_provider = Arc::new(ComctxProvider::new(
        storage,
        image_store,
        http_client,
        logger.clone(),
    ));

    let extension_bundle = Arc::new(
        ExtensionBundle::load_default()
            .context("未找到或无法加载桌面版扩展 resources/extension")?,
    );
    let init_script = extension_bundle.build_init_script();
    let boss_eval_script = Arc::new(extension_bundle.build_boss_js_eval_script());

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Forward muda menu events into the tao event loop
    let menu = build_application_menu().context("创建应用菜单失败")?;
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if let Some(action) = AppMenuAction::from_menu_id(event.id().0.as_str()) {
            let _ = menu_proxy.send_event(UserEvent::MenuAction(action));
        }
    }));

    let app_icon = load_window_icon();

    // Main window (1440x920, min 1024x680) matching createWindow() in main.cjs
    let main_window = WindowBuilder::new()
        .with_title("BossHelper")
        .with_inner_size(LogicalSize::new(1440.0, 920.0))
        .with_min_inner_size(LogicalSize::new(1024.0, 680.0))
        .with_window_icon(app_icon.clone())
        .build(&event_loop)
        .context("创建主窗口失败")?;

    #[cfg(target_os = "windows")]
    {
        let _ = unsafe { menu.init_for_hwnd(main_window.hwnd() as isize) };
    }

    let main_window_id: WindowId = main_window.id();
    let mut main_web_context = WebContext::new(Some(partition_data_dir(PARTITION)));

    let ipc_proxy = proxy.clone();
    let ipc_provider = Arc::clone(&comctx_provider);
    let ipc_logger = logger.clone();

    let nav_proxy = proxy.clone();
    let popup_proxy = proxy.clone();

    // Split-routing: Boss直聘 domains bypass proxy ports (direct), while AI APIs follow system proxy.
    let system_proxy = detect_system_proxy();
    let browser_args = build_boss_webview_browser_args(system_proxy.as_ref());
    logger.log(
        "proxy-policy",
        &format!(
            "split-routing (boss=direct, ai=system-proxy) args={browser_args}"
        ),
    );

    let main_webview_builder = WebViewBuilder::new_with_web_context(&mut main_web_context)
        .with_url(START_URL)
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
            }
        })
        .with_navigation_handler(move |url: String| {
            if url == "about:blank" || url.starts_with("data:") || is_boss_url(&url) {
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

    let main_webview = main_webview_builder
        .build(&main_window)
        .context("初始化主 WebView 失败")?;

    // State for the optional AI Console popup window (openAiConsole in main.cjs)
    let mut ai_console_window: Option<(Window, WebView, WebContext)> = None;
    let mut zoom_factor: f64 = 1.0;

    event_loop.run(move |event, event_loop_target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::NewEvents(StartCause::Init) => {
                logger.log("app-ready", START_URL);
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if window_id == main_window_id {
                    logger.log("main-window-closed", "");
                    ai_console_window = None;
                    *control_flow = ControlFlow::Exit;
                } else if ai_console_window
                    .as_ref()
                    .map(|(w, _, _)| w.id() == window_id)
                    == Some(true)
                {
                    ai_console_window = None;
                }
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::EvaluateMainJs(script) => {
                    let _ = main_webview.evaluate_script(&script);
                }
                UserEvent::InjectBossJs => {
                    let ext_boss_js = resolve_extension_dir().join("boss.js");
                    if ext_boss_js.exists() {
                        if let Ok(bundle) = ExtensionBundle::load_default() {
                            let _ = main_webview.evaluate_script(&bundle.build_boss_js_eval_script());
                            return;
                        }
                    }
                    let _ = main_webview.evaluate_script(&boss_eval_script);
                }
                UserEvent::NavigateMain(url) => {
                    let _ = main_webview.load_url(&url);
                }
                UserEvent::FocusVerificationWindow(detail) => {
                    if let Some(msg) = detail {
                        logger.log("human-verification-required", &msg);
                    }
                    focus_verification_window(&main_window, &proxy);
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
                        let _ = main_webview.load_url(START_URL);
                    }
                    AppMenuAction::Reload => {
                        let _ = main_webview.evaluate_script("location.reload();");
                    }
                    AppMenuAction::ForceReload => {
                        let _ = main_webview.evaluate_script("location.reload(true);");
                    }
                    AppMenuAction::ToggleDevTools => {
                        if main_webview.is_devtools_open() {
                            main_webview.close_devtools();
                        } else {
                            main_webview.open_devtools();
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
                    AppMenuAction::Quit => {
                        logger.log("app-quit", "menu quit requested");
                        ai_console_window = None;
                        *control_flow = ControlFlow::Exit;
                    }
                    AppMenuAction::ZoomReset => {
                        zoom_factor = 1.0;
                        let _ = main_webview.zoom(zoom_factor);
                    }
                    AppMenuAction::ZoomIn => {
                        zoom_factor = (zoom_factor + 0.1).min(3.0);
                        let _ = main_webview.zoom(zoom_factor);
                    }
                    AppMenuAction::ZoomOut => {
                        zoom_factor = (zoom_factor - 0.1).max(0.5);
                        let _ = main_webview.zoom(zoom_factor);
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
            },
            _ => {}
        }
    });
}
