use crate::app_settings::ProxyMode;

/// Default WebView2 flags passed by `wry` plus memory-footprint controls matching Electron's
/// `main.cjs` (`BackForwardCache,SpareRendererForSitePerProcess` disabled).
const WRY_DEFAULT_BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,BackForwardCache,SpareRendererForSitePerProcess --process-per-site --renderer-process-limit=2 --js-flags=--max-old-space-size=384";

/// Parsed system proxy configuration used for split-routing:
/// - Boss直聘 domains (`zhipin.com`, `bosszhipin.com`, `zhipin.cn`) always connect directly.
/// - AI model APIs & AI console windows follow the system proxy when enabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemProxyConfig {
    /// Raw proxy server string in Chromium / Windows `ProxyServer` syntax,
    /// e.g. `127.0.0.1:7890` or `http=127.0.0.1:7890;https=127.0.0.1:7890`.
    pub raw_server: String,
    pub http_proxy: Option<String>,
    pub https_proxy: Option<String>,
    pub all_proxy: Option<String>,
}

fn ensure_proxy_scheme(addr: &str, default_scheme: &str) -> Option<String> {
    let trimmed = addr.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains("://") {
        Some(trimmed.to_string())
    } else {
        Some(format!("{default_scheme}://{trimmed}"))
    }
}

/// Parses a Windows `ProxyServer` string (or env proxy URL) into structured proxy URLs.
pub fn parse_proxy_server(raw: &str) -> Option<SystemProxyConfig> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.contains('=') {
        let mut http_proxy = None;
        let mut https_proxy = None;
        let mut all_proxy = None;

        for part in trimmed.split(';') {
            let part = part.trim();
            let Some((scheme, value)) = part.split_once('=') else {
                continue;
            };
            let scheme_lower = scheme.trim().to_ascii_lowercase();
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            match scheme_lower.as_str() {
                "http" => http_proxy = ensure_proxy_scheme(value, "http"),
                "https" => https_proxy = ensure_proxy_scheme(value, "http"),
                "socks" | "socks5" => all_proxy = ensure_proxy_scheme(value, "socks5"),
                "socks4" => all_proxy = ensure_proxy_scheme(value, "socks4"),
                _ => {}
            }
        }

        if http_proxy.is_none() && https_proxy.is_none() && all_proxy.is_none() {
            return None;
        }

        Some(SystemProxyConfig {
            raw_server: trimmed.to_string(),
            http_proxy,
            https_proxy,
            all_proxy,
        })
    } else {
        let normalized = ensure_proxy_scheme(trimmed, "http")?;
        Some(SystemProxyConfig {
            raw_server: trimmed.to_string(),
            http_proxy: None,
            https_proxy: None,
            all_proxy: Some(normalized),
        })
    }
}

/// Detects proxy settings from standard environment variables (`HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`).
pub fn detect_env_proxy() -> Option<SystemProxyConfig> {
    let get_env = |names: &[&str]| -> Option<String> {
        names
            .iter()
            .find_map(|k| std::env::var(k).ok())
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };

    let all_raw = get_env(&["ALL_PROXY", "all_proxy"]);
    let https_raw = get_env(&["HTTPS_PROXY", "https_proxy"]);
    let http_raw = get_env(&["HTTP_PROXY", "http_proxy"]);

    if let Some(all) = all_raw {
        return parse_proxy_server(&all);
    }

    match (http_raw, https_raw) {
        (Some(http), Some(https)) => {
            if http == https {
                parse_proxy_server(&http)
            } else {
                let combined = format!("http={http};https={https}");
                parse_proxy_server(&combined)
            }
        }
        (None, Some(https)) => parse_proxy_server(&https),
        (Some(http), None) => parse_proxy_server(&http),
        (None, None) => None,
    }
}

