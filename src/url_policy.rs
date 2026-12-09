use url::Url;

pub const START_URL: &str = "https://www.zhipin.com/web/geek/job-recommend";
pub const JOBS_URL: &str = "https://www.zhipin.com/web/geek/jobs";
pub const CHAT_URL: &str = "https://www.zhipin.com/web/geek/chat";
pub const RESUME_URL: &str = "https://www.zhipin.com/web/geek/resume";
pub const LIEPIN_URL: &str = "https://www.liepin.com/";
pub const IGUOPIN_URL: &str = "https://www.iguopin.com/";
pub const YINGJIESHENG_URL: &str = "https://www.yingjiesheng.com/";
pub const ZHAOPIN_URL: &str = "https://www.zhaopin.com/";
pub const JOB51_URL: &str = "https://www.51job.com/";
pub const MAIMAI_URL: &str = "https://maimai.cn/web/search_center?type=job";
pub const LAGOU_URL: &str = "https://www.lagou.com/wn/zhaopin";
pub const LINKEDIN_URL: &str = "https://www.linkedin.com/jobs/";
pub const PARTITION: &str = "persist-boss-helper";
pub const AI_PARTITION: &str = "persist-boss-helper-ai";

const BOSS_LOGIN_OAUTH_DOMAINS: &[&str] = &["open.weixin.qq.com", "graph.qq.com"];

const SUPPORTED_JOB_PLATFORM_DOMAINS: &[&str] = &[
    "zhipin.com",
    "liepin.com",
    "iguopin.com",
    "yingjiesheng.com",
    "zhaopin.com",
    "51job.com",
    "maimai.cn",
    "lagou.com",
    "linkedin.com",
];

const TRUSTED_AI_DOMAINS: &[&str] = &[
    "volcengine.com",
    "deepseek.com",
    "xiaomimimo.com",
    "xiaomi.com",
    "amap.com",
];

const BOSS_DIRECT_DOMAINS: &[&str] = &[
    "zhipin.com",
    "bosszhipin.com",
    "zhipin.cn",
    "liepin.com",
    "lietou-static.com",
    "iguopin.com",
    "yingjiesheng.com",
    "zhaopin.com",
    "zhaopin.cn",
    "51job.com",
    "51jobcdn.com",
    "maimai.cn",
    "lagou.com",
];

pub const BOSS_PROXY_BYPASS_LIST: &str =
    "*.zhipin.com;zhipin.com;*.bosszhipin.com;bosszhipin.com;*.zhipin.cn;zhipin.cn;<local>";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowOpenDisposition {
    /// Load inside the existing BossHelper main window
    LoadInMainWindow(String),
    /// Open in a dedicated Boss detail preview window (avoids interrupting auto-delivery)
    OpenInDetailWindow(String),
    /// Open or focus the dedicated AI Console window and load this URL
    OpenInAiConsole(String),
    /// Delegate to the user's default system browser
    OpenExternal(String),
}

fn domain_matches(host: &str, domain: &str) -> bool {
    let host_lower = host.to_ascii_lowercase();
    if host_lower == domain {
        return true;
    }
    if host_lower.len() > domain.len() && host_lower.ends_with(domain) {
        let prefix_end = host_lower.len() - domain.len();
        return host_lower.as_bytes()[prefix_end - 1] == b'.';
    }
    false
}

/// Checks if a URL belongs to Boss直聘 over HTTPS (`zhipin.com` or `*.zhipin.com`).
/// Mirrors `isBossUrl(rawUrl)` from `main.cjs`.
pub fn is_boss_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    domain_matches(host, "zhipin.com")
}

/// Checks if a URL belongs to a third-party OAuth login provider (e.g. WeChat QR login)
/// that must stay inside the main window to complete login callback back to Boss直聘.
pub fn is_boss_login_oauth_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    BOSS_LOGIN_OAUTH_DOMAINS
        .iter()
        .any(|domain| domain_matches(host, domain))
}

/// Checks if a URL belongs to Boss直聘 web/CDN domains that must always bypass proxy ports
/// and connect directly (`zhipin.com`, `bosszhipin.com`, `zhipin.cn`).
pub fn is_boss_direct_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https" | "ws" | "wss") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    BOSS_DIRECT_DOMAINS
        .iter()
        .any(|domain| domain_matches(host, domain))
}

