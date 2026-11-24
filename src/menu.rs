use anyhow::Result;
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuItem, PredefinedMenuItem, Submenu};

pub const MENU_ID_HOME: &str = "bosshelper.home";
pub const MENU_ID_RELOAD: &str = "bosshelper.reload";
pub const MENU_ID_FORCE_RELOAD: &str = "bosshelper.force_reload";
pub const MENU_ID_DEVTOOLS: &str = "bosshelper.devtools";
pub const MENU_ID_EDIT_EXTENSION: &str = "bosshelper.edit_extension";
pub const MENU_ID_CREATE_SHORTCUT: &str = "bosshelper.create_shortcut";
pub const MENU_ID_QUIT: &str = "bosshelper.quit";
pub const MENU_ID_ZOOM_RESET: &str = "bosshelper.zoom_reset";
pub const MENU_ID_ZOOM_IN: &str = "bosshelper.zoom_in";
pub const MENU_ID_ZOOM_OUT: &str = "bosshelper.zoom_out";
pub const MENU_ID_FULLSCREEN: &str = "bosshelper.fullscreen";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMenuAction {
    NavigateHome,
    Reload,
    ForceReload,
    ToggleDevTools,
    OpenExtensionEditor,
    CreateDesktopShortcut,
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
            MENU_ID_RELOAD => Some(Self::Reload),
            MENU_ID_FORCE_RELOAD => Some(Self::ForceReload),
            MENU_ID_DEVTOOLS => Some(Self::ToggleDevTools),
            MENU_ID_EDIT_EXTENSION => Some(Self::OpenExtensionEditor),
            MENU_ID_CREATE_SHORTCUT => Some(Self::CreateDesktopShortcut),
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
    let item_quit = MenuItem::with_id(
        MENU_ID_QUIT,
        "退出",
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
        &item_quit,
    ])?;

    // 2. 编辑 menu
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

    menu.append_items(&[&boss_submenu, &edit_submenu, &view_submenu])?;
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
