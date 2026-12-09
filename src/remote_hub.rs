use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http_client::BackgroundHttpClient;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteJobItem {
    pub id: String,
    pub source: String,
    pub title: String,
    pub company: String,
    pub salary: String,
    pub location: String,
    pub tags: Vec<String>,
    pub summary: String,
    pub url: String,
    pub date: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RemoteHubIpcMessage {
    Search {
        #[serde(default)]
        query: String,
        #[serde(default)]
        source: String,
    },
    AiAnalyze {
        #[serde(rename = "jobId")]
        job_id: String,
        title: String,
        company: String,
        summary: String,
        mode: String,
    },
    TailorPdf {
        #[serde(rename = "jobId")]
        job_id: String,
        title: String,
        company: String,
        summary: String,
    },
    OpenAndRecord {
        url: String,
        source: String,
        company: String,
        title: String,
        summary: String,
    },
}

fn fetch_json_via_client(client: &BackgroundHttpClient, url: &str) -> Result<Value, String> {
    let http = client.client_for_url(url);
    let resp = http
        .get(url)
        .header("User-Agent", "BossHelper/0.5.2 (Native Rust Job Aggregator)")
        .header("Accept", "application/json")
        .timeout(Duration::from_secs(15))
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.json::<Value>().map_err(|e| e.to_string())
}

fn clean_markdown_summary(raw: &str) -> String {
    let mut lines = Vec::new();
    for line in raw.replace('\r', "").lines() {
        let t = line.trim();
        if t.is_empty()
            || t.starts_with("<!--")
            || t.starts_with("![")
            || t.starts_with("<img")
            || t == "---"
        {
            continue;
        }
        let stripped = t
            .trim_start_matches('#')
            .trim_start_matches('>')
            .trim()
            .replace("**", "")
            .replace("__", "");
        if !stripped.is_empty() {
            lines.push(stripped);
        }
        if lines.len() >= 8 {
            break;
        }
    }
    lines.join("\n").chars().take(600).collect()
}

fn is_noisy_bug_issue(title: &str, labels: &[String]) -> bool {
    let tl = title.to_lowercase();
    let bad_title = [
        "bug", "fix", "error", "feat:", "chore:", "refactor:", "docs:", "报错", "异常", "修复",
        "闪退", "无法", "失败", "不生效", "按钮", "菜单", "接口报错", "样式问题", "优化建议",
    ];
    if bad_title.iter().any(|w| tl.contains(w)) {
        return true;
    }
    let bad_labels = ["bug", "enhancement", "documentation", "invalid", "wontfix", "question"];
    labels
        .iter()
        .any(|l| bad_labels.iter().any(|b| l.to_lowercase().contains(b)))
}

fn parse_github_issue_items(val: &Value, default_tag: &str) -> Vec<RemoteJobItem> {
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let title = item.get("title")?.as_str()?.trim().to_string();
            let html_url = item.get("html_url")?.as_str()?.to_string();
            let repo = item
                .get("repository_url")
                .and_then(Value::as_str)
                .and_then(|s| s.split("/repos/").nth(1))
                .unwrap_or("GitHub");
            let labels: Vec<String> = item
                .get("labels")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|l| l.get("name").and_then(Value::as_str).map(String::from))
                        .take(5)
                        .collect()
                })
                .unwrap_or_default();

            if is_noisy_bug_issue(&title, &labels) {
                return None;
            }

            let body_raw = item.get("body").and_then(Value::as_str).unwrap_or("");
            let summary = clean_markdown_summary(body_raw);
            let date = item
                .get("updated_at")
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .take(10)
                .collect();
            let mut tags = labels;
            if tags.is_empty() {
                tags.push(default_tag.to_string());
            }
            Some(RemoteJobItem {
                id: format!("gh-{}", item.get("id").and_then(Value::as_u64).unwrap_or(0)),
                source: "GitHub 招聘".to_string(),
                title,
                company: repo.to_string(),
                salary: "见贴内说明".to_string(),
                location: "Remote / 开源直招".to_string(),
                tags,
                summary,
                url: html_url,
                date,
            })
        })
        .collect()
}

