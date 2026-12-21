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
    ExportAuditCsv,
    TestScheduleNow {
        #[serde(rename = "maxPerRun", default)]
        max_per_run: u32,
    },
    AnalyzeRejections,
    OptimizeResume {
        #[serde(rename = "baseResume", default)]
        base_resume: String,
    },
    ExportOptimizedPdf {
        #[serde(rename = "baseResume", default)]
        base_resume: String,
    },
    SyncBossResume,
    ImportLocalResume,
    SaveBaseResume {
        #[serde(default)]
        text: String,
    },
    ExportBackup,
    RestoreBackup,
    OpenDataDir,
    CreateShortcut,
    UpdateStage {
        #[serde(rename = "timestampMs")]
        timestamp_ms: u64,
        stage: String,
    },
    InterviewPrep {
        idx: usize,
        #[serde(default)]
        company: String,
        #[serde(rename = "jobTitle", default)]
        job_title: String,
        #[serde(rename = "jobDesc", default)]
        job_desc: String,
    },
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
  .chip-wrap { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 12px; }
  .skill-chip {
    display: inline-flex; align-items: center; gap: 5px;
    padding: 4px 10px; border-radius: 999px; font-size: 12px; font-weight: 500;
    background: rgba(0, 122, 255, 0.09); color: #005bb5; border: 0.5px solid rgba(0, 122, 255, 0.18);
  }
  .skill-chip b { font-weight: 700; color: #007aff; }
  .ai-out {
    margin-top: 12px; padding: 14px 16px; border-radius: 10px;
    background: #f8fafc; border: 1px solid #e5e5ea; font-size: 12.5px;
    line-height: 1.65; white-space: pre-wrap; max-height: 360px; overflow-y: auto; display: none;
  }
  .ai-out.show { display: block; }
  .jd-box {
    margin-top: 6px; padding: 8px 10px; border-radius: 8px;
    background: #f5f5f7; color: #3a3a3c; font-size: 12px; line-height: 1.55;
    white-space: pre-wrap; display: none;
  }
  .jd-box.open { display: block; }
  .jd-link { color: #007aff; cursor: pointer; font-size: 11.5px; margin-left: 6px; text-decoration: none; }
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
    <div style="display:flex;gap:8px;flex-wrap:wrap;">
      <button class="btn btn-ghost" id="btn-refresh">↻ 刷新统计</button>
      <button class="btn btn-ghost" id="btn-backup-export">💾 导出备份</button>
      <button class="btn btn-ghost" id="btn-backup-restore">♻️ 恢复备份</button>
      <button class="btn btn-ghost" id="btn-open-data">📂 数据目录</button>
      <button class="btn btn-ghost" id="btn-shortcut">🖥️ 桌面快捷方式</button>
      <button class="btn btn-ghost" id="btn-clear">清空今日</button>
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
          <div class="hint">达到后批量助手自动暂停防风控</div>
        </div>
        <input type="number" id="inp-limit" min="1" max="500" value="80" style="width:90px;">
      </div>

      <div class="field-row">
        <div>
          <div class="label">⏰ 定时分批挂机投递（防风控黄金作息）</div>
          <div class="hint">到点自动启动 BOSS 轻投递，投完本轮上限自动收工</div>
        </div>
        <label class="switch">
          <input type="checkbox" id="chk-sched">
          <span class="slider"></span>
        </label>
      </div>
      <div class="field-row" style="margin-top:-6px;">
        <input type="text" id="inp-sched-slots" placeholder="09:40, 14:30" style="flex:1;border:1px solid #d2d2d7;border-radius:8px;padding:6px 10px;font-size:12.5px;outline:none;">
        <span class="hint">每轮最多</span>
        <input type="number" id="inp-sched-max" min="1" max="100" value="20" style="width:72px;">
        <span class="hint">个</span>
        <button class="btn btn-ghost" id="btn-sched-test" style="padding:5px 10px;font-size:12px;">▶ 立即试跑一轮</button>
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

  <div class="card" style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:12px;">
    <div>
      <div style="font-size:15px;font-weight:600;">🤖 AI 模型 · 高德地图通勤 · 主简历优化已升级为独立中心</div>
      <div class="hint" id="jd-stat-hint">已自动记录 0 份岗位招聘要求 (JD) · 点击右侧按钮进入统一配置与 AI 简历优化</div>
    </div>
    <button class="btn btn-primary" onclick="post({action:'switch_platform',tab:'aicenter'})">前往 🤖 AI / 高德中心 →</button>
  </div>
  <div style="display:none;"><div id="req-chips"></div><textarea id="dash-resume"></textarea><button id="btn-sync-boss-resume"></button><button id="btn-import-local-resume"></button><button id="btn-ai-opt"></button><button id="btn-ai-opt-pdf"></button><button id="btn-copy-ai"></button><span id="ai-opt-status"></span><div id="ai-opt-out"></div></div>

  <div class="card">
    <div class="sec-title" style="flex-wrap:wrap;gap:10px;">
      <span>全部已投递公司台账 · 求职漏斗 CRM <span class="hint" id="rec-count" style="font-weight:400;margin-left:6px;"></span></span>
      <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
        <input type="text" id="rec-search" placeholder="搜索公司 / 岗位 / 日期..." style="border:1px solid #d2d2d7;border-radius:8px;padding:5px 10px;font-size:12.5px;width:170px;outline:none;">
        <select id="rec-stage" style="border:1px solid #d2d2d7;border-radius:8px;padding:5px 8px;font-size:12.5px;background:#fff;outline:none;">
          <option value="">全部阶段</option>
          <option value="已投递">已投递</option>
          <option value="HR已回">HR已回</option>
          <option value="约面试">约面试</option>
          <option value="面试中">面试中</option>
          <option value="已拿Offer">已拿Offer</option>
          <option value="已淘汰">已淘汰</option>
        </select>
        <select id="rec-plat" style="border:1px solid #d2d2d7;border-radius:8px;padding:5px 8px;font-size:12.5px;background:#fff;outline:none;">
          <option value="">全部平台</option>
          <option value="BOSS 直聘">BOSS 直聘</option>
          <option value="猎聘">猎聘</option>
          <option value="智联招聘">智联招聘</option>
          <option value="脉脉">脉脉</option>
          <option value="拉勾">拉勾</option>
          <option value="领英 LinkedIn">领英 LinkedIn</option>
          <option value="GitHub 招聘">GitHub 招聘</option>
          <option value="V2EX 酷工作">V2EX 酷工作</option>
          <option value="RemoteOK">RemoteOK</option>
          <option value="国聘">国聘</option>
          <option value="应届生求职网">应届生求职网</option>
          <option value="前程无忧 51Job">前程无忧 51Job</option>
        </select>
        <label style="display:inline-flex;align-items:center;gap:4px;font-size:12.5px;cursor:pointer;color:#515154;">
          <input type="checkbox" id="rec-dedup"> 按公司去重
        </label>
        <button class="btn btn-ghost" id="btn-copy-comp" style="padding:5px 10px;font-size:12px;">📋 复制公司名</button>
        <button class="btn btn-ghost" id="btn-analyze-rej" style="padding:5px 10px;font-size:12px;color:#b45309;background:#fef3c7;">📉 拒绝/无面试原因分析</button>
        <button class="btn btn-ghost" id="btn-export-audit" style="padding:5px 10px;font-size:12px;">📜 导出审计日志</button>
        <button class="btn btn-primary" id="btn-export-csv" style="padding:5px 12px;font-size:12px;">📥 导出 Excel (CSV)</button>
      </div>
    </div>
    <div id="funnel-bar" style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:12px;align-items:center;"></div>
    <div id="rej-box" style="display:none;margin-bottom:12px;padding:12px 14px;border-radius:10px;background:#fffbeb;border:1px solid #fde68a;font-size:12.5px;line-height:1.65;white-space:pre-wrap;color:#1f2937;max-height:320px;overflow-y:auto;"></div>
    <div style="max-height:380px;overflow-y:auto;">
      <table>
        <thead><tr><th>时间</th><th>平台</th><th>公司名称</th><th>薪资</th><th>跟进阶段</th><th>投递岗位</th></tr></thead>
        <tbody id="rec-body"></tbody>
      </table>
    </div>
  </div>
</div>
<script>
  var PLATFORMS = [
    { id: 'boss', name: 'BOSS 直聘', color: '#00bebd' },
    { id: 'liepin', name: '猎聘', color: '#ff6600' },
    { id: 'zhaopin', name: '智联招聘', color: '#2563eb' },
    { id: 'maimai', name: '脉脉', color: '#0284c7' },
    { id: 'lagou', name: '拉勾', color: '#00b38a' },
    { id: 'linkedin', name: '领英 LinkedIn', color: '#0a66c2' },
    { id: 'remotehub', name: 'GitHub 招聘', color: '#7c3aed' },
    { id: 'iguopin', name: '国聘', color: '#d93025' },
    { id: 'yingjiesheng', name: '应届生求职网', color: '#65a30d' },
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
  document.getElementById('btn-backup-export').onclick = function() { post({ action: 'export_backup' }); };
  document.getElementById('btn-backup-restore').onclick = function() { post({ action: 'restore_backup' }); };
  document.getElementById('btn-open-data').onclick = function() { post({ action: 'open_data_dir' }); };
  document.getElementById('btn-shortcut').onclick = function() { post({ action: 'create_shortcut' }); };
  document.getElementById('btn-clear').onclick = function() { post({ action: 'clear_today' }); };
  document.getElementById('btn-sched-test').onclick = function() {
    var schedMax = parseInt(document.getElementById('inp-sched-max').value, 10) || 20;
    post({ action: 'test_schedule_now', maxPerRun: Math.max(1, Math.min(100, schedMax)) });
  };
  document.getElementById('btn-save').onclick = function() {
    var rawList = document.getElementById('txt-blacklist').value || '';
    var list = rawList.split(/[,，\n\r]+/).map(function(s) { return s.trim(); }).filter(Boolean);
    var limit = parseInt(document.getElementById('inp-limit').value, 10) || 80;
    var slotsRaw = (document.getElementById('inp-sched-slots').value || '').replace(/：/g, ':');
    var slots = slotsRaw.split(/[,，\s]+/).map(function(s) { return s.trim(); }).filter(function(s) { return /^\d{1,2}:\d{1,2}$/.test(s); }).map(function(s) {
      var p = s.split(':');
      return (p[0].length === 1 ? '0' + p[0] : p[0]) + ':' + (p[1].length === 1 ? '0' + p[1] : p[1]);
    });
    var schedMax = parseInt(document.getElementById('inp-sched-max').value, 10) || 20;
    post({
      action: 'save_settings',
      settings: {
        proxyMode: currentProxyMode,
        preventSleep: document.getElementById('chk-sleep').checked,
        dailyLimitPerPlatform: Math.max(1, Math.min(500, limit)),
        customBlacklist: list,
        schedule: {
          enabled: document.getElementById('chk-sched').checked,
          slots: slots.length ? slots : ['09:40', '14:30'],
          maxPerRun: Math.max(1, Math.min(100, schedMax))
        }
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
    var sched = st.schedule || {};
    document.getElementById('chk-sched').checked = !!sched.enabled;
    document.getElementById('inp-sched-slots').value = (sched.slots && sched.slots.length ? sched.slots : ['09:40', '14:30']).join(', ');
    document.getElementById('inp-sched-max').value = sched.maxPerRun || 20;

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

    var fc = snap.funnelCounts || {};
    var allN = snap.allTimeTotal || recs.length || 0;
    var repliedN = (fc['HR已回'] || 0) + (fc['约面试'] || 0) + (fc['面试中'] || 0) + (fc['已拿Offer'] || 0);
    var interviewN = (fc['约面试'] || 0) + (fc['面试中'] || 0) + (fc['已拿Offer'] || 0);
    var replyRate = allN > 0 ? Math.round((repliedN / allN) * 100) : 0;
    var stages = [
      { k: '', label: '全部', n: allN, color: '#334155', bg: '#f1f5f9' },
      { k: '已投递', label: '已投递', n: fc['已投递'] || 0, color: '#475569', bg: '#f8fafc' },
      { k: 'HR已回', label: 'HR已回', n: fc['HR已回'] || 0, color: '#0284c7', bg: '#e0f2fe' },
      { k: '约面试', label: '约面试', n: fc['约面试'] || 0, color: '#d97706', bg: '#fef3c7' },
      { k: '面试中', label: '面试中', n: fc['面试中'] || 0, color: '#7c3aed', bg: '#ede9fe' },
      { k: '已拿Offer', label: '已拿Offer', n: fc['已拿Offer'] || 0, color: '#15803d', bg: '#dcfce7' },
      { k: '已淘汰', label: '已淘汰', n: fc['已淘汰'] || 0, color: '#94a3b8', bg: '#f1f5f9' }
    ];
    var fBar = document.getElementById('funnel-bar');
    if (fBar) {
      fBar.innerHTML = stages.map(function(s) {
        return '<button type="button" class="btn" data-fstage="' + s.k + '" style="padding:4px 10px;font-size:12px;background:' + s.bg + ';color:' + s.color + ';border:1px solid rgba(0,0,0,0.06);">' + s.label + ' <b>' + s.n + '</b></button>';
      }).join('') + '<span class="hint" style="margin-left:auto;">回复率 ' + replyRate + '% · 约面/进阶 ' + interviewN + ' 家</span>';
      fBar.querySelectorAll('button[data-fstage]').forEach(function(b) {
        b.onclick = function() {
          var sel = document.getElementById('rec-stage');
          if (sel) sel.value = b.getAttribute('data-fstage') || '';
          renderRecordsTable();
        };
      });
    }

    document.getElementById('jd-stat-hint').textContent = '已自动记录 ' + (snap.jdRecordedCount || 0) + ' 份岗位招聘要求 (JD)';
    var topReqs = snap.topRequirements || [];
    var chipsEl = document.getElementById('req-chips');
    if (!topReqs.length) {
      chipsEl.innerHTML = '<span class="hint">投递岗位后会自动统计各公司高频技能与招聘要求</span>';
    } else {
      chipsEl.innerHTML = topReqs.map(function(s) {
        return '<span class="skill-chip">' + esc(s.keyword) + ' <b>' + s.count + '次</b></span>';
      }).join('');
    }
    var resumeEl = document.getElementById('dash-resume');
    if (resumeEl && !resumeEl.value) {
      resumeEl.value = snap.savedResume || localStorage.getItem('__BH_NATIVE_BASE_RESUME_V1__') || localStorage.getItem('__BH_DASH_RESUME__') || '';
    }
    renderRecordsTable();
  };

  window.__BH_DASH_RESUME_SYNCED__ = function(ok, text, err) {
    var btn = document.getElementById('btn-sync-boss-resume');
    var btnLocal = document.getElementById('btn-import-local-resume');
    var st = document.getElementById('ai-opt-status');
    btn.disabled = false;
    btn.textContent = '🔄 读取 BOSS 简历(在线/附件)';
    btnLocal.disabled = false;
    btnLocal.textContent = '📂 导入本地简历 (PDF/Word)';
    if (ok && text) {
      document.getElementById('dash-resume').value = text;
      localStorage.setItem('__BH_DASH_RESUME__', text);
      localStorage.setItem('__BH_NATIVE_BASE_RESUME_V1__', text);
      st.textContent = '✅ 已成功导入简历（' + text.length + ' 字），可直接点 AI 优化';
    } else if (err !== 'canceled') {
      st.textContent = '❌ ' + (err || '读取失败，可点「导入本地简历」直接选择 PDF/Word 文件');
    } else {
      st.textContent = '';
    }
  };

  document.getElementById('btn-sync-boss-resume').onclick = function() {
    this.disabled = true;
    this.textContent = '⏳ 正在读取...';
    document.getElementById('ai-opt-status').textContent = '正在从 BOSS 直聘读取在线简历 / 附件简历...';
    post({ action: 'sync_boss_resume' });
  };

  document.getElementById('btn-import-local-resume').onclick = function() {
    this.disabled = true;
    this.textContent = '⏳ 解析中...';
    document.getElementById('ai-opt-status').textContent = '请选择本地 PDF / DOCX / TXT 附件简历...';
    post({ action: 'import_local_resume' });
  };

  window.__BH_DASH_AI_RESULT__ = function(ok, text) {
    var btnOpt = document.getElementById('btn-ai-opt');
    var btnPdf = document.getElementById('btn-ai-opt-pdf');
    var btnCopy = document.getElementById('btn-copy-ai');
    var st = document.getElementById('ai-opt-status');
    var out = document.getElementById('ai-opt-out');
    btnOpt.disabled = false;
    btnPdf.disabled = false;
    st.textContent = ok ? '分析完成 ✓' : '执行失败';
    out.classList.add('show');
    out.textContent = ok ? text : ('❌ ' + text);
    btnCopy.style.display = ok ? 'inline-block' : 'none';
  };

  document.getElementById('dash-resume').addEventListener('blur', function() {
    post({ action: 'save_base_resume', text: this.value || '' });
  });
  document.getElementById('dash-resume').addEventListener('input', function() {
    localStorage.setItem('__BH_DASH_RESUME__', this.value || '');
    localStorage.setItem('__BH_NATIVE_BASE_RESUME_V1__', this.value || '');
  });

  document.getElementById('btn-ai-opt').onclick = function() {
    var resume = (document.getElementById('dash-resume').value || '').trim();
    if (resume.length < 20) {
      document.getElementById('ai-opt-status').textContent = '请先粘贴您的原始简历内容（至少 20 字）';
      return;
    }
    this.disabled = true;
    document.getElementById('btn-ai-opt-pdf').disabled = true;
    document.getElementById('ai-opt-status').textContent = '⏳ AI 正在汇总高频招聘要求并诊断简历...';
    post({ action: 'optimize_resume', baseResume: resume });
  };

  document.getElementById('btn-ai-opt-pdf').onclick = function() {
    var resume = (document.getElementById('dash-resume').value || '').trim();
    if (resume.length < 20) {
      document.getElementById('ai-opt-status').textContent = '请先粘贴您的原始简历内容（至少 20 字）';
      return;
    }
    this.disabled = true;
    document.getElementById('btn-ai-opt').disabled = true;
    document.getElementById('ai-opt-status').textContent = '⏳ AI 正在按高频招聘要求生成优化版 A4 PDF...';
    post({ action: 'export_optimized_pdf', baseResume: resume });
  };

  document.getElementById('btn-copy-ai').onclick = function() {
    try {
      navigator.clipboard.writeText(document.getElementById('ai-opt-out').textContent || '');
      this.textContent = '已复制 ✓';
      var self = this;
      setTimeout(function() { self.textContent = '📋 复制优化建议'; }, 1800);
    } catch (_) {}
  };

  function renderRecordsTable() {
    var recs = window.__BH_ALL_RECS__ || [];
    var q = (document.getElementById('rec-search').value || '').trim().toLowerCase();
    var plat = document.getElementById('rec-plat').value || '';
    var stageFilter = (document.getElementById('rec-stage') && document.getElementById('rec-stage').value) || '';
    var dedup = document.getElementById('rec-dedup').checked;

    var filtered = recs.filter(function(r) {
      if (plat && r.platform !== plat) return false;
      var st = r.stage || '已投递';
      if (stageFilter && st !== stageFilter) return false;
      if (q) {
        var hay = ((r.company || '') + ' ' + (r.jobTitle || '') + ' ' + (r.platform || '') + ' ' + (r.date || '') + ' ' + st).toLowerCase();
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
      tbody.innerHTML = '<tr><td colspan="6" class="empty">暂无匹配的投递记录</td></tr>';
      return;
    }
    window.__BH_FILTERED_RECS__ = filtered;
    var stageOpts = ['已投递', 'HR已回', '约面试', '面试中', '已拿Offer', '已淘汰'];
    var stageColors = { '已投递': '#475569', 'HR已回': '#0284c7', '约面试': '#d97706', '面试中': '#7c3aed', '已拿Offer': '#15803d', '已淘汰': '#94a3b8' };
    tbody.innerHTML = filtered.map(function(r, idx) {
      var dt = r.timestampMs ? new Date(r.timestampMs).toLocaleTimeString('zh-CN', { hour12: false }) : '';
      var compCell = esc(r.company || '-') + (r._cnt && r._cnt > 1 ? ' <span class="badge">投递 ' + r._cnt + ' 次</span>' : '');
      var hasJd = r.jobDesc && r.jobDesc.trim().length > 0;
      var hasGreet = r.greeting && r.greeting.trim().length > 0;
      var hasHrReply = r.lastHrReply && r.lastHrReply.trim().length > 0;
      var curStage = r.stage || '已投递';
      var stColor = stageColors[curStage] || '#475569';
      var stageSelect = '<select data-stage-ts="' + (r.timestampMs || 0) + '" style="border:1px solid #d2d2d7;border-radius:6px;padding:2px 6px;font-size:11.5px;font-weight:600;color:' + stColor + ';background:#fff;outline:none;cursor:pointer;">' +
        stageOpts.map(function(o) { return '<option value="' + o + '"' + (o === curStage ? ' selected' : '') + '>' + o + '</option>'; }).join('') +
        '</select>' + (hasHrReply ? '<div style="font-size:11px;color:#64748b;margin-top:3px;max-width:160px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;" title="' + esc(r.lastHrReply) + '">💬 ' + esc(r.lastHrReply) + '</div>' : '');
      var jobCell = esc(r.jobTitle || '-') +
        (hasGreet ? '<a class="jd-link" style="color:#0284c7;" data-greet="' + idx + '">💬 AI招呼语</a>' : '') +
        (hasJd ? '<a class="jd-link" data-jd="' + idx + '">查看要求</a>' : '') +
        '<a class="jd-link" style="color:#7c3aed;" data-prep="' + idx + '">🎯 面试押题</a>' +
        (hasGreet ? '<div class="jd-box" id="greet-box-' + idx + '" style="background:#f0f9ff;border:1px solid #bae6fd;">' + esc(r.greeting) + '<div style="margin-top:6px;"><button class="btn btn-ghost" style="padding:3px 8px;font-size:11.5px;" data-copy-greet="' + idx + '">📋 复制此招呼语</button></div></div>' : '') +
        (hasJd ? '<div class="jd-box" id="jd-box-' + idx + '">' + esc(r.jobDesc) + '</div>' : '') +
        '<div class="jd-box" id="prep-box-' + idx + '" style="background:#f5f3ff;border:1px solid #ddd6fe;"></div>';
      return '<tr><td>' + esc(r.date + ' ' + dt) + '</td><td><span class="badge">' + esc(r.platform) + '</span></td><td>' + compCell + '</td><td style="color:#008f8f;font-weight:500;">' + esc(r.salary || '-') + '</td><td>' + stageSelect + '</td><td>' + jobCell + '</td></tr>';
    }).join('');
    tbody.querySelectorAll('select[data-stage-ts]').forEach(function(sel) {
      sel.onchange = function() {
        var ts = parseInt(sel.getAttribute('data-stage-ts'), 10) || 0;
        var val = sel.value || '已投递';
        sel.style.color = stageColors[val] || '#475569';
        if (ts > 0) post({ action: 'update_stage', timestampMs: ts, stage: val });
      };
    });
    tbody.querySelectorAll('.jd-link[data-greet]').forEach(function(a) {
      a.onclick = function() {
        var box = document.getElementById('greet-box-' + a.getAttribute('data-greet'));
        if (box) {
          box.classList.toggle('open');
          a.textContent = box.classList.contains('open') ? '收起招呼语' : '💬 AI招呼语';
        }
      };
    });
    tbody.querySelectorAll('button[data-copy-greet]').forEach(function(btn) {
      btn.onclick = function() {
        var idx = parseInt(btn.getAttribute('data-copy-greet'), 10);
        var r = (window.__BH_FILTERED_RECS__ || [])[idx];
        if (!r || !r.greeting) return;
        try { navigator.clipboard.writeText(r.greeting); } catch (_) {}
        btn.textContent = '已复制 ✓';
        setTimeout(function() { btn.textContent = '📋 复制此招呼语'; }, 1600);
      };
    });
    tbody.querySelectorAll('.jd-link[data-jd]').forEach(function(a) {
      a.onclick = function() {
        var box = document.getElementById('jd-box-' + a.getAttribute('data-jd'));
        if (box) {
          box.classList.toggle('open');
          a.textContent = box.classList.contains('open') ? '收起要求' : '查看要求';
        }
      };
    });
    tbody.querySelectorAll('.jd-link[data-prep]').forEach(function(a) {
      a.onclick = function() {
        var idx = parseInt(a.getAttribute('data-prep'), 10);
        var r = (window.__BH_FILTERED_RECS__ || [])[idx];
        var box = document.getElementById('prep-box-' + idx);
        if (!r || !box) return;
        box.classList.add('open');
        box.textContent = '⏳ AI 正在结合该公司 JD 与您的主简历生成针对性面试押题...';
        post({ action: 'interview_prep', idx: idx, company: r.company || '', jobTitle: r.jobTitle || '', jobDesc: r.jobDesc || '' });
      };
    });
  }

  window.__BH_DASH_INTERVIEW_PREP__ = function(idx, ok, text) {
    var box = document.getElementById('prep-box-' + idx);
    if (!box) return;
    box.classList.add('open');
    box.textContent = ok ? text : ('❌ ' + text);
  };

  document.getElementById('rec-search').addEventListener('input', renderRecordsTable);
  document.getElementById('rec-plat').addEventListener('change', renderRecordsTable);
  document.getElementById('rec-stage').addEventListener('change', renderRecordsTable);
  document.getElementById('rec-dedup').addEventListener('change', renderRecordsTable);
  window.__BH_DASH_REJECTION_REPORT__ = function(ok, text) {
    var btn = document.getElementById('btn-analyze-rej');
    var box = document.getElementById('rej-box');
    if (btn) {
      btn.disabled = false;
      btn.textContent = '📉 拒绝/无面试原因分析';
    }
    if (box) {
      box.style.display = 'block';
      box.textContent = ok ? text : ('❌ 分析失败：' + text);
    }
  };

  document.getElementById('btn-analyze-rej').onclick = function() {
    var box = document.getElementById('rej-box');
    this.disabled = true;
    this.textContent = '⏳ AI 正在诊断...';
    if (box) {
      box.style.display = 'block';
      box.textContent = '⏳ 正在汇总全部已淘汰/投后无回复/正向约面样本，并结合您的主简历深度分析原因...';
    }
    post({ action: 'analyze_rejections' });
  };
  document.getElementById('btn-export-csv').onclick = function() { post({ action: 'export_csv' }); };
  document.getElementById('btn-export-audit').onclick = function() { post({ action: 'export_audit_csv' }); };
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
