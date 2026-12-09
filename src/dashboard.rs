use serde::Deserialize;

use crate::app_settings::{AppSettings, DashboardSnapshot};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum DashboardIpcMessage {
    Refresh,
    SaveSettings { settings: AppSettings },
    ClearToday,
    SwitchPlatform { tab: String },
    ExportCsv,
}

pub fn format_dashboard_render_js(snapshot: &DashboardSnapshot) -> String {
    let json = serde_json::to_string(snapshot).unwrap_or_else(|_| "{}".to_string());
    format!("window.__BH_RENDER_DASHBOARD__ && window.__BH_RENDER_DASHBOARD__({json});")
}

/// Apple HIG / Liquid Glass styled unified multi-platform dashboard & visual settings page.
pub const DASHBOARD_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Display", "Segoe UI", "Microsoft YaHei", sans-serif;
    background: #f5f5f7; color: #1d1d1f;
    padding: 24px 28px 40px; line-height: 1.5;
  }
  .wrap { max-width: 1120px; margin: 0 auto; display: flex; flex-direction: column; gap: 20px; }
  .header { display: flex; align-items: flex-end; justify-content: space-between; }
  .title { font-size: 26px; font-weight: 700; letter-spacing: -0.3px; }
  .subtitle { font-size: 13px; color: #6e6e73; margin-top: 2px; }
  .grid-kpi { display: grid; grid-template-columns: repeat(4, 1fr); gap: 14px; }
  .card {
    background: rgba(255, 255, 255, 0.9);
    border: 0.5px solid rgba(0, 0, 0, 0.08);
    border-radius: 14px; padding: 18px 20px;
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.03);
  }
  .kpi-label { font-size: 12px; color: #6e6e73; font-weight: 500; }
  .kpi-val { font-size: 28px; font-weight: 700; margin-top: 6px; letter-spacing: -0.5px; }
  .kpi-sub { font-size: 11.5px; color: #86868b; margin-top: 4px; }
  .two-col { display: grid; grid-template-columns: 1.15fr 1fr; gap: 18px; }
  .sec-title { font-size: 15px; font-weight: 600; margin-bottom: 14px; display: flex; align-items: center; justify-content: space-between; }
  .plat-list { display: flex; flex-direction: column; gap: 12px; }
  .plat-row { display: flex; flex-direction: column; gap: 5px; }
  .plat-head { display: flex; justify-content: space-between; font-size: 13px; }
  .plat-name { font-weight: 500; display: inline-flex; align-items: center; gap: 6px; cursor: pointer; }
  .plat-name:hover { color: #007aff; }
  .dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; }
  .bar-bg { height: 7px; border-radius: 999px; background: #e8e8ed; overflow: hidden; }
  .bar-fill { height: 100%; border-radius: 999px; transition: width 260ms ease; }
  .field { display: flex; flex-direction: column; gap: 6px; margin-bottom: 14px; }
  .field-row { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 14px; }
  .label { font-size: 13px; font-weight: 500; color: #1d1d1f; }
  .hint { font-size: 11.5px; color: #86868b; }
  .seg { display: inline-flex; padding: 3px; border-radius: 9px; background: #e8e8ed; gap: 3px; }
  .seg button {
    border: none; background: transparent; padding: 6px 12px; border-radius: 7px;
    font-size: 12.5px; font-weight: 500; color: #515154; cursor: pointer; transition: all 150ms ease;
  }
  .seg button.active {
    background: #ffffff; color: #1d1d1f; font-weight: 600;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.08);
  }
  .switch { position: relative; display: inline-block; width: 42px; height: 24px; }
  .switch input { opacity: 0; width: 0; height: 0; }
  .slider {
    position: absolute; cursor: pointer; inset: 0; border-radius: 999px;
    background: #d1d1d6; transition: 180ms;
  }
  .slider:before {
    position: absolute; content: ""; height: 20px; width: 20px; left: 2px; top: 2px;
    border-radius: 50%; background: #fff; box-shadow: 0 1px 3px rgba(0,0,0,0.2); transition: 180ms;
  }
  input:checked + .slider { background: #34c759; }
  input:checked + .slider:before { transform: translateX(18px); }
  input[type="number"], textarea {
    border: 1px solid #d2d2d7; border-radius: 8px; padding: 8px 10px;
    font-size: 13px; font-family: inherit; outline: none; background: #fff; color: #1d1d1f;
  }
  input[type="number"]:focus, textarea:focus { border-color: #007aff; box-shadow: 0 0 0 3px rgba(0,122,255,0.14); }
  textarea { width: 100%; min-height: 78px; resize: vertical; }
  .btn {
    border: none; border-radius: 8px; padding: 7px 14px; font-size: 13px; font-weight: 500;
    cursor: pointer; transition: all 150ms ease;
  }
  .btn-primary { background: #007aff; color: #fff; }
  .btn-primary:hover { background: #0066d6; }
  .btn-ghost { background: #e8e8ed; color: #1d1d1f; }
  .btn-ghost:hover { background: #dcdce2; }
  .toast { font-size: 12px; color: #16a34a; margin-left: 10px; opacity: 0; transition: opacity 200ms; }
  .toast.show { opacity: 1; }
  table { width: 100%; border-collapse: collapse; font-size: 12.5px; }
  th { text-align: left; color: #6e6e73; font-weight: 500; padding: 8px 10px; border-bottom: 1px solid #e5e5ea; }
  td { padding: 8px 10px; border-bottom: 0.5px solid #f0f0f5; }
  .badge {
    display: inline-block; padding: 2px 8px; border-radius: 999px;
    font-size: 11px; font-weight: 500; background: #f2f2f7; color: #3a3a3c;
  }
  .empty { text-align: center; padding: 24px; color: #86868b; font-size: 13px; }
</style>
</head>
<body>
<div class="wrap">
  <div class="header">
    <div>
      <div class="title">求职总览与全局设置</div>
      <div class="subtitle" id="sub-line">跨 6 大招聘平台统一投递统计、公司去重与实时配置中心 · 全局老板键：Alt + Shift + B</div>
    </div>
    <div style="display:flex;gap:8px;">
      <button class="btn btn-ghost" id="btn-refresh">刷新统计</button>
      <button class="btn btn-ghost" id="btn-clear">清空今日记录</button>
    </div>
  </div>

  <div class="grid-kpi">
    <div class="card">
      <div class="kpi-label">今日全平台投递</div>
      <div class="kpi-val" id="kpi-today">0</div>
      <div class="kpi-sub" id="kpi-date">-</div>
    </div>
    <div class="card">
      <div class="kpi-label">跨平台已去重公司</div>
      <div class="kpi-val" id="kpi-companies">0</div>
      <div class="kpi-sub">自动避开已投递公司</div>
    </div>
    <div class="card">
      <div class="kpi-label">累计投递记录</div>
      <div class="kpi-val" id="kpi-all">0</div>
      <div class="kpi-sub">本地持久化保存</div>
    </div>
    <div class="card">
      <div class="kpi-label">当前系统代理</div>
      <div class="kpi-val" id="kpi-proxy" style="font-size:16px;margin-top:12px;">检测中...</div>
      <div class="kpi-sub" id="kpi-proxy-sub">-</div>
    </div>
  </div>

  <div class="two-col">
    <div class="card">
      <div class="sec-title">
        <span>各平台今日投递进度</span>
        <span class="hint" id="limit-hint">单平台上限 80</span>
      </div>
      <div class="plat-list" id="plat-list"></div>
    </div>

    <div class="card">
      <div class="sec-title"><span>可视化全局设置</span></div>

      <div class="field">
        <span class="label">网络代理模式</span>
        <div class="seg" id="proxy-seg">
          <button type="button" data-mode="split">分流（推荐）</button>
          <button type="button" data-mode="direct">全部纯直连</button>
          <button type="button" data-mode="system_proxy">跟随系统代理</button>
        </div>
        <span class="hint">后台 AI 请求即时生效；WebView 网页层切换后重启程序生效。</span>
      </div>

      <div class="field-row">
        <div>
          <div class="label">挂机防系统休眠</div>
          <div class="hint">长时间自动投递时防止电脑睡眠断网</div>
        </div>
        <label class="switch">
          <input type="checkbox" id="chk-sleep">
          <span class="slider"></span>
        </label>
      </div>

      <div class="field-row">
        <div>
          <div class="label">单平台每日投递上限</div>
          <div class="hint">达到后 5 平台批量助手自动暂停防风控</div>
        </div>
        <input type="number" id="inp-limit" min="1" max="500" value="80" style="width:90px;">
      </div>

      <div class="field">
        <span class="label">自定义屏蔽公司 / 关键词（实时同步到全部 6 平台）</span>
        <textarea id="txt-blacklist" placeholder="用逗号或换行分隔，例如：&#10;某外包科技, 某驻场人力"></textarea>
      </div>

      <div style="display:flex;align-items:center;">
        <button class="btn btn-primary" id="btn-save">保存并同步到全部平台</button>
        <span class="toast" id="save-toast">已保存并同步 ✓</span>
      </div>
    </div>
  </div>

  <div class="card">
    <div class="sec-title" style="flex-wrap:wrap;gap:10px;">
      <span>全部已投递公司台账 <span class="hint" id="rec-count" style="font-weight:400;margin-left:6px;"></span></span>
      <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
        <input type="text" id="rec-search" placeholder="搜索公司 / 岗位 / 日期..." style="border:1px solid #d2d2d7;border-radius:8px;padding:5px 10px;font-size:12.5px;width:190px;outline:none;">
        <select id="rec-plat" style="border:1px solid #d2d2d7;border-radius:8px;padding:5px 8px;font-size:12.5px;background:#fff;outline:none;">
          <option value="">全部平台</option>
          <option value="BOSS 直聘">BOSS 直聘</option>
          <option value="猎聘">猎聘</option>
          <option value="智联招聘">智联招聘</option>
          <option value="国聘">国聘</option>
          <option value="应届生求职网">应届生求职网</option>
          <option value="前程无忧 51Job">前程无忧 51Job</option>
        </select>
        <label style="display:inline-flex;align-items:center;gap:4px;font-size:12.5px;cursor:pointer;color:#515154;">
          <input type="checkbox" id="rec-dedup"> 按公司去重
        </label>
        <button class="btn btn-ghost" id="btn-copy-comp" style="padding:5px 10px;font-size:12px;">📋 复制公司名</button>
        <button class="btn btn-primary" id="btn-export-csv" style="padding:5px 12px;font-size:12px;">📥 导出 Excel (CSV)</button>
      </div>
    </div>
    <div style="max-height:360px;overflow-y:auto;">
      <table>
        <thead><tr><th>时间</th><th>平台</th><th>公司名称</th><th>投递岗位</th></tr></thead>
        <tbody id="rec-body"></tbody>
      </table>
    </div>
  </div>
</div>
<script>
  var PLATFORMS = [
    { id: 'boss', name: 'BOSS 直聘', color: '#00bebd' },
    { id: 'liepin', name: '猎聘', color: '#ff6600' },
    { id: 'iguopin', name: '国聘', color: '#d93025' },
    { id: 'yingjiesheng', name: '应届生求职网', color: '#65a30d' },
    { id: 'zhaopin', name: '智联招聘', color: '#2563eb' },
    { id: 'job51', name: '前程无忧 51Job', color: '#f97316' }
  ];
  var currentProxyMode = 'split';

  function post(msg) {
    try { window.ipc && window.ipc.postMessage(JSON.stringify(msg)); } catch (_) {}
  }

  document.querySelectorAll('#proxy-seg button').forEach(function(btn) {
    btn.addEventListener('click', function() {
      currentProxyMode = btn.getAttribute('data-mode');
      syncSeg();
    });
  });

  function syncSeg() {
    document.querySelectorAll('#proxy-seg button').forEach(function(btn) {
      btn.classList.toggle('active', btn.getAttribute('data-mode') === currentProxyMode);
    });
  }

  document.getElementById('btn-refresh').onclick = function() { post({ action: 'refresh' }); };
  document.getElementById('btn-clear').onclick = function() { post({ action: 'clear_today' }); };
  document.getElementById('btn-save').onclick = function() {
    var rawList = document.getElementById('txt-blacklist').value || '';
    var list = rawList.split(/[,，\n\r]+/).map(function(s) { return s.trim(); }).filter(Boolean);
    var limit = parseInt(document.getElementById('inp-limit').value, 10) || 80;
    post({
      action: 'save_settings',
      settings: {
        proxyMode: currentProxyMode,
        preventSleep: document.getElementById('chk-sleep').checked,
        dailyLimitPerPlatform: Math.max(1, Math.min(500, limit)),
        customBlacklist: list
      }
    });
    var toast = document.getElementById('save-toast');
    toast.classList.add('show');
    setTimeout(function() { toast.classList.remove('show'); }, 2000);
  };

  function esc(s) {
    return String(s || '').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;');
  }

  window.__BH_RENDER_DASHBOARD__ = function(snap) {
    if (!snap) return;
    document.getElementById('kpi-today').textContent = snap.todayTotal || 0;
    document.getElementById('kpi-date').textContent = '统计日期：' + (snap.todayDate || '-');
    document.getElementById('kpi-companies').textContent = (snap.appliedCompanies || []).length;
    document.getElementById('kpi-all').textContent = snap.allTimeTotal || 0;
    document.getElementById('kpi-proxy').textContent = snap.detectedProxy || '未开启代理';
    var modeMap = { split: '分流：网页直连 + AI 走代理', direct: '全部纯直连', system_proxy: '全部跟随系统代理' };
    var st = snap.settings || {};
    currentProxyMode = st.proxyMode || 'split';
    syncSeg();
    document.getElementById('kpi-proxy-sub').textContent = modeMap[currentProxyMode] || '';
    document.getElementById('chk-sleep').checked = !!st.preventSleep;
    var limit = st.dailyLimitPerPlatform || 80;
    document.getElementById('inp-limit').value = limit;
    document.getElementById('limit-hint').textContent = '单平台上限 ' + limit;
    document.getElementById('txt-blacklist').value = (st.customBlacklist || []).join(', ');

    var byPlat = snap.todayByPlatform || {};
    var platHtml = PLATFORMS.map(function(p) {
      var count = byPlat[p.name] || 0;
      var pct = Math.min(100, Math.round((count / limit) * 100));
      return '<div class="plat-row">' +
        '<div class="plat-head">' +
          '<span class="plat-name" data-tab="' + p.id + '"><span class="dot" style="background:' + p.color + '"></span>' + p.name + '</span>' +
          '<span><b>' + count + '</b> / ' + limit + '</span>' +
        '</div>' +
        '<div class="bar-bg"><div class="bar-fill" style="width:' + pct + '%;background:' + p.color + '"></div></div>' +
      '</div>';
    }).join('');
    var platListEl = document.getElementById('plat-list');
    platListEl.innerHTML = platHtml;
    platListEl.querySelectorAll('.plat-name').forEach(function(el) {
      el.onclick = function() { post({ action: 'switch_platform', tab: el.getAttribute('data-tab') }); };
    });

    var recs = snap.recentRecords || [];
    window.__BH_ALL_RECS__ = recs;
    renderRecordsTable();
  };

  function renderRecordsTable() {
    var recs = window.__BH_ALL_RECS__ || [];
    var q = (document.getElementById('rec-search').value || '').trim().toLowerCase();
    var plat = document.getElementById('rec-plat').value || '';
    var dedup = document.getElementById('rec-dedup').checked;

    var filtered = recs.filter(function(r) {
      if (plat && r.platform !== plat) return false;
      if (q) {
        var hay = ((r.company || '') + ' ' + (r.jobTitle || '') + ' ' + (r.platform || '') + ' ' + (r.date || '')).toLowerCase();
        if (hay.indexOf(q) === -1) return false;
      }
      return true;
    });

    if (dedup) {
      var seen = new Map();
      var uniq = [];
      filtered.forEach(function(r) {
        var key = String(r.company || '-').replace(/股份有限公司|有限责任公司|有限公司|[()（）\s]/g, '').toLowerCase();
        if (!seen.has(key)) {
          var copy = Object.assign({}, r, { _cnt: 1 });
          seen.set(key, copy);
          uniq.push(copy);
        } else {
          seen.get(key)._cnt++;
        }
      });
      filtered = uniq;
    }

    document.getElementById('rec-count').textContent = '（共 ' + filtered.length + ' 条）';
    var tbody = document.getElementById('rec-body');
    if (!filtered.length) {
      tbody.innerHTML = '<tr><td colspan="4" class="empty">暂无匹配的投递记录</td></tr>';
      return;
    }
    tbody.innerHTML = filtered.map(function(r) {
      var dt = r.timestampMs ? new Date(r.timestampMs).toLocaleTimeString('zh-CN', { hour12: false }) : '';
      var compCell = esc(r.company || '-') + (r._cnt && r._cnt > 1 ? ' <span class="badge">投递 ' + r._cnt + ' 次</span>' : '');
      return '<tr><td>' + esc(r.date + ' ' + dt) + '</td><td><span class="badge">' + esc(r.platform) + '</span></td><td>' + compCell + '</td><td>' + esc(r.jobTitle || '-') + '</td></tr>';
    }).join('');
  }

  document.getElementById('rec-search').addEventListener('input', renderRecordsTable);
  document.getElementById('rec-plat').addEventListener('change', renderRecordsTable);
  document.getElementById('rec-dedup').addEventListener('change', renderRecordsTable);
  document.getElementById('btn-export-csv').onclick = function() { post({ action: 'export_csv' }); };
  document.getElementById('btn-copy-comp').onclick = function() {
    var recs = window.__BH_ALL_RECS__ || [];
    var names = Array.from(new Set(recs.map(function(r) { return (r.company || '').trim(); }).filter(Boolean)));
    if (!names.length) return;
    try {
      navigator.clipboard.writeText(names.join('\n'));
      var btn = document.getElementById('btn-copy-comp');
      btn.textContent = '已复制 ' + names.length + ' 家 ✓';
      setTimeout(function() { btn.textContent = '📋 复制公司名'; }, 2000);
    } catch (_) {}
  };

  post({ action: 'refresh' });
</script>
</body>
</html>"#;
