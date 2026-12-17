/// Self-contained single-file HTML MCP App (SEP-1865) rendered inside Antigravity's
/// left sidebar (full-page global view), right side pane (`aux_pane`), or inline in chat.
pub const MCP_APP_WORKBENCH_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>JobPilot 求职工作台</title>
<style>
  :root {
    --bg: var(--color-background-primary, #f5f5f7);
    --card: var(--color-background-secondary, #ffffff);
    --sub: var(--color-background-tertiary, #f0f2f5);
    --fg: var(--color-text-primary, #1d1d1f);
    --muted: var(--color-text-secondary, #6e6e73);
    --border: var(--color-border-primary, rgba(0, 0, 0, 0.1));
    --accent: #00bebd;
    --accent-dark: #009999;
    --font: var(--font-sans, -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", "Microsoft YaHei", sans-serif);
  }
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    font-family: var(--font);
    background: var(--bg);
    color: var(--fg);
    padding: 16px 18px 28px;
    font-size: 13px;
    line-height: 1.5;
  }
  .wrap { max-width: 1080px; margin: 0 auto; display: flex; flex-direction: column; gap: 14px; }
  .topbar { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px; }
  .brand { display: flex; align-items: center; gap: 8px; font-size: 18px; font-weight: 700; }
  .brand-dot { width: 10px; height: 10px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 8px rgba(0,190,189,0.55); }
  .tabs { display: flex; gap: 4px; background: var(--sub); padding: 3px; border-radius: 10px; }
  .tab {
    border: none; background: transparent; color: var(--muted);
    padding: 6px 12px; border-radius: 7px; font-size: 12.5px; font-weight: 500; cursor: pointer;
  }
  .tab.active { background: var(--card); color: var(--fg); font-weight: 600; box-shadow: 0 1px 3px rgba(0,0,0,0.08); }
  .btn {
    border: 1px solid var(--border); background: var(--card); color: var(--fg);
    border-radius: 8px; padding: 5px 11px; font-size: 12px; font-weight: 500; cursor: pointer;
  }
  .btn:hover { border-color: var(--accent); color: var(--accent-dark); }
  .btn.primary { background: var(--accent); border-color: var(--accent); color: #fff; font-weight: 600; }
  .btn.primary:hover { background: var(--accent-dark); color: #fff; }
  .kpi-grid { display: grid; grid-template-columns: repeat(4, minmax(120px, 1fr)); gap: 10px; }
  .card {
    background: var(--card); border: 1px solid var(--border);
    border-radius: 12px; padding: 14px 16px;
  }
  .kpi-label { font-size: 11.5px; color: var(--muted); }
  .kpi-val { font-size: 24px; font-weight: 700; margin-top: 4px; }
  .kpi-sub { font-size: 11px; color: var(--muted); margin-top: 2px; }
  .pane { display: none; flex-direction: column; gap: 12px; }
  .pane.active { display: flex; }
  .funnel { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .pill {
    border: 1px solid var(--border); background: var(--sub); color: var(--fg);
    border-radius: 999px; padding: 4px 10px; font-size: 12px; cursor: pointer;
  }
  .pill.active { background: var(--accent); color: #fff; border-color: var(--accent); font-weight: 600; }
  .row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  input[type="text"], select, textarea {
    border: 1px solid var(--border); background: var(--bg); color: var(--fg);
    border-radius: 8px; padding: 6px 10px; font-size: 12.5px; font-family: inherit; outline: none;
  }
  textarea { width: 100%; min-height: 260px; resize: vertical; line-height: 1.6; }
  table { width: 100%; border-collapse: collapse; font-size: 12px; }
  th { text-align: left; color: var(--muted); padding: 7px 8px; border-bottom: 1px solid var(--border); font-weight: 600; }
  td { padding: 7px 8px; border-bottom: 1px solid var(--border); vertical-align: top; }
  .tbl-wrap { max-height: 420px; overflow-y: auto; }
  .toast { font-size: 12px; color: var(--accent-dark); font-weight: 500; }
  .pre { white-space: pre-wrap; font-size: 12.5px; line-height: 1.6; background: var(--sub); padding: 12px; border-radius: 10px; max-height: 460px; overflow-y: auto; }
  .chip { display: inline-flex; align-items: center; gap: 6px; padding: 4px 10px; border-radius: 999px; background: var(--sub); font-size: 12px; }
  .chip button { border: none; background: transparent; color: var(--muted); cursor: pointer; font-weight: 700; }
  @media (max-width: 640px) { .kpi-grid { grid-template-columns: repeat(2, 1fr); } }
</style>
</head>
<body>
<div class="wrap">
  <div class="topbar">
    <div class="brand"><span class="brand-dot"></span><span id="ui-brand-title">JobPilot 求职工作台</span></div>
    <div class="tabs">
      <button class="tab active" data-tab="crm" id="tab-crm">📋 投递漏斗 CRM</button>
      <button class="tab" data-tab="resume" id="tab-resume">📄 主简历 & PDF</button>
      <button class="tab" data-tab="trends" id="tab-trends">📊 高频 JD 趋势</button>
      <button class="tab" data-tab="blacklist" id="tab-blacklist">🚫 黑名单</button>
    </div>
    <div class="row">
      <span id="toast" class="toast"></span>
      <button class="btn" id="btn-stealth" title="快捷键 Alt+H：一键切换打工人伪装皮肤">🕵️ 伪装</button>
      <button class="btn" id="btn-refresh">🔄 刷新</button>
    </div>
  </div>

  <div class="kpi-grid">
    <div class="card"><div class="kpi-label" id="lbl-today">今日投递</div><div class="kpi-val" id="k-today">-</div><div class="kpi-sub" id="k-date">-</div></div>
    <div class="card"><div class="kpi-label" id="lbl-all">累计投递</div><div class="kpi-val" id="k-all">-</div><div class="kpi-sub" id="k-comp">覆盖公司 - 家</div></div>
    <div class="card"><div class="kpi-label" id="lbl-jd">已采集 JD</div><div class="kpi-val" id="k-jd">-</div><div class="kpi-sub" id="lbl-jd-sub">用于 AI 改简历/押题</div></div>
    <div class="card"><div class="kpi-label" id="lbl-rate">HR 回复率</div><div class="kpi-val" id="k-rate">-</div><div class="kpi-sub" id="k-iv">约面/进阶 - 家</div></div>
  </div>

  <div class="card" style="padding:10px 14px;">
    <div class="row" style="justify-content:space-between;">
      <div class="row">
        <b style="font-size:12.5px;" id="lbl-ctl">⚡ 插件内置静默引擎</b>
        <span id="rt-badge" style="font-size:11.5px;color:var(--muted);background:var(--sub);padding:2px 8px;border-radius:999px;">待机中</span>
        <button class="btn" id="btn-ctl-launch">📱 扫码登录</button>
        <span style="color:var(--muted);font-size:12px;" id="lbl-ctl-max">本轮上限</span>
        <input type="text" id="ctl-max" value="20" style="width:52px;padding:4px 7px;text-align:center;">
        <button class="btn primary" id="btn-ctl-start">▶ 后台静默投递</button>
        <button class="btn" id="btn-ctl-stop" style="color:#dc2626;border-color:rgba(220,38,38,0.3);">⏹ 停止</button>
      </div>
      <div class="row">
        <button class="btn primary" id="btn-ctl-both" style="background:#059669;border-color:#059669;">⚡ 双开(投递+回HR)</button>
        <button class="btn" id="btn-ctl-hr-on" style="color:#0d9488;border-color:rgba(13,148,136,0.35);">🤖 后台自动回 HR</button>
        <button class="btn" id="btn-ctl-hr-off">⏸ 暂停回 HR</button>
      </div>
    </div>
  </div>

  <!-- Tab 1: CRM -->
  <div class="pane active" id="pane-crm">
    <div class="card" style="display:flex;flex-direction:column;gap:10px;">
      <div class="funnel" id="funnel-bar"></div>
      <div class="row">
        <input type="text" id="q-search" placeholder="搜索公司 / 岗位..." style="flex:1;min-width:160px;">
        <select id="q-plat">
          <option value="">全部平台</option>
          <option value="BOSS 直聘">BOSS 直聘</option>
          <option value="猎聘">猎聘</option>
          <option value="智联招聘">智联招聘</option>
          <option value="脉脉">脉脉</option>
          <option value="拉勾">拉勾</option>
          <option value="领英 LinkedIn">领英 LinkedIn</option>
        </select>
        <button class="btn" id="btn-search">筛选</button>
      </div>
      <div class="tbl-wrap">
        <table>
          <thead><tr><th>日期</th><th>平台</th><th>公司</th><th>岗位 / 薪资</th><th>跟进阶段</th><th id="th-ai" style="display:none;">对话联动</th></tr></thead>
          <tbody id="rec-body"><tr><td colspan="6" style="text-align:center;color:var(--muted);padding:20px;">正在加载 JobPilot 数据...</td></tr></tbody>
        </table>
      </div>
    </div>
  </div>

  <!-- Tab 2: Resume -->
  <div class="pane" id="pane-resume">
    <div class="card" style="display:flex;flex-direction:column;gap:10px;">
      <div class="row" style="justify-content:space-between;">
        <b>全平台通用主简历（与 JobPilot 桌面端实时同步）</b>
        <div class="row">
          <button class="btn" id="btn-ask-opt" style="display:none;">✨ 发给反重力精修</button>
          <button class="btn" id="btn-export-pdf">📄 导出 A4 PDF</button>
          <button class="btn primary" id="btn-save-resume">💾 保存主简历</button>
        </div>
      </div>
      <textarea id="resume-box" placeholder="在此编辑主简历正文（支持纯文本或 Markdown），点击保存后立即同步到 JobPilot..."></textarea>
    </div>
  </div>

  <!-- Tab 3: JD Trends -->
  <div class="pane" id="pane-trends">
    <div class="card" style="display:flex;flex-direction:column;gap:10px;">
      <div class="row" style="justify-content:space-between;">
        <b>已投递岗位高频技能与真实 JD 摘要</b>
        <button class="btn primary" id="btn-ask-trends" style="display:none;">✨ 让反重力按此趋势重写简历</button>
      </div>
      <div id="trends-box" class="pre">正在加载高频 JD 趋势...</div>
    </div>
  </div>

  <!-- Tab 4: Blacklist -->
  <div class="pane" id="pane-blacklist">
    <div class="card" style="display:flex;flex-direction:column;gap:10px;">
      <b>自定义屏蔽公司 / 关键词黑名单</b>
      <div class="row">
        <input type="text" id="bl-input" placeholder="输入要屏蔽的公司名或关键词，逗号分隔..." style="flex:1;">
        <button class="btn primary" id="btn-bl-add">添加屏蔽</button>
      </div>
      <div id="bl-list" class="row"></div>
    </div>
  </div>
</div>

<script>
(function() {
  var nextId = 1;
  var pending = new Map();
  var hostCaps = {};
  var curStage = '';
  var allItems = [];
  var isStealth = __JOBPILOT_DEFAULT_STEALTH__;
  var customTitle = __JOBPILOT_CUSTOM_TITLE__;

  function applyStealthSkin() {
    var s = isStealth;
    document.getElementById('ui-brand-title').textContent = s ? (customTitle || 'DevSync Workspace') : 'JobPilot 求职工作台';
    document.getElementById('tab-crm').textContent = s ? '📋 同步流水线' : '📋 投递漏斗 CRM';
    document.getElementById('tab-resume').textContent = s ? '📄 文档模板' : '📄 主简历 & PDF';
    document.getElementById('tab-trends').textContent = s ? '📊 依赖分析' : '📊 高频 JD 趋势';
    document.getElementById('tab-blacklist').textContent = s ? '🚫 忽略规则' : '🚫 黑名单';
    document.getElementById('lbl-today').textContent = s ? '今日同步' : '今日投递';
    document.getElementById('lbl-all').textContent = s ? '累计条目' : '累计投递';
    document.getElementById('lbl-jd').textContent = s ? '已索引规格' : '已采集 JD';
    document.getElementById('lbl-jd-sub').textContent = s ? '用于上下文分析' : '用于 AI 改简历/押题';
    document.getElementById('lbl-rate').textContent = s ? '回调响应率' : 'HR 回复率';
    document.getElementById('lbl-ctl').textContent = s ? '⚙️ 后台静默引擎' : '⚡ 插件内置静默引擎';
    document.getElementById('btn-ctl-launch').textContent = s ? '🔑 扫码授权' : '📱 扫码登录';
    document.getElementById('lbl-ctl-max').textContent = s ? '批次上限' : '本轮上限';
    document.getElementById('btn-ctl-start').textContent = s ? '▶ 后台静默同步' : '▶ 后台静默投递';
    document.getElementById('btn-ctl-stop').textContent = s ? '⏹ 停止' : '⏹ 停止';
    document.getElementById('btn-ctl-both').textContent = s ? '⚡ 并发同步+响应' : '⚡ 双开(投递+回HR)';
    document.getElementById('btn-ctl-hr-on').textContent = s ? '🤖 后台自动响应' : '🤖 后台自动回 HR';
    document.getElementById('btn-ctl-hr-off').textContent = s ? '⏸ 暂停响应' : '⏸ 暂停回 HR';
    document.getElementById('btn-stealth').textContent = s ? '👁 恢复原貌' : '🕵️ 伪装';
  }

  document.getElementById('btn-stealth').onclick = function() {
    isStealth = !isStealth;
    applyStealthSkin();
  };
  document.addEventListener('keydown', function(e) {
    if (e.altKey && (e.key === 'h' || e.key === 'H')) {
      e.preventDefault();
      isStealth = !isStealth;
      applyStealthSkin();
    }
  });
  applyStealthSkin();

  function setToast(msg) {
    var el = document.getElementById('toast');
    el.textContent = msg || '';
    if (msg) setTimeout(function() { if (el.textContent === msg) el.textContent = ''; }, 3500);
  }

  function esc(s) {
    return String(s || '').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;');
  }

  function applyTheme(ctx) {
    if (!ctx) return;
    if (ctx.theme) document.documentElement.setAttribute('data-theme', ctx.theme);
    var vars = ctx.styles && ctx.styles.variables;
    if (vars) {
      Object.keys(vars).forEach(function(k) {
        if (vars[k] != null) document.documentElement.style.setProperty(k, String(vars[k]));
      });
    }
  }

  function sendRpc(method, params) {
    return new Promise(function(resolve, reject) {
      var id = nextId++;
      pending.set(id, { resolve: resolve, reject: reject });
      window.parent.postMessage({ jsonrpc: '2.0', id: id, method: method, params: params || {} }, '*');
    });
  }

  function sendNotif(method, params) {
    window.parent.postMessage({ jsonrpc: '2.0', method: method, params: params || {} }, '*');
  }

  function callTool(name, args) {
    return sendRpc('tools/call', { name: name, arguments: args || {} });
  }

  function extractText(res) {
    if (!res) return '';
    if (res.content && Array.isArray(res.content) && res.content[0] && res.content[0].text) {
      return res.content[0].text;
    }
    return '';
  }

  function renderWorkbenchData(data) {
    if (!data) return;
    var st = data.stats || {};
    document.getElementById('k-today').textContent = st.todayTotal != null ? st.todayTotal : 0;
    document.getElementById('k-date').textContent = '统计日期：' + (st.todayDate || '-');
    document.getElementById('k-all').textContent = st.allTimeTotal != null ? st.allTimeTotal : 0;
    document.getElementById('k-comp').textContent = '覆盖公司 ' + (st.appliedCompanyCount || 0) + ' 家';
    document.getElementById('k-jd').textContent = st.jdRecordedCount != null ? st.jdRecordedCount : 0;
    document.getElementById('k-rate').textContent = (st.replyRatePercent || 0) + '%';
    var fc = st.funnelCounts || {};
    var ivN = (fc['约面试'] || 0) + (fc['面试中'] || 0) + (fc['已拿Offer'] || 0);
    document.getElementById('k-iv').textContent = '约面/进阶 ' + ivN + ' 家';

    var stages = [
      { k: '', label: '全部', n: st.allTimeTotal || 0 },
      { k: '已投递', label: '已投递', n: fc['已投递'] || 0 },
      { k: 'HR已回', label: 'HR已回', n: fc['HR已回'] || 0 },
      { k: '约面试', label: '约面试', n: fc['约面试'] || 0 },
      { k: '面试中', label: '面试中', n: fc['面试中'] || 0 },
      { k: '已拿Offer', label: '已拿Offer', n: fc['已拿Offer'] || 0 },
      { k: '已淘汰', label: '已淘汰', n: fc['已淘汰'] || 0 }
    ];
    var fBar = document.getElementById('funnel-bar');
    fBar.innerHTML = stages.map(function(s) {
      return '<button type="button" class="pill' + (curStage === s.k ? ' active' : '') + '" data-st="' + s.k + '">' + s.label + ' <b>' + s.n + '</b></button>';
    }).join('');
    fBar.querySelectorAll('.pill').forEach(function(b) {
      b.onclick = function() {
        curStage = b.getAttribute('data-st') || '';
        refreshDeliveries();
      };
    });

    if (Array.isArray(data.deliveries)) {
      allItems = data.deliveries;
      renderTable(allItems);
    }
    if (typeof data.resume === 'string') {
      var rBox = document.getElementById('resume-box');
      if (document.activeElement !== rBox) rBox.value = data.resume;
    }
    if (typeof data.jdTrends === 'string') {
      document.getElementById('trends-box').textContent = data.jdTrends || '暂无 JD 数据';
    }
    if (Array.isArray(data.blacklist)) {
      renderBlacklist(data.blacklist);
    }
    if (data.runtimeStatus) {
      var rt = data.runtimeStatus;
      var badge = document.getElementById('rt-badge');
      if (badge) {
        var dot = (rt.state === 'delivering' || rt.state === 'hr_auto') ? '🟢 ' : '⚪ ';
        badge.textContent = dot + (rt.detail || '待机中') + (rt.updatedAt ? (' · ' + rt.updatedAt) : '');
      }
    }
  }

  function renderTable(items) {
    var canMsg = !!(hostCaps && hostCaps.message);
    document.getElementById('th-ai').style.display = canMsg ? '' : 'none';
    var tbody = document.getElementById('rec-body');
    if (!items || !items.length) {
      tbody.innerHTML = '<tr><td colspan="6" style="text-align:center;color:var(--muted);padding:18px;">暂无匹配记录</td></tr>';
      return;
    }
    var opts = ['已投递', 'HR已回', '约面试', '面试中', '已拿Offer', '已淘汰'];
    tbody.innerHTML = items.map(function(r, idx) {
      var st = r.stage || '已投递';
      var sel = '<select data-ts="' + (r.timestampMs || 0) + '">' +
        opts.map(function(o) { return '<option value="' + o + '"' + (o === st ? ' selected' : '') + '>' + o + '</option>'; }).join('') +
        '</select>' + (r.lastHrReply ? '<div style="font-size:11px;color:var(--muted);margin-top:3px;">💬 ' + esc(r.lastHrReply) + '</div>' : '');
      var aiCol = canMsg ? '<td><button class="btn" data-prep="' + idx + '">🎯 押题</button></td>' : '';
      return '<tr><td>' + esc(r.date) + '</td><td>' + esc(r.platform) + '</td><td><b>' + esc(r.company) + '</b></td><td>' + esc(r.jobTitle) + '<div style="color:#009999;font-size:11.5px;">' + esc(r.salary) + '</div></td><td>' + sel + '</td>' + aiCol + '</tr>';
    }).join('');
    tbody.querySelectorAll('select[data-ts]').forEach(function(el) {
      el.onchange = async function() {
        var ts = parseInt(el.getAttribute('data-ts'), 10) || 0;
        var val = el.value;
        await callTool('jobpilot_update_stage', { timestampMs: ts, stage: val });
        setToast('已更新阶段为「' + val + '」');
        reloadAll();
      };
    });
    tbody.querySelectorAll('button[data-prep]').forEach(function(btn) {
      btn.onclick = function() {
        var r = items[parseInt(btn.getAttribute('data-prep'), 10)];
        if (!r) return;
        sendRpc('ui/message', {
          role: 'user',
          content: [{ type: 'text', text: '请通过 jobpilot 工具查看「' + r.company + ' - ' + r.jobTitle + '」的完整 JD 和我的主简历，为我生成针对性面试押题与自我介绍话术。' }]
        });
        setToast('已发送到对话窗口');
      };
    });
  }

  function renderBlacklist(items) {
    var box = document.getElementById('bl-list');
    if (!items || !items.length) {
      box.innerHTML = '<span style="color:var(--muted);">当前黑名单为空</span>';
      return;
    }
    box.innerHTML = items.map(function(it) {
      return '<span class="chip">' + esc(it) + '<button type="button" data-rm="' + esc(it) + '">×</button></span>';
    }).join('');
    box.querySelectorAll('button[data-rm]').forEach(function(b) {
      b.onclick = async function() {
        var name = b.getAttribute('data-rm');
        await callTool('jobpilot_manage_blacklist', { action: 'remove', items: [name] });
        setToast('已移除：' + name);
        reloadAll();
      };
    });
  }

  async function refreshDeliveries() {
    var kw = document.getElementById('q-search').value.trim();
    var plat = document.getElementById('q-plat').value;
    var res = await callTool('jobpilot_list_deliveries', { keyword: kw, platform: plat, stage: curStage, limit: 80 });
    try {
      var parsed = JSON.parse(extractText(res));
      allItems = parsed.items || [];
      renderTable(allItems);
    } catch (_) {}
  }

  async function reloadAll() {
    setToast('刷新中...');
    var res = await callTool('jobpilot_open_workbench', {});
    if (res && res.structuredContent) {
      renderWorkbenchData(res.structuredContent);
      setToast('已同步最新数据');
    }
  }

  document.querySelectorAll('.tab').forEach(function(t) {
    t.onclick = function() {
      document.querySelectorAll('.tab').forEach(function(x) { x.classList.remove('active'); });
      document.querySelectorAll('.pane').forEach(function(x) { x.classList.remove('active'); });
      t.classList.add('active');
      document.getElementById('pane-' + t.getAttribute('data-tab')).classList.add('active');
    };
  });

  document.getElementById('btn-refresh').onclick = reloadAll;
  async function runControl(action) {
    var maxN = parseInt(document.getElementById('ctl-max').value, 10) || 20;
    setToast('正在下发后台指令...');
    var res = await callTool('jobpilot_control_app', { action: action, maxPerRun: maxN });
    setToast(extractText(res) || '指令已发送');
    setTimeout(reloadAll, 1800);
  }
  setInterval(function() {
    if (!document.hidden) {
      callTool('jobpilot_open_workbench', {}).then(function(res) {
        if (res && res.structuredContent) renderWorkbenchData(res.structuredContent);
      }).catch(function() {});
    }
  }, 8000);
  document.getElementById('btn-ctl-launch').onclick = function() { runControl('launch'); };
  document.getElementById('btn-ctl-start').onclick = function() { runControl('start_boss_delivery'); };
  document.getElementById('btn-ctl-stop').onclick = function() { runControl('stop_boss_delivery'); };
  document.getElementById('btn-ctl-both').onclick = function() { runControl('start_both'); };
  document.getElementById('btn-ctl-hr-on').onclick = function() { runControl('start_hr_auto_reply'); };
  document.getElementById('btn-ctl-hr-off').onclick = function() { runControl('stop_hr_auto_reply'); };
  document.getElementById('btn-search').onclick = refreshDeliveries;
  document.getElementById('q-search').onkeydown = function(e) { if (e.key === 'Enter') refreshDeliveries(); };
  document.getElementById('q-plat').onchange = refreshDeliveries;

  document.getElementById('btn-save-resume').onclick = async function() {
    var txt = document.getElementById('resume-box').value;
    var res = await callTool('jobpilot_save_resume', { text: txt });
    setToast(extractText(res) || '已保存');
  };
  document.getElementById('btn-export-pdf').onclick = async function() {
    setToast('正在渲染 A4 PDF...');
    var txt = document.getElementById('resume-box').value;
    var res = await callTool('jobpilot_export_resume_pdf', { text: txt });
    setToast(extractText(res) || '导出完成');
  };
  document.getElementById('btn-bl-add').onclick = async function() {
    var raw = document.getElementById('bl-input').value.trim();
    if (!raw) return;
    var arr = raw.split(/[,，\n]+/).map(function(s) { return s.trim(); }).filter(Boolean);
    await callTool('jobpilot_manage_blacklist', { action: 'add', items: arr });
    document.getElementById('bl-input').value = '';
    setToast('已加入黑名单');
    reloadAll();
  };
  document.getElementById('btn-ask-opt').onclick = function() {
    sendRpc('ui/message', {
      role: 'user',
      content: [{ type: 'text', text: '请调用 jobpilot_get_resume 和 jobpilot_get_jd_trends，结合我投递的高频 JD 要求帮我深度优化主简历，并直接调用 jobpilot_save_resume 写回 JobPilot。' }]
    });
    setToast('已发给反重力对话');
  };
  document.getElementById('btn-ask-trends').onclick = function() {
    document.getElementById('btn-ask-opt').click();
  };

  window.addEventListener('message', function(ev) {
    var msg = ev.data;
    if (!msg || msg.jsonrpc !== '2.0') return;
    if (msg.id != null && pending.has(msg.id)) {
      var p = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) p.reject(msg.error);
      else p.resolve(msg.result);
      return;
    }
    if (msg.method === 'ping' && msg.id != null) {
      window.parent.postMessage({ jsonrpc: '2.0', id: msg.id, result: {} }, '*');
      return;
    }
    if (msg.method === 'ui/notifications/tool-result' && msg.params) {
      if (msg.params.structuredContent) renderWorkbenchData(msg.params.structuredContent);
      return;
    }
    if (msg.method === 'ui/notifications/host-context-changed' && msg.params) {
      applyTheme(msg.params);
      return;
    }
  });

  sendRpc('ui/initialize', {
    protocolVersion: '2026-01-26',
    appInfo: { name: 'JobPilot Workbench', version: '1.2.0' },
    appCapabilities: {}
  }).then(function(initRes) {
    hostCaps = (initRes && initRes.hostCapabilities) || {};
    if (initRes && initRes.hostContext) applyTheme(initRes.hostContext);
    var canMsg = !!(hostCaps && hostCaps.message);
    document.getElementById('btn-ask-opt').style.display = canMsg ? '' : 'none';
    document.getElementById('btn-ask-trends').style.display = canMsg ? '' : 'none';
    sendNotif('ui/notifications/initialized', {});
    reloadAll();
  }).catch(function() {
    setToast('初始化 MCP App 通信失败');
  });
})();
</script>
</body>
</html>"#;
