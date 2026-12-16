#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::Command;

use job_pilot::desktop::run_desktop_app_with_options;
use job_pilot::dialogs::show_message_box;
use job_pilot::installer::{export_editable_extension_dir, install_application};
use job_pilot::logger::RuntimeLogger;
use job_pilot::single_instance::SingleInstanceLock;

fn main() {
    let logger = RuntimeLogger::default_app_logger();

    // Mirror process.on('uncaughtExceptionMonitor') in main.cjs
    let panic_logger = logger.clone();
    std::panic::set_hook(Box::new(move |panic_info| {
        panic_logger.log("uncaught-exception", &panic_info.to_string());
    }));

    let args: Vec<String> = std::env::args().collect();

    // Headless MCP Server mode (stdio JSON-RPC 2.0) for Antigravity / Codex / WorkBuddy / Cursor
    if args.iter().any(|a| a == "--mcp") {
        job_pilot::mcp_server::run_mcp_stdio_server();
        return;
    }
    let exe_name = args
        .first()
        .and_then(|p| std::path::Path::new(p).file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // If invoked with `--install` or named `*setup*.exe` / `*install*.exe`, perform one-click installation
    if args.iter().any(|a| a == "--install")
        || exe_name.contains("setup")
        || exe_name.contains("install")
    {
        match install_application() {
            Ok(installed_exe) => {
                logger.log("installed", &installed_exe.to_string_lossy());
                show_message_box(
                    "JobPilot 安装完成",
                    &format!(
                        "JobPilot 已成功安装到：\n{}\n\n• 已创建桌面与开始菜单快捷方式\n\n点击“确定”立即启动 JobPilot。",
                        installed_exe.display()
                    ),
                    false,
                );
                let _ = Command::new(&installed_exe).spawn();
                return;
            }
            Err(err) => {
                let msg = format!("{err:#}");
                logger.log("install-failed", &msg);
                show_message_box("JobPilot 安装失败", &msg, true);
                std::process::exit(1);
            }
        }
    }

    if args.iter().any(|a| a == "--export-extension") {
        let base_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        match export_editable_extension_dir(&base_dir) {
            Ok(ext_dir) => {
                show_message_box(
                    "扩展热编辑目录已导出",
                    &format!(
                        "已导出到：\n{}\n\n修改该目录下的 boss.js 或 CSS 后，在程序内按 Ctrl+R 刷新即可生效。",
                        ext_dir.display()
                    ),
                    false,
                );
                return;
            }
            Err(err) => {
                show_message_box("导出失败", &format!("{err:#}"), true);
                std::process::exit(1);
            }
        }
    }

    // Mirror app.requestSingleInstanceLock() in main.cjs
    let Some(_instance_lock) = SingleInstanceLock::try_acquire() else {
        return;
    };

    let start_hidden = args.iter().any(|a| a == "--hidden");
    if let Err(err) = run_desktop_app_with_options(start_hidden) {
        let msg = format!("{err:#}");
        logger.log("startup-failed", &msg);
        show_message_box("JobPilot 启动失败", &msg, true);
        std::process::exit(1);
    }
}
