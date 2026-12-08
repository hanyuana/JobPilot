use anyhow::Result;
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuItem, PredefinedMenuItem, Submenu};

pub const MENU_ID_HOME: &str = "bosshelper.home";
pub const MENU_ID_JOBS: &str = "bosshelper.jobs";
pub const MENU_ID_CHAT: &str = "bosshelper.chat";
pub const MENU_ID_RESUME: &str = "bosshelper.resume";
pub const MENU_ID_PLATFORM_LIEPIN: &str = "bosshelper.platform_liepin";
pub const MENU_ID_PLATFORM_IGUOPIN: &str = "bosshelper.platform_iguopin";
pub const MENU_ID_PLATFORM_YINGJIESHENG: &str = "bosshelper.platform_yingjiesheng";
pub const MENU_ID_PLATFORM_ZHAOPIN: &str = "bosshelper.platform_zhaopin";
pub const MENU_ID_PLATFORM_51JOB: &str = "bosshelper.platform_51job";
pub const MENU_ID_RELOAD: &str = "bosshelper.reload";
pub const MENU_ID_FORCE_RELOAD: &str = "bosshelper.force_reload";
pub const MENU_ID_DEVTOOLS: &str = "bosshelper.devtools";
pub const MENU_ID_EDIT_EXTENSION: &str = "bosshelper.edit_extension";
pub const MENU_ID_CREATE_SHORTCUT: &str = "bosshelper.create_shortcut";
pub const MENU_ID_BACKUP_EXPORT: &str = "bosshelper.backup_export";
pub const MENU_ID_BACKUP_RESTORE: &str = "bosshelper.backup_restore";
pub const MENU_ID_OPEN_LOGS: &str = "bosshelper.open_logs";
pub const MENU_ID_OPEN_DATA: &str = "bosshelper.open_data";
pub const MENU_ID_AI_DIAGNOSE: &str = "bosshelper.ai_diagnose";
pub const MENU_ID_AI_DEEPSEEK: &str = "bosshelper.ai_deepseek";
pub const MENU_ID_AI_DOUBAO: &str = "bosshelper.ai_doubao";
pub const MENU_ID_HIDE_TO_TRAY: &str = "bosshelper.hide_to_tray";
pub const MENU_ID_SHOW_WINDOW: &str = "bosshelper.show_window";
pub const MENU_ID_QUIT: &str = "bosshelper.quit";
pub const MENU_ID_ZOOM_RESET: &str = "bosshelper.zoom_reset";
pub const MENU_ID_ZOOM_IN: &str = "bosshelper.zoom_in";
pub const MENU_ID_ZOOM_OUT: &str = "bosshelper.zoom_out";
pub const MENU_ID_FULLSCREEN: &str = "bosshelper.fullscreen";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMenuAction {
    NavigateHome,
    NavigateJobs,
    NavigateChat,
    NavigateResume,
    SwitchLiepin,
    SwitchIGuopin,
    SwitchYingjiesheng,
    SwitchZhaopin,
    Switch51Job,
    Reload,
    ForceReload,
    ToggleDevTools,
    OpenExtensionEditor,
    CreateDesktopShortcut,
    ExportBackup,
    RestoreBackup,
    OpenLogsDir,
    OpenDataDir,
    DiagnoseAiModels,
    OpenDeepSeekConsole,
    OpenDoubaoConsole,
    HideToTray,
    ShowMainWindow,
    Quit,
    ZoomReset,
    ZoomIn,
    ZoomOut,
    ToggleFullscreen,
}

impl AppMenuAction {
    pub fn from_menu_id(id: &str) -> Option<Self> {
        match id {
            MENU_ID_HOME => Some(Self::NavigateHome),
            MENU_ID_JOBS => Some(Self::NavigateJobs),
            MENU_ID_CHAT => Some(Self::NavigateChat),
            MENU_ID_RESUME => Some(Self::NavigateResume),
            MENU_ID_PLATFORM_LIEPIN => Some(Self::SwitchLiepin),
            MENU_ID_PLATFORM_IGUOPIN => Some(Self::SwitchIGuopin),
            MENU_ID_PLATFORM_YINGJIESHENG => Some(Self::SwitchYingjiesheng),
            MENU_ID_PLATFORM_ZHAOPIN => Some(Self::SwitchZhaopin),
            MENU_ID_PLATFORM_51JOB => Some(Self::Switch51Job),
            MENU_ID_RELOAD => Some(Self::Reload),
            MENU_ID_FORCE_RELOAD => Some(Self::ForceReload),
            MENU_ID_DEVTOOLS => Some(Self::ToggleDevTools),
            MENU_ID_EDIT_EXTENSION => Some(Self::OpenExtensionEditor),
            MENU_ID_CREATE_SHORTCUT => Some(Self::CreateDesktopShortcut),
            MENU_ID_BACKUP_EXPORT => Some(Self::ExportBackup),
            MENU_ID_BACKUP_RESTORE => Some(Self::RestoreBackup),
            MENU_ID_OPEN_LOGS => Some(Self::OpenLogsDir),
            MENU_ID_OPEN_DATA => Some(Self::OpenDataDir),
            MENU_ID_AI_DIAGNOSE => Some(Self::DiagnoseAiModels),
            MENU_ID_AI_DEEPSEEK => Some(Self::OpenDeepSeekConsole),
            MENU_ID_AI_DOUBAO => Some(Self::OpenDoubaoConsole),
            MENU_ID_HIDE_TO_TRAY => Some(Self::HideToTray),
            MENU_ID_SHOW_WINDOW => Some(Self::ShowMainWindow),
            MENU_ID_QUIT => Some(Self::Quit),
            MENU_ID_ZOOM_RESET => Some(Self::ZoomReset),
            MENU_ID_ZOOM_IN => Some(Self::ZoomIn),
            MENU_ID_ZOOM_OUT => Some(Self::ZoomOut),
            MENU_ID_FULLSCREEN => Some(Self::ToggleFullscreen),
            _ => None,
        }
    }
}