/// Checks if a URL belongs to a trusted AI/map platform console over HTTPS.
/// Mirrors `isTrustedAiConsoleUrl(rawUrl)` from `main.cjs`.
pub fn is_trusted_ai_console_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    TRUSTED_AI_DOMAINS
        .iter()
        .any(|domain| domain_matches(host, domain))
}

/// Checks if a URL belongs to any of the 6 supported recruitment platforms over HTTP/HTTPS.
pub fn is_supported_job_platform_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    SUPPORTED_JOB_PLATFORM_DOMAINS
        .iter()
        .any(|domain| domain_matches(host, domain))
}

/// Checks if a recruitment platform URL should open in a separate detail preview window rather than
/// replacing the main list/auto-delivery page (e.g. job detail, company page, greet settings).
pub fn is_boss_detail_popup_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let path = parsed.path().to_ascii_lowercase();

    if is_boss_url(raw_url) {
        return path.starts_with("/job_detail/")
            || path.starts_with("/gongsi/")
            || path.starts_with("/web/geek/notify-set");
    }
    if domain_matches(host, "liepin.com") {
        return path.starts_with("/job/") || path.starts_with("/a/") || path.starts_with("/company/");
    }
    if domain_matches(host, "zhaopin.com") {
        return path.contains("jobdetail") || path.ends_with(".htm");
    }
    if domain_matches(host, "51job.com") {
        return path.contains("/job/") || path.ends_with(".html");
    }
    if domain_matches(host, "iguopin.com") {
        return path.contains("/job/detail") || path.contains("/company/");
    }
    if domain_matches(host, "yingjiesheng.com") {
        return path.contains("/job-") || path.ends_with(".html");
    }
    false
}

/// Decides how a popup / `window.open` request from the main window should be handled.
/// Keeps detail popups in a separate preview window so active auto-delivery workflows are never disrupted.
pub fn classify_main_window_open(raw_url: &str) -> WindowOpenDisposition {
    if is_boss_detail_popup_url(raw_url) {
        WindowOpenDisposition::OpenInDetailWindow(raw_url.to_string())
    } else if is_supported_job_platform_url(raw_url) {
        WindowOpenDisposition::LoadInMainWindow(raw_url.to_string())
    } else if is_trusted_ai_console_url(raw_url) {
        WindowOpenDisposition::OpenInAiConsole(raw_url.to_string())
    } else {
        WindowOpenDisposition::OpenExternal(raw_url.to_string())
    }
}

/// Decides how a popup / `window.open` request from the AI console window should be handled.
/// Mirrors `aiConsoleWindow.webContents.setWindowOpenHandler` in `main.cjs`.
pub fn classify_ai_window_open(raw_url: &str) -> WindowOpenDisposition {
    if is_trusted_ai_console_url(raw_url) {
        WindowOpenDisposition::OpenInAiConsole(raw_url.to_string())
    } else {
        WindowOpenDisposition::OpenExternal(raw_url.to_string())
    }
}

