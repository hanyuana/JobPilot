use serde::{Deserialize, Serialize};
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::Rect;

use crate::url_policy::{
    IGUOPIN_URL, JOB51_URL, LAGOU_URL, LIEPIN_URL, LINKEDIN_URL, MAIMAI_URL, START_URL,
    YINGJIESHENG_URL, ZHAOPIN_URL,
};

pub const TAB_BAR_HEIGHT: f64 = 44.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlatformTab {
    Boss,
    BossChat,
    Liepin,
    Zhaopin,
    Maimai,
    Lagou,
    LinkedIn,
    RemoteHub,
    IGuopin,
    Yingjiesheng,
    Job51,
    AiCenter,
    Dashboard,
}

impl PlatformTab {
    pub const ALL: [Self; 13] = [
        Self::Boss,
        Self::BossChat,
        Self::Liepin,
        Self::Zhaopin,
        Self::Maimai,
        Self::Lagou,
        Self::LinkedIn,
        Self::RemoteHub,
        Self::IGuopin,
        Self::Yingjiesheng,
        Self::Job51,
        Self::AiCenter,
        Self::Dashboard,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Boss => "boss",
            Self::BossChat => "bosschat",
            Self::Liepin => "liepin",
            Self::Zhaopin => "zhaopin",
            Self::Maimai => "maimai",
            Self::Lagou => "lagou",
            Self::LinkedIn => "linkedin",
            Self::RemoteHub => "remotehub",
            Self::IGuopin => "iguopin",
            Self::Yingjiesheng => "yingjiesheng",
            Self::Job51 => "job51",
            Self::AiCenter => "aicenter",
            Self::Dashboard => "dashboard",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "boss" => Some(Self::Boss),
            "bosschat" => Some(Self::BossChat),
            "liepin" => Some(Self::Liepin),
            "zhaopin" => Some(Self::Zhaopin),
            "maimai" => Some(Self::Maimai),
            "lagou" => Some(Self::Lagou),
            "linkedin" => Some(Self::LinkedIn),
            "remotehub" => Some(Self::RemoteHub),
            "iguopin" => Some(Self::IGuopin),
            "yingjiesheng" => Some(Self::Yingjiesheng),
            "job51" => Some(Self::Job51),
            "aicenter" => Some(Self::AiCenter),
            "dashboard" => Some(Self::Dashboard),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Boss => "BOSS 直聘",
            Self::BossChat => "BOSS消息",
            Self::Liepin => "猎聘",
            Self::Zhaopin => "智联招聘",
            Self::Maimai => "脉脉",
            Self::Lagou => "拉勾",
            Self::LinkedIn => "领英 LinkedIn",
            Self::RemoteHub => "GitHub/远程岗",
            Self::IGuopin => "国聘",
            Self::Yingjiesheng => "应届生",
            Self::Job51 => "前程无忧",
            Self::AiCenter => "AI 与高德",
            Self::Dashboard => "总览与台账",
        }
    }

    pub fn window_title(self) -> &'static str {
        match self {
            Self::Boss => "JobPilot",
            Self::BossChat => "JobPilot - BOSS 消息 (AI 自动回复)",
            Self::Liepin => "JobPilot - 猎聘",
            Self::Zhaopin => "JobPilot - 智联招聘",
            Self::Maimai => "JobPilot - 脉脉",
            Self::Lagou => "JobPilot - 拉勾",
            Self::LinkedIn => "JobPilot - 领英 LinkedIn",
            Self::RemoteHub => "JobPilot - GitHub / 远程岗聚合",
            Self::IGuopin => "JobPilot - 国聘",
            Self::Yingjiesheng => "JobPilot - 应届生求职网",
            Self::Job51 => "JobPilot - 前程无忧 51Job",
            Self::AiCenter => "JobPilot - AI / 高德 / 简历中心",
            Self::Dashboard => "JobPilot - 总览与台账",
        }
    }

    pub fn home_url(self) -> &'static str {
        match self {
            Self::Boss => START_URL,
            Self::BossChat => "https://www.zhipin.com/web/geek/chat",
            Self::Liepin => LIEPIN_URL,
            Self::Zhaopin => ZHAOPIN_URL,
            Self::Maimai => MAIMAI_URL,
            Self::Lagou => LAGOU_URL,
            Self::LinkedIn => LINKEDIN_URL,
            Self::RemoteHub => "about:blank",
            Self::IGuopin => IGUOPIN_URL,
            Self::Yingjiesheng => YINGJIESHENG_URL,
            Self::Job51 => JOB51_URL,
            Self::AiCenter => "about:blank",
            Self::Dashboard => "about:blank",
        }
    }

    /// Overseas platforms (like LinkedIn) should follow the system proxy instead of forced direct.
    pub fn uses_system_proxy(self) -> bool {
        matches!(self, Self::LinkedIn)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum TabBarIpcMessage {
    Switch { tab: String },
    Reload,
    OpenUpdate { url: String },
}

pub fn tab_bar_bounds(logical_width: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(logical_width.max(320.0), TAB_BAR_HEIGHT).into(),
    }
}