/// Builds the application menu bar matching `createApplicationMenu` in `main.cjs`.
pub fn build_application_menu() -> Result<Menu> {
    let menu = Menu::new();

    // 1. BossHelper menu
    let boss_submenu = Submenu::new("BossHelper", true);
    let item_home = MenuItem::with_id(
        MENU_ID_HOME,
        "返回职位页",
        true,
        Some(Accelerator::new(
            Modifiers::CONTROL | Modifiers::SHIFT,
            Code::KeyH,
        )),
    );
    let item_reload = MenuItem::with_id(
        MENU_ID_RELOAD,
        "刷新",
        true,
        Some(Accelerator::new(Modifiers::CONTROL, Code::KeyR)),
    );
    let item_force_reload = MenuItem::with_id(
        MENU_ID_FORCE_RELOAD,
        "强制刷新",
        true,
        Some(Accelerator::new(
            Modifiers::CONTROL | Modifiers::SHIFT,
            Code::KeyR,
        )),
    );
    let item_devtools = MenuItem::with_id(
        MENU_ID_DEVTOOLS,
        "开发者工具",
        true,
        Some(Accelerator::new(
            Modifiers::CONTROL | Modifiers::SHIFT,
            Code::KeyI,
        )),
    );
    let item_edit_ext = MenuItem::with_id(
        MENU_ID_EDIT_EXTENSION,
        "导出/打开扩展热编辑目录",
        true,
        Some(Accelerator::new(
            Modifiers::CONTROL | Modifiers::SHIFT,
            Code::KeyE,
        )),
    );
    let item_shortcut = MenuItem::with_id(
        MENU_ID_CREATE_SHORTCUT,
        "创建桌面快捷方式",
        true,
        None,
    );
    let item_hide_tray = MenuItem::with_id(
        MENU_ID_HIDE_TO_TRAY,
        "隐藏到系统托盘（后台挂机）",
        true,
        None,
    );
    let item_quit = MenuItem::with_id(
        MENU_ID_QUIT,
        "彻底退出",
        true,
        Some(Accelerator::new(Modifiers::ALT, Code::F4)),
    );

    boss_submenu.append_items(&[
        &item_home,
        &PredefinedMenuItem::separator(),
        &item_reload,
        &item_force_reload,
        &item_devtools,
        &PredefinedMenuItem::separator(),
        &item_edit_ext,
        &item_shortcut,
        &PredefinedMenuItem::separator(),
        &item_hide_tray,
        &item_quit,
    ])?;

    // 2. 招聘平台切换 menu
    let platform_submenu = Submenu::new("平台", true);
    let plat_boss = MenuItem::with_id(MENU_ID_HOME, "BOSS 直聘（完整自动化）", true, None);
    let plat_liepin = MenuItem::with_id(MENU_ID_PLATFORM_LIEPIN, "猎聘 (liepin.com)", true, None);
    let plat_iguopin = MenuItem::with_id(MENU_ID_PLATFORM_IGUOPIN, "国聘 (iguopin.com)", true, None);
    let plat_yjs = MenuItem::with_id(
        MENU_ID_PLATFORM_YINGJIESHENG,
        "应届生求职网 (yingjiesheng.com)",
        true,
        None,
    );
    let plat_zhaopin = MenuItem::with_id(MENU_ID_PLATFORM_ZHAOPIN, "智联招聘 (zhaopin.com)", true, None);
    let plat_51job = MenuItem::with_id(MENU_ID_PLATFORM_51JOB, "前程无忧 (51job.com)", true, None);
    platform_submenu.append_items(&[
        &plat_boss,
        &PredefinedMenuItem::separator(),
        &plat_liepin,
        &plat_iguopin,
        &plat_yjs,
        &plat_zhaopin,
        &plat_51job,
    ])?;

    // 3. 快捷导航 menu
    let nav_submenu = Submenu::new("导航", true);
    let nav_recommend = MenuItem::with_id(MENU_ID_HOME, "推荐职位", true, None);
    let nav_jobs = MenuItem::with_id(MENU_ID_JOBS, "搜索职位", true, None);
    let nav_chat = MenuItem::with_id(MENU_ID_CHAT, "沟通消息", true, None);
    let nav_resume = MenuItem::with_id(MENU_ID_RESUME, "我的简历", true, None);
    nav_submenu.append_items(&[&nav_recommend, &nav_jobs, &nav_chat, &nav_resume])?;

    // 3. 数据与备份 menu
    let data_submenu = Submenu::new("数据", true);
    let item_backup_export = MenuItem::with_id(MENU_ID_BACKUP_EXPORT, "一键备份全部数据 (.zip)", true, None);
    let item_backup_restore = MenuItem::with_id(MENU_ID_BACKUP_RESTORE, "从备份文件恢复数据", true, None);
    let item_open_data = MenuItem::with_id(MENU_ID_OPEN_DATA, "打开数据目录", true, None);
    let item_open_logs = MenuItem::with_id(MENU_ID_OPEN_LOGS, "打开运行日志目录", true, None);
    data_submenu.append_items(&[
        &item_backup_export,
        &item_backup_restore,
        &PredefinedMenuItem::separator(),
        &item_open_data,
        &item_open_logs,
    ])?;

    // 4. AI 助手 menu
    let ai_submenu = Submenu::new("AI", true);
    let item_ai_diagnose = MenuItem::with_id(MENU_ID_AI_DIAGNOSE, "一键诊断与测速", true, None);
    let item_ai_deepseek = MenuItem::with_id(MENU_ID_AI_DEEPSEEK, "打开 DeepSeek 控制台", true, None);
    let item_ai_doubao = MenuItem::with_id(MENU_ID_AI_DOUBAO, "打开豆包方舟控制台", true, None);
    ai_submenu.append_items(&[
        &item_ai_diagnose,
        &PredefinedMenuItem::separator(),
        &item_ai_deepseek,
        &item_ai_doubao,
    ])?;

    // 5. 编辑 menu
    let edit_submenu = Submenu::new("编辑", true);
    edit_submenu.append_items(&[
        &PredefinedMenuItem::undo(Some("撤销")),
        &PredefinedMenuItem::redo(Some("重做")),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::cut(Some("剪切")),
        &PredefinedMenuItem::copy(Some("复制")),
        &PredefinedMenuItem::paste(Some("粘贴")),
        &PredefinedMenuItem::select_all(Some("全选")),
    ])?;

    // 3. 显示 menu
    let view_submenu = Submenu::new("显示", true);
    let item_zoom_reset = MenuItem::with_id(
        MENU_ID_ZOOM_RESET,
        "实际大小",
        true,
        Some(Accelerator::new(Modifiers::CONTROL, Code::Digit0)),
    );
    let item_zoom_in = MenuItem::with_id(
        MENU_ID_ZOOM_IN,
        "放大",
        true,
        Some(Accelerator::new(Modifiers::CONTROL, Code::Equal)),
    );
    let item_zoom_out = MenuItem::with_id(
        MENU_ID_ZOOM_OUT,
        "缩小",
        true,
        Some(Accelerator::new(Modifiers::CONTROL, Code::Minus)),
    );
    let item_fullscreen = MenuItem::with_id(
        MENU_ID_FULLSCREEN,
        "切换全屏",
        true,
        Some(Accelerator::new(Modifiers::empty(), Code::F11)),
    );
    view_submenu.append_items(&[
        &item_zoom_reset,
        &item_zoom_in,
        &item_zoom_out,
        &PredefinedMenuItem::separator(),
        &item_fullscreen,
    ])?;

    menu.append_items(&[
        &boss_submenu,
        &platform_submenu,
        &nav_submenu,
        &data_submenu,
        &ai_submenu,
        &edit_submenu,
        &view_submenu,
    ])?;
    Ok(menu)
}