/// Removes ` Electron/<version>` from a User-Agent string so login providers do not
/// reject embedded WebView sessions based on UA tokens.
/// Mirrors `ses.getUserAgent().replace(/\sElectron\/[^\s]+/, '')` in `main.cjs`.
pub fn sanitize_user_agent(user_agent: &str) -> String {
    let mut result = String::with_capacity(user_agent.len());
    let mut first = true;
    for token in user_agent.split_whitespace() {
        if token.starts_with("Electron/") {
            continue;
        }
        if !first {
            result.push(' ');
        }
        result.push_str(token);
        first = false;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_boss_url() {
        assert!(is_boss_url("https://www.zhipin.com/web/geek/job-recommend"));
        assert!(is_boss_url("https://zhipin.com/"));
        assert!(is_boss_url("https://login.zhipin.com/"));
        assert!(!is_boss_url("http://www.zhipin.com/"));
        assert!(!is_boss_url("https://fakezhipin.com/"));
        assert!(!is_boss_url("https://zhipin.com.evil.com/"));
        assert!(!is_boss_url("not a url"));
    }

    #[test]
    fn test_is_boss_login_oauth_url() {
        assert!(is_boss_login_oauth_url("https://open.weixin.qq.com/connect/qrconnect?appid=123"));
        assert!(!is_boss_login_oauth_url("http://open.weixin.qq.com/connect/qrconnect"));
        assert!(!is_boss_login_oauth_url("https://weixin.qq.com/"));
    }

    #[test]
    fn test_is_boss_direct_url() {
        assert!(is_boss_direct_url("https://www.zhipin.com/web/geek/job-recommend"));
        assert!(is_boss_direct_url("https://img.bosszhipin.com/beijin/mcs/banner/test.jpg"));
        assert!(is_boss_direct_url("wss://ws.zhipin.com/chatws"));
        assert!(is_boss_direct_url("https://zhipin.cn/"));
        assert!(!is_boss_direct_url("https://api.openai.com/v1/chat/completions"));
        assert!(!is_boss_direct_url("https://api.deepseek.com/chat/completions"));
        assert!(!is_boss_direct_url("https://fakezhipin.com/"));
    }

    #[test]
    fn test_is_trusted_ai_console_url() {
        assert!(is_trusted_ai_console_url("https://console.volcengine.com/ark"));
        assert!(is_trusted_ai_console_url("https://platform.deepseek.com/api_keys"));
        assert!(is_trusted_ai_console_url("https://xiaomimimo.com/"));
        assert!(is_trusted_ai_console_url("https://account.xiaomi.com/"));
        assert!(is_trusted_ai_console_url("https://lbs.amap.com/"));
        assert!(!is_trusted_ai_console_url("http://platform.deepseek.com/"));
        assert!(!is_trusted_ai_console_url("https://evil-deepseek.com/"));
        assert!(!is_trusted_ai_console_url("https://example.com/"));
    }

    #[test]
    fn test_supported_job_platforms_and_detail_popups() {
        assert!(is_supported_job_platform_url("https://www.liepin.com/"));
        assert!(is_supported_job_platform_url("https://www.iguopin.com/job/list"));
        assert!(is_supported_job_platform_url("https://www.yingjiesheng.com/"));
        assert!(is_supported_job_platform_url("https://sou.zhaopin.com/?jl=530"));
        assert!(is_supported_job_platform_url("https://we.51job.com/pc/search"));
        assert!(!is_supported_job_platform_url("https://example.com/"));

        assert_eq!(
            classify_main_window_open("https://www.liepin.com/job/19654321.shtml"),
            WindowOpenDisposition::OpenInDetailWindow(
                "https://www.liepin.com/job/19654321.shtml".to_string()
            )
        );
        assert_eq!(
            classify_main_window_open("https://jobs.zhaopin.com/CC123456.htm"),
            WindowOpenDisposition::OpenInDetailWindow(
                "https://jobs.zhaopin.com/CC123456.htm".to_string()
            )
        );
    }

    #[test]
    fn test_classify_window_open() {
        assert_eq!(
            classify_main_window_open("https://www.zhipin.com/job_detail/123.html"),
            WindowOpenDisposition::OpenInDetailWindow(
                "https://www.zhipin.com/job_detail/123.html".to_string()
            )
        );
        assert_eq!(
            classify_main_window_open("https://www.zhipin.com/gongsi/abc.html"),
            WindowOpenDisposition::OpenInDetailWindow(
                "https://www.zhipin.com/gongsi/abc.html".to_string()
            )
        );
        assert_eq!(
            classify_main_window_open("https://www.zhipin.com/web/geek/jobs"),
            WindowOpenDisposition::LoadInMainWindow(
                "https://www.zhipin.com/web/geek/jobs".to_string()
            )
        );
        assert_eq!(
            classify_main_window_open("https://platform.deepseek.com/"),
            WindowOpenDisposition::OpenInAiConsole("https://platform.deepseek.com/".to_string())
        );
        assert_eq!(
            classify_main_window_open("https://github.com/Ocyss/boss-helper"),
            WindowOpenDisposition::OpenExternal("https://github.com/Ocyss/boss-helper".to_string())
        );
    }

    #[test]
    fn test_sanitize_user_agent() {
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Electron/35.1.2 Safari/537.36";
        assert_eq!(
            sanitize_user_agent(ua),
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36"
        );
    }
}