/// Searches curated GitHub Job-Board repositories + strict title-only hiring posts (no bug tracker noise).
pub fn fetch_github_jobs(client: &BackgroundHttpClient, query: &str) -> Vec<RemoteJobItem> {
    let kw = if query.trim().is_empty() {
        "前端 OR frontend OR react OR vue"
    } else {
        query.trim()
    };

    let mut out = Vec::new();
    let mut seen_urls = std::collections::HashSet::new();

    // 1. 优先搜索精选真人招聘仓库（rebase-network/who-is-hiring、greatghoul/remote-working 等）
    let curated_q = format!(
        "(repo:rebase-network/who-is-hiring OR repo:greatghoul/remote-working OR repo:ruanyf/weekly) ({kw}) is:issue is:open"
    );
    let encoded_curated: String = url::form_urlencoded::byte_serialize(curated_q.as_bytes()).collect();
    let curated_url = format!(
        "https://api.github.com/search/issues?q={encoded_curated}&sort=updated&order=desc&per_page=15"
    );
    if let Ok(val) = fetch_json_via_client(client, &curated_url) {
        for item in parse_github_issue_items(&val, "精选招聘仓") {
            if seen_urls.insert(item.url.clone()) {
                out.push(item);
            }
        }
    }

    // 2. 补充全站标题明确包含“招聘/诚聘/Hiring”的帖子（严格限定 in:title 并排除 bug/修复）
    let title_q = format!(
        "in:title (\"招聘\" OR \"诚聘\" OR \"[Hiring]\" OR \"Who is hiring\") ({kw}) -bug -fix -报错 -修复 is:issue is:open"
    );
    let encoded_title: String = url::form_urlencoded::byte_serialize(title_q.as_bytes()).collect();
    let title_url = format!(
        "https://api.github.com/search/issues?q={encoded_title}&sort=updated&order=desc&per_page=15"
    );
    if let Ok(val) = fetch_json_via_client(client, &title_url) {
        for item in parse_github_issue_items(&val, "标题直招") {
            if seen_urls.insert(item.url.clone()) {
                out.push(item);
            }
        }
    }

    out.truncate(20);
    out
}

/// Fetches global remote tech jobs from RemoteOK public API.
pub fn fetch_remoteok_jobs(client: &BackgroundHttpClient, query: &str) -> Vec<RemoteJobItem> {
    let Ok(val) = fetch_json_via_client(client, "https://remoteok.com/api") else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    let kws: Vec<String> = query
        .split(|c: char| matches!(c, ',' | '，' | ' ' | '/' | '、'))
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    arr.iter()
        .skip(1)
        .filter_map(|item| {
            let title = item.get("position")?.as_str()?.trim().to_string();
            let company = item
                .get("company")
                .and_then(Value::as_str)
                .unwrap_or("RemoteOK")
                .trim()
                .to_string();
            let tags: Vec<String> = item
                .get("tags")
                .and_then(Value::as_array)
                .map(|t| {
                    t.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .take(6)
                        .collect()
                })
                .unwrap_or_default();
            let hay = format!("{} {} {}", title, company, tags.join(" ")).to_lowercase();
            if !kws.is_empty() && !kws.iter().any(|k| hay.contains(k) || (k == "前端" && (hay.contains("frontend") || hay.contains("react") || hay.contains("vue")))) {
                return None;
            }
            let min_s = item.get("salary_min").and_then(Value::as_u64).unwrap_or(0);
            let max_s = item.get("salary_max").and_then(Value::as_u64).unwrap_or(0);
            let salary = if min_s > 0 && max_s > 0 {
                format!("${}k - ${}k / 年", min_s / 1000, max_s / 1000)
            } else {
                "USD 面议".to_string()
            };
            let location = item
                .get("location")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Worldwide Remote")
                .to_string();
            let desc_raw = item.get("description").and_then(Value::as_str).unwrap_or("");
            let summary: String = strip_html_tags(desc_raw).chars().take(700).collect();
            let url = item
                .get("apply_url")
                .or_else(|| item.get("url"))
                .and_then(Value::as_str)
                .unwrap_or("https://remoteok.com")
                .to_string();
            let date = item
                .get("date")
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .take(10)
                .collect();
            Some(RemoteJobItem {
                id: format!("rok-{}", item.get("id").and_then(Value::as_str).unwrap_or("0")),
                source: "RemoteOK".to_string(),
                title,
                company,
                salary,
                location,
                tags,
                summary,
                url,
                date,
            })
        })
        .take(20)
        .collect()
}