pub fn content_bounds(logical_width: f64, logical_height: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(0.0, TAB_BAR_HEIGHT).into(),
        size: LogicalSize::new(
            logical_width.max(320.0),
            (logical_height - TAB_BAR_HEIGHT).max(200.0),
        )
        .into(),
    }
}

/// Generates the JS call to synchronize active & background-alive tabs in the top Tab bar.
pub fn format_tab_sync_js(active: PlatformTab, loaded_tabs: &[PlatformTab]) -> String {
    let loaded_ids: Vec<&str> = loaded_tabs.iter().map(|t| t.id()).collect();
    let loaded_json = serde_json::to_string(&loaded_ids).unwrap_or_else(|_| "[\"boss\"]".to_string());
    format!(
        "window.__BH_SYNC_TABS__ && window.__BH_SYNC_TABS__(\"{}\", {loaded_json});",
        active.id()
    )
}

/// Apple HIG / Liquid Glass inspired top Tab Bar HTML for instant multi-platform switching
/// with concurrent background keep-alive auto-delivery.
pub const TAB_BAR_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; user-select: none; -webkit-user-select: none; }
  html, body {
    width: 100%; height: 44px; overflow: hidden;
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", "Microsoft YaHei", sans-serif;
    background: linear-gradient(180deg, #f8f9fb 0%, #f1f3f6 100%);
    color: #1d1d1f;
  }
  .bar {
    display: flex; align-items: center; gap: 6px;
    height: 44px; padding: 0 12px;
    border-bottom: 1px solid rgba(0, 0, 0, 0.08);
  }
  .tabs {
    display: flex; align-items: center; gap: 3px;
    padding: 3px; border-radius: 10px;
    background: rgba(0, 0, 0, 0.045);
    overflow-x: auto; scrollbar-width: none; flex: 1; min-width: 0;
  }
  .tabs::-webkit-scrollbar { display: none; }
  .tab {
    position: relative; flex-shrink: 0; white-space: nowrap;
    display: inline-flex; align-items: center; gap: 5px;
    height: 30px; padding: 0 10px; border: none; border-radius: 7px;
    background: transparent; color: #515154;
    font-size: 12px; font-weight: 500; letter-spacing: 0.1px;
    cursor: pointer; transition: all 160ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .tab:hover { color: #1d1d1f; background: rgba(255, 255, 255, 0.55); }
  .tab.active {
    background: #ffffff; color: #1d1d1f; font-weight: 600;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.08), 0 0 0 0.5px rgba(0, 0, 0, 0.06);
  }
  .dot {
    width: 7px; height: 7px; border-radius: 50%;
    background: #c7c7cc; transition: all 180ms ease; flex-shrink: 0;
  }
  .tab.loaded .dot {
    background: var(--accent, #34c759);
    box-shadow: 0 0 0 2px rgba(52, 199, 89, 0.18);
  }
  .tab.active .dot {
    background: var(--accent, #00bebd);
    box-shadow: 0 0 0 2.5px color-mix(in srgb, var(--accent, #00bebd) 24%, transparent);
  }
  .right {
    margin-left: auto; display: flex; align-items: center; gap: 8px;
  }
  .pill {
    display: inline-flex; align-items: center; gap: 5px;
    height: 26px; padding: 0 10px; border-radius: 999px;
    background: rgba(255, 255, 255, 0.78);
    border: 0.5px solid rgba(0, 0, 0, 0.08);
    font-size: 11.5px; color: #515154;
  }
  .pill-dot {
    width: 6px; height: 6px; border-radius: 50%; background: #34c759;
  }
  .icon-btn {
    display: inline-flex; align-items: center; justify-content: center;
    width: 28px; height: 28px; border-radius: 7px; border: 0.5px solid rgba(0, 0, 0, 0.08);
    background: rgba(255, 255, 255, 0.85); color: #3a3a3c;
    font-size: 14px; cursor: pointer; transition: all 150ms ease;
  }
  .icon-btn:hover { background: #ffffff; color: #007aff; border-color: rgba(0, 122, 255, 0.3); }
</style>
</head>
<body>
  <div class="bar">
    <div class="tabs" id="tabs">
      <button class="tab active loaded" data-tab="boss" style="--accent:#00bebd"><span class="dot"></span>BOSS 直聘</button>
      <button class="tab" data-tab="bosschat" style="--accent:#10b981"><span class="dot"></span>💬 BOSS消息</button>
      <button class="tab" data-tab="liepin" style="--accent:#ff6600"><span class="dot"></span>猎聘</button>
      <button class="tab" data-tab="zhaopin" style="--accent:#2563eb"><span class="dot"></span>智联招聘</button>
      <button class="tab" data-tab="maimai" style="--accent:#0284c7"><span class="dot"></span>脉脉</button>
      <button class="tab" data-tab="lagou" style="--accent:#00b38a"><span class="dot"></span>拉勾</button>
      <button class="tab" data-tab="linkedin" style="--accent:#0a66c2"><span class="dot"></span>领英</button>
      <button class="tab" data-tab="remotehub" style="--accent:#7c3aed"><span class="dot"></span>🌐 GitHub/远程</button>
      <button class="tab" data-tab="iguopin" style="--accent:#d93025"><span class="dot"></span>国聘</button>
      <button class="tab" data-tab="yingjiesheng" style="--accent:#65a30d"><span class="dot"></span>应届生</button>
      <button class="tab" data-tab="job51" style="--accent:#f97316"><span class="dot"></span>前程无忧</button>
    </div>
    <div class="right">
      <button class="pill" id="update-pill" style="display:none;cursor:pointer;background:#ecfdf5;color:#15803d;border-color:rgba(21,128,61,0.25);font-weight:600;" title="发现新版本，点击前往 GitHub Releases 下载">⬆ 新版</button>
      <button class="tab" data-tab="aicenter" style="--accent:#8b5cf6"><span class="dot"></span>🤖 AI / 高德</button>
      <button class="tab" data-tab="dashboard" style="--accent:#007aff"><span class="dot"></span>📊 总览与台账</button>
      <div class="pill" title="已打开的平台会在后台保持运行，可同时在多个平台并行投递">
        <span class="pill-dot"></span>
        <span id="alive-text">并行保活: 1 个平台</span>
      </div>
      <button class="icon-btn" id="reload-btn" title="刷新当前标签页">↻</button>
    </div>
  </div>
  <script>
    function post(msg) {
      try { window.ipc && window.ipc.postMessage(JSON.stringify(msg)); } catch (_) {}
    }
    var tabs = document.querySelectorAll('.tab');
    tabs.forEach(function(btn) {
      btn.addEventListener('click', function() {
        post({ action: 'switch', tab: btn.getAttribute('data-tab') });
      });
    });
    document.getElementById('reload-btn').addEventListener('click', function() {
      post({ action: 'reload' });
    });
    var updateUrl = '';
    var updatePill = document.getElementById('update-pill');
    updatePill.addEventListener('click', function() {
      if (updateUrl) post({ action: 'openupdate', url: updateUrl });
    });
    window.__BH_SHOW_UPDATE__ = function(tag, url) {
      updateUrl = url || '';
      updatePill.textContent = '⬆ 新版 ' + tag;
      updatePill.style.display = 'inline-flex';
    };
    window.__BH_SYNC_TABS__ = function(activeId, loadedIds) {
      var loadedSet = new Set(loadedIds || []);
      tabs.forEach(function(btn) {
        var id = btn.getAttribute('data-tab');
        btn.classList.toggle('active', id === activeId);
        btn.classList.toggle('loaded', loadedSet.has(id));
      });
      var count = Array.from(loadedSet).filter(function(id) { return id !== 'dashboard' && id !== 'aicenter'; }).length || 1;
      document.getElementById('alive-text').textContent = '并行保活: ' + count + ' 个平台';
    };
  </script>
</body>
</html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_platform_tab_roundtrip() {
        for tab in PlatformTab::ALL {
            assert_eq!(PlatformTab::from_id(tab.id()), Some(tab));
            assert!(!tab.home_url().is_empty());
        }
        assert_eq!(PlatformTab::from_id("unknown"), None);
    }

    #[test]
    fn test_format_tab_sync_js() {
        let js = format_tab_sync_js(
            PlatformTab::Liepin,
            &[PlatformTab::Boss, PlatformTab::Liepin],
        );
        assert!(js.contains("\"liepin\""));
        assert!(js.contains("[\"boss\",\"liepin\"]"));
    }
}