/// Builds the system tray context menu for background auto-delivery mode.
pub fn build_tray_menu() -> Result<Menu> {
    let menu = Menu::new();
    let item_show = MenuItem::with_id(MENU_ID_SHOW_WINDOW, "显示主窗口", true, None);
    let item_home = MenuItem::with_id(MENU_ID_HOME, "返回推荐职位", true, None);
    let item_chat = MenuItem::with_id(MENU_ID_CHAT, "打开沟通消息", true, None);
    let item_logs = MenuItem::with_id(MENU_ID_OPEN_LOGS, "打开日志目录", true, None);
    let item_quit = MenuItem::with_id(MENU_ID_QUIT, "退出 BossHelper", true, None);
    menu.append_items(&[
        &item_show,
        &PredefinedMenuItem::separator(),
        &item_home,
        &item_chat,
        &item_logs,
        &PredefinedMenuItem::separator(),
        &item_quit,
    ])?;
    Ok(menu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_menu_id_mapping() {
        assert_eq!(
            AppMenuAction::from_menu_id(MENU_ID_HOME),
            Some(AppMenuAction::NavigateHome)
        );
        assert_eq!(
            AppMenuAction::from_menu_id(MENU_ID_DEVTOOLS),
            Some(AppMenuAction::ToggleDevTools)
        );
        assert_eq!(
            AppMenuAction::from_menu_id(MENU_ID_QUIT),
            Some(AppMenuAction::Quit)
        );
        assert_eq!(AppMenuAction::from_menu_id("unknown"), None);
    }
}