/// Fetches latest developer hiring topics from V2EX `jobs` node.
pub fn fetch_v2ex_jobs(client: &BackgroundHttpClient, query: &str) -> Vec<RemoteJobItem> {
    let Ok(val) = fetch_json_via_client(
        client,
        "https://www.v2ex.com/api/topics/show.json?node_name=jobs",
    ) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    let kws: Vec<String> = query
        .split(|c: char| matches!(c, ',' | '，' | ' ' | '/' | '、'))
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    arr.iter()
        .filter_map(|item| {
            let title = item.get("title")?.as_str()?.trim().to_string();
            let content = item.get("content").and_then(Value::as_str).unwrap_or("");
            let hay = format!("{title} {content}").to_lowercase();
            if !kws.is_empty() && !kws.iter().any(|k| hay.contains(k)) {
                return None;
            }
            let author = item
                .get("member")
                .and_then(|m| m.get("username"))
                .and_then(Value::as_str)
                .unwrap_or("V2EX 招聘方");
            let url = item
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("https://www.v2ex.com/go/jobs")
                .to_string();
            let created = item.get("created").and_then(Value::as_i64).unwrap_or(0);
            let date = chrono::DateTime::from_timestamp(created, 0)
                .map(|dt| dt.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            Some(RemoteJobItem {
                id: format!("v2-{}", item.get("id").and_then(Value::as_u64).unwrap_or(0)),
                source: "V2EX 酷工作".to_string(),
                title,
                company: format!("@{author}"),
                salary: "直招/见正文".to_string(),
                location: "国内 / 远程".to_string(),
                tags: vec!["直招".to_string(), "零外包".to_string()],
                summary: content.chars().take(700).collect(),
                url,
                date,
            })
        })
        .take(20)
        .collect()
}

/// Aggregates jobs from GitHub Issues, RemoteOK, and V2EX based on selected source filter.
pub fn search_remote_hub(
    client: &BackgroundHttpClient,
    query: &str,
    source: &str,
) -> Vec<RemoteJobItem> {
    let mut results = Vec::new();
    match source {
        "github" => results.extend(fetch_github_jobs(client, query)),
        "remoteok" => results.extend(fetch_remoteok_jobs(client, query)),
        "v2ex" => results.extend(fetch_v2ex_jobs(client, query)),
        _ => {
            results.extend(fetch_github_jobs(client, query));
            results.extend(fetch_v2ex_jobs(client, query));
            results.extend(fetch_remoteok_jobs(client, query));
        }
    }
    results.sort_by(|a, b| b.date.cmp(&a.date));
    results
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Apple HIG styled native GitHub + RemoteOK + V2EX Remote Jobs Aggregator page.
pub const REMOTE_HUB_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Display", "Segoe UI", "Microsoft YaHei", sans-serif;
    background: #f5f5f7; color: #1d1d1f; padding: 22px 26px 40px; line-height: 1.5;
  }
  .wrap { max-width: 1140px; margin: 0 auto; display: flex; flex-direction: column; gap: 16px; }
  .hdr { display: flex; align-items: flex-end; justify-content: space-between; flex-wrap: wrap; gap: 12px; }
  .title { font-size: 24px; font-weight: 700; letter-spacing: -0.3px; }
  .sub { font-size: 13px; color: #6e6e73; margin-top: 2px; }
  .toolbar {
    display: flex; align-items: center; gap: 10px; flex-wrap: wrap;
    padding: 12px 16px; border-radius: 14px; background: rgba(255,255,255,0.92);
    border: 0.5px solid rgba(0,0,0,0.08); box-shadow: 0 2px 10px rgba(0,0,0,0.03);
  }
  .inp {
    flex: 1; min-width: 220px; border: 1px solid #d2d2d7; border-radius: 9px;
    padding: 8px 12px; font-size: 13px; outline: none; background: #fff;
  }
  .inp:focus { border-color: #7c3aed; box-shadow: 0 0 0 3px rgba(124,58,237,0.12); }
  .seg { display: inline-flex; padding: 3px; border-radius: 9px; background: #e8e8ed; gap: 3px; }
  .seg button {
    border: none; background: transparent; padding: 6px 12px; border-radius: 7px;
    font-size: 12.5px; font-weight: 500; color: #515154; cursor: pointer;
  }
  .seg button.active { background: #fff; color: #1d1d1f; font-weight: 600; box-shadow: 0 1px 3px rgba(0,0,0,0.08); }
  .btn {
    border: none; border-radius: 9px; padding: 8px 14px; font-size: 12.5px; font-weight: 600;
    cursor: pointer; transition: all 150ms ease;
  }
  .btn-primary { background: #7c3aed; color: #fff; }
  .btn-primary:hover { background: #6d28d9; }
  .btn-ghost { background: #f2f2f7; color: #1d1d1f; font-weight: 500; padding: 6px 11px; font-size: 12px; }
  .btn-ghost:hover { background: #e5e5ea; }
  .list { display: grid; grid-template-columns: repeat(auto-fill, minmax(520px, 1fr)); gap: 14px; }
  .card {
    background: rgba(255,255,255,0.94); border: 0.5px solid rgba(0,0,0,0.08);
    border-radius: 14px; padding: 16px 18px; display: flex; flex-direction: column; gap: 10px;
    box-shadow: 0 2px 10px rgba(0,0,0,0.03);
  }
  .card-top { display: flex; align-items: flex-start; justify-content: space-between; gap: 8px; }
  .job-title { font-size: 15px; font-weight: 600; color: #1d1d1f; }
  .src-badge {
    flex-shrink: 0; padding: 2px 9px; border-radius: 999px; font-size: 11px; font-weight: 600;
    background: rgba(124,58,237,0.1); color: #6d28d9;
  }
  .meta { display: flex; flex-wrap: wrap; gap: 10px; font-size: 12px; color: #6e6e73; }
  .tags { display: flex; flex-wrap: wrap; gap: 6px; }
  .tag { padding: 2px 8px; border-radius: 6px; background: #f5f5f7; color: #3a3a3c; font-size: 11.5px; }
  .desc {
    font-size: 12.5px; color: #515154; max-height: 82px; overflow: hidden;
    display: -webkit-box; -webkit-line-clamp: 4; -webkit-box-orient: vertical; white-space: pre-wrap;
  }
  .actions { display: flex; align-items: center; gap: 7px; flex-wrap: wrap; margin-top: auto; padding-top: 6px; border-top: 0.5px solid #f0f0f5; }
  .ai-box {
    margin-top: 6px; padding: 10px 12px; border-radius: 9px; background: #f8fafc;
    border: 1px solid #e5e5ea; font-size: 12px; line-height: 1.6; white-space: pre-wrap; display: none;
  }
  .ai-box.show { display: block; }
  .status { font-size: 12.5px; color: #6e6e73; }
  .empty { text-align: center; padding: 48px; color: #86868b; font-size: 13.5px; }
</style>
</head>
<body>
<div class="wrap">
  <div class="hdr">
    <div>
      <div class="title">🌐 GitHub 招聘 &amp; 全球远程直招聚合</div>
      <div class="sub">实时聚合 GitHub Issues 开源招聘 + V2EX 酷工作直招 + RemoteOK 美元远程岗 · 自动走系统代理 · 支持中/英文 AI 自荐信与定制 PDF</div>
    </div>
    <span class="status" id="status-line">点击「开始搜索」拉取最新岗位</span>
  </div>

  <div class="toolbar">
    <input class="inp" id="q-inp" value="前端" placeholder="输入关键词，如 前端 / React / Vue / Rust / Remote...">
    <div class="seg" id="src-seg">
      <button type="button" data-src="all" class="active">全部来源</button>
      <button type="button" data-src="github">GitHub 招聘</button>
      <button type="button" data-src="v2ex">V2EX 酷工作</button>
      <button type="button" data-src="remoteok">RemoteOK (美元)</button>
    </div>
    <button type="button" class="btn btn-primary" id="btn-search">🔍 搜索最新岗位</button>
  </div>

  <div class="list" id="job-list">
    <div class="empty" style="grid-column:1/-1;">正在加载最新直招与远程岗位...</div>
  </div>
</div>
<script>
  var currentSrc = 'all';
  var jobMap = new Map();
  function post(msg) { try { window.ipc && window.ipc.postMessage(JSON.stringify(msg)); } catch (_) {} }
  function esc(s) { return String(s || '').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;'); }

  document.querySelectorAll('#src-seg button').forEach(function(b) {
    b.onclick = function() {
      currentSrc = b.getAttribute('data-src');
      document.querySelectorAll('#src-seg button').forEach(function(x) { x.classList.toggle('active', x === b); });
      doSearch();
    };
  });

  function doSearch() {
    var q = (document.getElementById('q-inp').value || '').trim();
    document.getElementById('status-line').textContent = '⏳ 正在实时抓取 ' + (currentSrc === 'all' ? 'GitHub / V2EX / RemoteOK' : currentSrc) + '...';
    post({ action: 'search', query: q, source: currentSrc });
  }

  document.getElementById('btn-search').onclick = doSearch;
  document.getElementById('q-inp').addEventListener('keydown', function(e) { if (e.key === 'Enter') doSearch(); });

  window.__BH_RENDER_REMOTE_JOBS__ = function(items) {
    items = Array.isArray(items) ? items : [];
    jobMap.clear();
    document.getElementById('status-line').textContent = '共找到 ' + items.length + ' 个最新直招/远程岗位';
    var box = document.getElementById('job-list');
    if (!items.length) {
      box.innerHTML = '<div class="empty" style="grid-column:1/-1;">暂未搜索到匹配岗位（请检查网络/代理或换个英文/中文关键词如 React / Vue / 前端）</div>';
      return;
    }
    box.innerHTML = items.map(function(j) {
      jobMap.set(j.id, j);
      var tagsHtml = (j.tags || []).map(function(t) { return '<span class="tag">' + esc(t) + '</span>'; }).join('');
      return '<div class="card" id="card-' + esc(j.id) + '">' +
        '<div class="card-top"><div class="job-title">' + esc(j.title) + '</div><span class="src-badge">' + esc(j.source) + '</span></div>' +
        '<div class="meta"><span>🏢 ' + esc(j.company) + '</span><span>💰 ' + esc(j.salary) + '</span><span>📍 ' + esc(j.location) + '</span><span>📅 ' + esc(j.date || '-') + '</span></div>' +
        (tagsHtml ? '<div class="tags">' + tagsHtml + '</div>' : '') +
        '<div class="desc">' + esc(j.summary || '点击下方打开原贴查看完整 JD') + '</div>' +
        '<div class="actions">' +
          '<button class="btn btn-ghost" data-act="score" data-id="' + esc(j.id) + '">🤖 AI 评估</button>' +
          '<button class="btn btn-ghost" data-act="greet" data-id="' + esc(j.id) + '">✉️ 中/英自荐信</button>' +
          '<button class="btn btn-ghost" data-act="pdf" data-id="' + esc(j.id) + '">📄 定制 PDF</button>' +
          '<button class="btn btn-primary" style="margin-left:auto;padding:6px 12px;font-size:12px;" data-act="open" data-id="' + esc(j.id) + '">🔗 打开投递并记录</button>' +
        '</div>' +
        '<div class="ai-box" id="ai-' + esc(j.id) + '"></div>' +
      '</div>';
    }).join('');

    box.querySelectorAll('button[data-act]').forEach(function(btn) {
      btn.onclick = function() {
        var act = btn.getAttribute('data-act');
        var id = btn.getAttribute('data-id');
        var j = jobMap.get(id);
        if (!j) return;
        if (act === 'open') {
          post({ action: 'open_and_record', url: j.url, source: j.source, company: j.company, title: j.title, summary: j.summary });
          btn.textContent = '✓ 已打开并记入台账';
        } else if (act === 'score' || act === 'greet') {
          var aiEl = document.getElementById('ai-' + id);
          aiEl.classList.add('show');
          aiEl.textContent = act === 'score' ? '⏳ AI 正在评估匹配度...' : '⏳ AI 正在生成中/英文自荐信...';
          post({ action: 'ai_analyze', jobId: id, title: j.title, company: j.company, summary: j.summary, mode: act });
        } else if (act === 'pdf') {
          var aiEl2 = document.getElementById('ai-' + id);
          aiEl2.classList.add('show');
          aiEl2.textContent = '⏳ AI 正在按该岗位要求生成定制 A4 PDF 简历...';
          post({ action: 'tailor_pdf', jobId: id, title: j.title, company: j.company, summary: j.summary });
        }
      };
    });
  };

  window.__BH_REMOTE_AI_RESULT__ = function(jobId, ok, text) {
    var el = document.getElementById('ai-' + jobId);
    if (!el) return;
    el.classList.add('show');
    el.textContent = ok ? text : ('❌ ' + text);
  };

  doSearch();
</script>
</body>
</html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_html_tags() {
        assert_eq!(
            strip_html_tags("<p>Senior <b>React</b> &amp; Vue</p>"),
            "Senior React &amp; Vue"
        );
    }
}