/// Reads the current Windows user's Internet Settings system proxy from the registry
/// (`HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`).
#[cfg(windows)]
pub fn detect_windows_registry_proxy() -> Option<SystemProxyConfig> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        REG_DWORD, REG_SZ,
    };

    unsafe {
        let subkey: Vec<u16> =
            "Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings\0"
                .encode_utf16()
                .collect();
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            return None;
        }

        // Check ProxyEnable (REG_DWORD)
        let enable_name: Vec<u16> = "ProxyEnable\0".encode_utf16().collect();
        let mut value_type: u32 = 0;
        let mut enable_val: u32 = 0;
        let mut enable_size: u32 = std::mem::size_of::<u32>() as u32;
        let enable_status = RegQueryValueExW(
            hkey,
            enable_name.as_ptr(),
            std::ptr::null_mut(),
            &mut value_type,
            (&mut enable_val as *mut u32).cast::<u8>(),
            &mut enable_size,
        );

        if enable_status != ERROR_SUCCESS || value_type != REG_DWORD || enable_val == 0 {
            RegCloseKey(hkey);
            return None;
        }

        // Query ProxyServer (REG_SZ)
        let server_name: Vec<u16> = "ProxyServer\0".encode_utf16().collect();
        let mut server_type: u32 = 0;
        let mut buf_bytes: u32 = 0;
        let size_status = RegQueryValueExW(
            hkey,
            server_name.as_ptr(),
            std::ptr::null_mut(),
            &mut server_type,
            std::ptr::null_mut(),
            &mut buf_bytes,
        );

        if size_status != ERROR_SUCCESS || server_type != REG_SZ || buf_bytes == 0 {
            RegCloseKey(hkey);
            return None;
        }

        let wide_len = (buf_bytes as usize / 2).saturating_add(1);
        let mut wide_buf = vec![0u16; wide_len];
        let read_status = RegQueryValueExW(
            hkey,
            server_name.as_ptr(),
            std::ptr::null_mut(),
            &mut server_type,
            wide_buf.as_mut_ptr().cast::<u8>(),
            &mut buf_bytes,
        );
        RegCloseKey(hkey);

        if read_status != ERROR_SUCCESS {
            return None;
        }

        let nul_pos = wide_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(wide_buf.len());
        let server_str = String::from_utf16_lossy(&wide_buf[..nul_pos]);
        parse_proxy_server(&server_str)
    }
}

#[cfg(not(windows))]
pub fn detect_windows_registry_proxy() -> Option<SystemProxyConfig> {
    None
}

/// Detects the active system proxy (Windows Registry first on Windows, then environment variables).
pub fn detect_system_proxy() -> Option<SystemProxyConfig> {
    detect_windows_registry_proxy().or_else(detect_env_proxy)
}

/// Builds WebView2 additional browser arguments for the BossHelper main window.
/// Always passes `--no-proxy-server` in Split/Direct mode, or omits it in SystemProxy mode.
pub fn build_webview_browser_args_for_mode(
    mode: ProxyMode,
    _system_proxy: Option<&SystemProxyConfig>,
) -> String {
    let common_bg = "--disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows";
    match mode {
        ProxyMode::Split | ProxyMode::Direct => {
            format!("{WRY_DEFAULT_BROWSER_ARGS} --no-proxy-server {common_bg}")
        }
        ProxyMode::SystemProxy => {
            format!("{WRY_DEFAULT_BROWSER_ARGS} {common_bg}")
        }
    }
}

pub fn build_boss_webview_browser_args(system_proxy: Option<&SystemProxyConfig>) -> String {
    build_webview_browser_args_for_mode(ProxyMode::Split, system_proxy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_single_host_port_proxy() {
        let cfg = parse_proxy_server("127.0.0.1:7890").expect("should parse");
        assert_eq!(cfg.raw_server, "127.0.0.1:7890");
        assert_eq!(cfg.all_proxy.as_deref(), Some("http://127.0.0.1:7890"));
        assert!(cfg.http_proxy.is_none());
        assert!(cfg.https_proxy.is_none());
    }

    #[test]
    fn test_parse_scheme_prefixed_proxy() {
        let cfg = parse_proxy_server("http://127.0.0.1:10809").expect("should parse");
        assert_eq!(cfg.all_proxy.as_deref(), Some("http://127.0.0.1:10809"));
    }

    #[test]
    fn test_parse_per_protocol_windows_proxy_server() {
        let cfg = parse_proxy_server("http=127.0.0.1:7890;https=127.0.0.1:7891")
            .expect("should parse");
        assert_eq!(cfg.http_proxy.as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(cfg.https_proxy.as_deref(), Some("http://127.0.0.1:7891"));
        assert!(cfg.all_proxy.is_none());
    }

    #[test]
    fn test_build_boss_webview_browser_args_always_direct() {
        let direct_args = build_boss_webview_browser_args(None);
        assert!(direct_args.contains("--no-proxy-server"));
        assert!(direct_args.contains("msSmartScreenProtection"));

        let cfg = parse_proxy_server("127.0.0.1:7890").unwrap();
        let with_proxy_args = build_boss_webview_browser_args(Some(&cfg));
        assert!(with_proxy_args.contains("--no-proxy-server"));
        assert!(!with_proxy_args.contains("--proxy-server"));
    }
}
