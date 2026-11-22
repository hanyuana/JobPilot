#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use boss_helper::desktop::run_desktop_app;
use boss_helper::dialogs::show_message_box;
use boss_helper::logger::RuntimeLogger;
use boss_helper::single_instance::SingleInstanceLock;

fn main() {
    let logger = RuntimeLogger::default_app_logger();

    // Mirror process.on('uncaughtExceptionMonitor') in main.cjs
    let panic_logger = logger.clone();
    std::panic::set_hook(Box::new(move |panic_info| {
        panic_logger.log("uncaught-exception", &panic_info.to_string());
    }));

    // Mirror app.requestSingleInstanceLock() in main.cjs
    let Some(_instance_lock) = SingleInstanceLock::try_acquire() else {
        return;
    };

    if let Err(err) = run_desktop_app() {
        let msg = format!("{err:#}");
        logger.log("startup-failed", &msg);
        show_message_box("BossHelper 启动失败", &msg, true);
        std::process::exit(1);
    }
}
