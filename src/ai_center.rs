use serde::Deserialize;

use crate::ai_proxy::ChatTurn;
use crate::app_settings::{DashboardSnapshot, GlobalAiConfig, GlobalAmapConfig};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum AiCenterIpcMessage {
    Refresh,
    SaveAiConfig {
        config: GlobalAiConfig,
    },
    TestAiConnection {
        config: GlobalAiConfig,
    },
    DiscoverMagpie,
    SaveAmapConfig {
        config: GlobalAmapConfig,
    },
    TestAmapCommute {
        config: GlobalAmapConfig,
        destination: String,
    },
    SyncBossResume,
    ImportLocalResume,
    SaveBaseResume {
        #[serde(default)]
        text: String,
    },
    OptimizeResume {
        #[serde(rename = "baseResume", default)]
        base_resume: String,
    },
    AutoRewriteResume {
        #[serde(rename = "baseResume", default)]
        base_resume: String,
    },
    ExportDirectPdf {
        #[serde(rename = "baseResume", default)]
        base_resume: String,
    },
    PrepareSyncResumePdf {
        #[serde(rename = "baseResume", default)]
        base_resume: String,
    },
    OpenPlatformResumePage {
        tab: String,
        url: String,
    },
    ExportOptimizedPdf {
        #[serde(rename = "baseResume", default)]
        base_resume: String,
    },
    ChatResume {
        #[serde(rename = "baseResume", default)]
        base_resume: String,
        #[serde(default)]
        history: Vec<ChatTurn>,
        message: String,
    },
}

pub fn format_ai_center_render_js(snapshot: &DashboardSnapshot) -> String {
    let json = serde_json::to_string(snapshot).unwrap_or_else(|_| "{}".to_string());
    format!("window.__BH_RENDER_AI_CENTER__ && window.__BH_RENDER_AI_CENTER__({json});")
}

/// Apple HIG / Liquid Glass unified global AI Model, Amap Commute & Master Resume Center.
pub const AI_CENTER_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Display", "Segoe UI", "Microsoft YaHei", sans-serif;
    background: #f5f5f7; color: #1d1d1f;
    padding: 24px 28px 44px; line-height: 1.5;
  }
  .wrap { max-width: 1120px; margin: 0 auto; display: flex; flex-direction: column; gap: 18px; }
  .header { display: flex; align-items: flex-end; justify-content: space-between; flex-wrap: wrap; gap: 10px; }
  .title { font-size: 25px; font-weight: 700; letter-spacing: -0.3px; }
  .subtitle { font-size: 13px; color: #6e6e73; margin-top: 2px; }
  .two-col { display: grid; grid-template-columns: 1fr 1fr; gap: 18px; }
  @media (max-width: 900px) { .two-col { grid-template-columns: 1fr; } }
  .card {
    background: rgba(255, 255, 255, 0.92);
    border: 0.5px solid rgba(0, 0, 0, 0.08);
    border-radius: 14px; padding: 18px 20px;
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.03);
    display: flex; flex-direction: column; gap: 12px;
  }
  .sec-title { font-size: 15.5px; font-weight: 600; display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 10px 12px; }
  .field { display: flex; flex-direction: column; gap: 5px; }
  .label { font-size: 12px; font-weight: 500; color: #515154; }
  .hint { font-size: 12px; color: #86868b; }
  .inp, .sel, .txt {
    border: 1px solid #d2d2d7; border-radius: 8px; padding: 7px 10px;
    font-size: 13px; font-family: inherit; outline: none; background: #fff; color: #1d1d1f;
  }
  .inp:focus, .sel:focus, .txt:focus { border-color: #007aff; box-shadow: 0 0 0 3px rgba(0,122,255,0.12); }
  .txt { width: 100%; min-height: 130px; resize: vertical; line-height: 1.6; }
  .row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .btn {
    border: none; border-radius: 8px; padding: 7px 13px; font-size: 12.5px; font-weight: 500;
    cursor: pointer; transition: all 150ms ease;
  }
  .btn-primary { background: #007aff; color: #fff; font-weight: 600; }
  .btn-primary:hover { background: #0066d6; }
  .btn-purple { background: #7c3aed; color: #fff; font-weight: 600; }
  .btn-purple:hover { background: #6d28d9; }
  .btn-ghost { background: #e8e8ed; color: #1d1d1f; }
  .btn-ghost:hover { background: #dcdce2; }
  .chk { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; font-weight: 500; cursor: pointer; }
  .chip-wrap { display: flex; flex-wrap: wrap; gap: 7px; }
  .skill-chip {
    display: inline-flex; align-items: center; gap: 5px;
    padding: 4px 10px; border-radius: 999px; font-size: 12px; font-weight: 500;
    background: rgba(0, 122, 255, 0.09); color: #005bb5; border: 0.5px solid rgba(0, 122, 255, 0.18);
  }
  .skill-chip b { font-weight: 700; color: #007aff; }
  .status-box {
    padding: 8px 12px; border-radius: 8px; background: #f5f5f7;
    font-size: 12px; color: #3a3a3c; display: none; white-space: pre-wrap;
  }
  .status-box.show { display: block; }
  .ai-out {
    padding: 14px 16px; border-radius: 10px; background: #f8fafc;
    border: 1px solid #e5e5ea; font-size: 12.5px; line-height: 1.65;
    white-space: pre-wrap; max-height: 380px; overflow-y: auto; display: none;
  }
  .ai-out.show { display: block; }
  .chat-log {
    max-height: 360px; overflow-y: auto; display: flex; flex-direction: column; gap: 10px;
    padding: 12px; border-radius: 10px; background: #f8fafc; border: 1px solid #e5e5ea;
  }
  .msg { padding: 10px 13px; border-radius: 10px; font-size: 12.5px; line-height: 1.65; white-space: pre-wrap; max-width: 92%; }
  .msg.user { align-self: flex-end; background: #007aff; color: #fff; }
  .msg.assistant { align-self: flex-start; background: #fff; color: #1d1d1f; border: 0.5px solid #e5e5ea; }
  .msg-actions { margin-top: 6px; display: flex; gap: 6px; }
</style>
</head>
<body>
<div class="wrap">
  <div class="header">
    <div>
      <div class="title">🤖 AI 模型 · 高德通勤 · 简历优化中心</div>
      <div class="subtitle">一次配置，全局同步生效于 BOSS 直聘、猎聘、智联、脉脉、拉勾、领英及 GitHub/远程岗全部 10 大平台</div>
    </div>
    <button class="btn btn-ghost" id="btn-refresh">↻ 刷新数据</button>
  </div>

  <div class="two-col">
    <!-- Card 1: Global AI Config -->
    <div class="card">
      <div class="sec-title">
        <span>🤖 全局 AI 模型配置</span>
        <div class="row">
          <button class="btn btn-purple" id="p-magpie" style="padding:4px 9px;font-size:11.5px;">🐦 本地 Magpie</button>
          <button class="btn btn-ghost" id="p-ds" style="padding:4px 9px;font-size:11.5px;">DeepSeek</button>
          <button class="btn btn-ghost" id="p-db" style="padding:4px 9px;font-size:11.5px;">豆包</button>
          <button class="btn btn-ghost" id="p-ol" style="padding:4px 9px;font-size:11.5px;">Ollama</button>
        </div>
      </div>
      <div class="field" id="magpie-picker-row" style="display:none;">
        <span class="label">🐦 已发现的本地 Magpie 模型（点击切换即自动填入）</span>
        <select class="sel" id="magpie-model-sel"></select>
      </div>
      <div class="field">
        <span class="label">API 接口地址 (Base URL)</span>
        <input class="inp" id="ai-url" placeholder="https://api.deepseek.com">
      </div>
      <div class="field">
        <span class="label">API Key</span>
        <input class="inp" type="password" id="ai-key" placeholder="sk-...">
      </div>
      <div class="grid2">
        <div class="field">
          <span class="label">模型名称 (Model)</span>
          <input class="inp" id="ai-model" placeholder="deepseek-chat">
        </div>
        <div class="field">
          <span class="label">AI 自动投递最低通过分 (0-100)</span>
          <input class="inp" type="number" id="ai-min" min="1" max="100" value="70">
        </div>
      </div>
      <div class="field">
        <span class="label">个人求职偏好 / 红线（AI 筛岗打分与写招呼语时自动把关）</span>
        <input class="inp" id="ai-pref" placeholder="如：拒绝单休和大小周、拒绝驻场外包、偏好 AI 应用与前端工程化、不接受长期出差">
      </div>
      <div class="row">
        <button class="btn btn-primary" id="btn-save-ai">💾 保存并同步全平台</button>
        <button class="btn btn-ghost" id="btn-test-ai">🔌 测试 AI 连接</button>
      </div>
      <div class="status-box" id="ai-status"></div>
    </div>

    <!-- Card 2: Global Amap Commute Config -->
    <div class="card">
      <div class="sec-title">
        <span>🗺️ 全局高德地图通勤配置</span>
        <label class="chk"><input type="checkbox" id="amap-en"> 启用通勤筛选</label>
      </div>
      <div class="grid2">
        <div class="field">
          <span class="label">高德 Web 服务 Key</span>
          <input class="inp" id="amap-key" placeholder="高德开放平台 Web 服务 Key">
        </div>
        <div class="field">
          <span class="label">所在城市</span>
          <input class="inp" id="amap-city" placeholder="如 北京">
        </div>
      </div>
      <div class="field">
        <span class="label">您的居住地（详细地址或 经度,纬度）</span>
        <input class="inp" id="amap-orig" placeholder="如 北京市朝阳区望京SOHO">
      </div>
      <div class="grid2">
        <div class="field">
          <span class="label">通勤方式</span>
          <select class="sel" id="amap-mode">
            <option value="transit">公交地铁</option>
            <option value="driving">驾车</option>
            <option value="straight">仅直线距离</option>
          </select>
        </div>
        <div class="field">
          <span class="label">最大直线距离 (km) / 最大耗时 (分钟)</span>
          <div class="row" style="flex-wrap:nowrap;">
            <input class="inp" type="number" id="amap-km" min="1" max="200" value="25" style="width:50%;">
            <input class="inp" type="number" id="amap-min" min="5" max="300" value="60" style="width:50%;">
          </div>
        </div>
      </div>
      <div class="row">
        <button class="btn btn-primary" id="btn-save-amap">💾 保存高德配置</button>
        <input class="inp" id="amap-test-dest" placeholder="测试目的地，如 北京市海淀区中关村" style="flex:1;min-width:140px;padding:6px 9px;font-size:12px;">
        <button class="btn btn-ghost" id="btn-test-amap">📍 测算测试</button>
      </div>
      <div class="status-box" id="amap-status"></div>
    </div>
  </div>

  <!-- Card 3: Master Resume + Aggregated JD Optimization -->
  <div class="card">
    <div class="sec-title">
      <span>📄 我的主简历 &amp; 全平台高频招聘要求 AI 优化</span>
      <span class="hint" id="jd-stat-hint">已自动记录 0 份岗位招聘要求 (JD)</span>
    </div>
    <div class="chip-wrap" id="req-chips"></div>
    <div class="field">
      <span class="label">主简历正文（全平台通用：BOSS 单岗定制 PDF、GitHub 远程定制 PDF、高频要求诊断优化均自动读取此处简历）</span>
      <textarea class="txt" id="master-resume" placeholder="点击下方「读取 BOSS 简历」或「导入本地 PDF/Word 简历」，也可直接粘贴您的简历正文..."></textarea>
    </div>
    <div class="row">
      <button class="btn btn-ghost" id="btn-sync-boss">🔄 读取 BOSS 简历(在线/附件)</button>
      <button class="btn btn-ghost" id="btn-import-local">📂 导入本地简历 (PDF/Word)</button>
      <button class="btn btn-purple" id="btn-ai-rewrite">🪄 AI 自动修改并更新主简历</button>
      <button class="btn btn-ghost" id="btn-undo-resume" style="display:none;">↩️ 撤销恢复上一版</button>
      <button class="btn btn-ghost" id="btn-ai-opt">✨ AI 诊断建议</button>
      <button class="btn btn-primary" id="btn-direct-pdf" title="100% 按上方主简历文本框最新内容直接排版导出 A4 PDF（不做二次改写）">📄 导出当前主简历 PDF</button>
      <button class="btn btn-ghost" id="btn-ai-opt-pdf" title="由 AI 结合已投递高频 JD 重新改写后再导出 PDF">✨ AI 按高频JD定制 PDF</button>
      <button class="btn btn-ghost" id="btn-copy-ai" style="display:none;">📋 复制建议</button>
      <span class="hint" id="resume-status"></span>
    </div>
    <div class="ai-out" id="ai-opt-out"></div>
    <div style="margin-top:4px;padding:12px 14px;border-radius:10px;background:#f8fafc;border:1px solid #e2e8f0;display:flex;flex-direction:column;gap:8px;">
      <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px;">
        <span style="font-size:13px;font-weight:600;color:#0f172a;">🚀 一键同步这份最新主简历到多个招聘平台（零风控 · 附件 PDF 同步）</span>
        <button class="btn btn-primary" id="btn-sync-prep-pdf" style="padding:5px 12px;font-size:12px;">📦 1. 生成最新 PDF 并定位文件</button>
      </div>
      <div class="row" style="gap:6px;">
        <span class="hint" style="margin-right:2px;">2. 直达各平台上传附件简历：</span>
        <button class="btn btn-ghost sync-plat-btn" style="padding:4px 10px;font-size:12px;" data-tab="boss" data-url="https://www.zhipin.com/web/geek/resume">BOSS 直聘</button>
        <button class="btn btn-ghost sync-plat-btn" style="padding:4px 10px;font-size:12px;" data-tab="liepin" data-url="https://c.liepin.com/resume/getresumedetail">猎聘</button>
        <button class="btn btn-ghost sync-plat-btn" style="padding:4px 10px;font-size:12px;" data-tab="zhaopin" data-url="https://i.zhaopin.com/resume">智联招聘</button>
        <button class="btn btn-ghost sync-plat-btn" style="padding:4px 10px;font-size:12px;" data-tab="maimai" data-url="https://maimai.cn/web/profile">脉脉</button>
        <button class="btn btn-ghost sync-plat-btn" style="padding:4px 10px;font-size:12px;" data-tab="lagou" data-url="https://www.lagou.com/resume/myresume.html">拉勾</button>
        <button class="btn btn-ghost sync-plat-btn" style="padding:4px 10px;font-size:12px;" data-tab="job51" data-url="https://i.51job.com/resume/resume_center.php">前程无忧</button>
      </div>
    </div>
  </div>

  <!-- Card 4: Interactive Multi-Turn AI Resume Refinement Chat -->
  <div class="card">
    <div class="sec-title">
      <span>💬 与 AI 直接对话 · 持续精修简历（支持 AI 全栈 / 项目重写 / 扬长避短）</span>
      <button class="btn btn-ghost" id="btn-chat-clear" style="padding:4px 9px;font-size:11.5px;">清空对话</button>
    </div>
    <div class="row">
      <button class="btn btn-ghost chat-quick" style="font-size:11.5px;padding:4px 10px;" data-q="请结合我的简历和近期高频招聘要求，按 AI 全栈 + 前端架构方向帮我重新润色核心优势与项目经历，直接输出可直接替换的完整纯文本简历。">✨ 改写为 AI 全栈方向完整简历</button>
      <button class="btn btn-ghost chat-quick" style="font-size:11.5px;padding:4px 10px;" data-q="请挑出我简历里最核心的 2 个项目，用 STAR 法则和量化指标重写亮点，突出 AI 应用落地与工程化能力。">📝 STAR 重写核心项目</button>
      <button class="btn btn-ghost chat-quick" style="font-size:11.5px;padding:4px 10px;" data-q="结合我的真实工作年限和学历背景，简历和面试中应该怎么扬长避短才能显著提高大厂/中厂回复率？">🎯 学历与背景扬长避短策略</button>
    </div>
    <div class="chat-log" id="chat-log">
      <div class="msg assistant">您好！我已读取您的主简历与近期投递岗位的高频招聘要求。直接告诉我您想怎么修改简历（例如「把我的简历往 AI 全栈方向靠拢」「精简到一页」「强化 Agent/React 亮点」），改满意后可一键写回主简历并导出 A4 PDF！</div>
    </div>
    <div class="row" style="flex-wrap:nowrap;">
      <input class="inp" id="chat-input" style="flex:1;" placeholder="输入您的修改要求，按回车发送，例如：帮我把项目经历改成 AI 全栈风格...">
      <button class="btn btn-purple" id="btn-chat-send">发送</button>
    </div>
  </div>
</div>
<script>
  var aiProvider = 'deepseek';
  function post(msg) { try { window.ipc && window.ipc.postMessage(JSON.stringify(msg)); } catch (_) {} }
  function esc(s) { return String(s || '').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;'); }
  function showBox(id, text) {
    var el = document.getElementById(id);
    el.textContent = text;
    el.classList.add('show');
  }

  function readAiConfig() {
    return {
      provider: aiProvider,
      baseUrl: (document.getElementById('ai-url').value || '').trim(),
      apiKey: (document.getElementById('ai-key').value || '').trim(),
      model: (document.getElementById('ai-model').value || '').trim(),
      minScore: parseInt(document.getElementById('ai-min').value, 10) || 70,
      preferencePrompt: (document.getElementById('ai-pref').value || '').trim()
    };
  }
  function readAmapConfig() {
    return {
      enabled: document.getElementById('amap-en').checked,
      apiKey: (document.getElementById('amap-key').value || '').trim(),
      origin: (document.getElementById('amap-orig').value || '').trim(),
      city: (document.getElementById('amap-city').value || '北京').trim(),
      mode: document.getElementById('amap-mode').value || 'transit',
      maxStraightKm: parseInt(document.getElementById('amap-km').value, 10) || 25,
      maxMinutes: parseInt(document.getElementById('amap-min').value, 10) || 60
    };
  }

  document.getElementById('btn-refresh').onclick = function() { post({ action: 'refresh' }); };
  document.getElementById('p-magpie').onclick = function() {
    aiProvider = 'magpie';
    showBox('ai-status', '⏳ 正在自动探测本机 Magpie 网关与已配置模型...');
    post({ action: 'discover_magpie' });
  };
  document.getElementById('magpie-model-sel').onchange = function() {
    if (this.value) {
      document.getElementById('ai-model').value = this.value;
    }
  };
  window.__BH_AIC_MAGPIE_RESULT__ = function(res) {
    if (!res) return;
    if (res.baseUrl) document.getElementById('ai-url').value = res.baseUrl;
    if (res.apiKey) document.getElementById('ai-key').value = res.apiKey;
    var row = document.getElementById('magpie-picker-row');
    var sel = document.getElementById('magpie-model-sel');
    var models = Array.isArray(res.models) ? res.models : [];
    if (models.length) {
      row.style.display = 'flex';
      sel.innerHTML = models.map(function(m) {
        return '<option value="' + esc(m.id) + '">' + esc(m.label || m.id) + ' (' + esc(m.id) + ')</option>';
      }).join('');
      document.getElementById('ai-model').value = models[0].id;
    } else {
      row.style.display = 'none';
    }
    showBox('ai-status', (res.online ? '✅ ' : 'ℹ️ ') + (res.message || ''));
  };
  document.getElementById('p-ds').onclick = function() {
    aiProvider = 'deepseek';
    document.getElementById('ai-url').value = 'https://api.deepseek.com';
    document.getElementById('ai-model').value = 'deepseek-chat';
  };
  document.getElementById('p-db').onclick = function() {
    aiProvider = 'doubao';
    document.getElementById('ai-url').value = 'https://ark.cn-beijing.volces.com/api/v3';
    document.getElementById('ai-model').value = 'doubao-seed-2-0-lite-260215';
  };
  document.getElementById('p-ol').onclick = function() {
    aiProvider = 'ollama';
    document.getElementById('ai-url').value = 'http://127.0.0.1:11434/v1';
    document.getElementById('ai-model').value = 'qwen2.5:7b';
  };

  document.getElementById('btn-save-ai').onclick = function() {
    post({ action: 'save_ai_config', config: readAiConfig() });
    showBox('ai-status', '✅ AI 模型配置已保存并实时同步到全部 10 个平台！');
  };
  document.getElementById('btn-test-ai').onclick = function() {
    showBox('ai-status', '⏳ 正在测试 AI 模型连通性...');
    post({ action: 'test_ai_connection', config: readAiConfig() });
  };

  document.getElementById('btn-save-amap').onclick = function() {
    post({ action: 'save_amap_config', config: readAmapConfig() });
    showBox('amap-status', '✅ 高德地图通勤配置已保存并实时同步！');
  };
  document.getElementById('btn-test-amap').onclick = function() {
    var dest = (document.getElementById('amap-test-dest').value || '').trim();
    if (!dest) { showBox('amap-status', '请先输入一个测试目的地地址（如 北京市海淀区中关村）'); return; }
    showBox('amap-status', '⏳ 正在调用高德 API 测算通勤距离与时间...');
    post({ action: 'test_amap_commute', config: readAmapConfig(), destination: dest });
  };

  document.getElementById('master-resume').addEventListener('blur', function() {
    post({ action: 'save_base_resume', text: this.value || '' });
  });
  document.getElementById('btn-sync-boss').onclick = function() {
    document.getElementById('resume-status').textContent = '⏳ 正在从 BOSS 直聘读取在线/附件简历...';
    post({ action: 'sync_boss_resume' });
  };
  document.getElementById('btn-import-local').onclick = function() {
    document.getElementById('resume-status').textContent = '请选择本地 PDF / DOCX / TXT 简历...';
    post({ action: 'import_local_resume' });
  };
  var prevResumeBackup = '';
  document.getElementById('btn-ai-rewrite').onclick = function() {
    var resume = (document.getElementById('master-resume').value || '').trim();
    if (resume.length < 20) { document.getElementById('resume-status').textContent = '请先导入或粘贴简历（至少 20 字）'; return; }
    prevResumeBackup = resume;
    this.disabled = true;
    document.getElementById('resume-status').textContent = '🪄 AI 正在结合高频 JD 自动重写您的主简历（已自动备份原稿）...';
    post({ action: 'auto_rewrite_resume', baseResume: resume });
  };
  document.getElementById('btn-undo-resume').onclick = function() {
    if (!prevResumeBackup) return;
    document.getElementById('master-resume').value = prevResumeBackup;
    post({ action: 'save_base_resume', text: prevResumeBackup });
    document.getElementById('resume-status').textContent = '↩️ 已恢复修改前的原版简历';
    this.style.display = 'none';
  };
  window.__BH_AIC_REWRITE_RESULT__ = function(ok, text) {
    document.getElementById('btn-ai-rewrite').disabled = false;
    if (ok && text) {
      document.getElementById('master-resume').value = text;
      post({ action: 'save_base_resume', text: text });
      document.getElementById('btn-undo-resume').style.display = 'inline-block';
      document.getElementById('resume-status').textContent = '✅ AI 已自动改写并保存为最新主简历！可直接点「生成优化版 A4 PDF」或点「撤销」恢复原稿';
    } else {
      document.getElementById('resume-status').textContent = '❌ 自动修改失败：' + text;
    }
  };

  document.getElementById('btn-ai-opt').onclick = function() {
    var resume = (document.getElementById('master-resume').value || '').trim();
    if (resume.length < 20) { document.getElementById('resume-status').textContent = '请先导入或粘贴简历（至少 20 字）'; return; }
    document.getElementById('resume-status').textContent = '⏳ AI 正在汇总高频招聘要求并诊断简历...';
    post({ action: 'optimize_resume', baseResume: resume });
  };
  document.getElementById('btn-direct-pdf').onclick = function() {
    var resume = (document.getElementById('master-resume').value || '').trim();
    if (resume.length < 15) { document.getElementById('resume-status').textContent = '请先导入、回填或粘贴简历内容后再导出 PDF'; return; }
    post({ action: 'save_base_resume', text: resume });
    document.getElementById('resume-status').textContent = '⏳ 正在将当前主简历最新内容直接排版为 A4 PDF...';
    post({ action: 'export_direct_pdf', baseResume: resume });
  };
  document.getElementById('btn-sync-prep-pdf').onclick = function() {
    var resume = (document.getElementById('master-resume').value || '').trim();
    if (resume.length < 15) { document.getElementById('resume-status').textContent = '请先导入、回填或粘贴主简历后再同步'; return; }
    post({ action: 'save_base_resume', text: resume });
    document.getElementById('resume-status').textContent = '⏳ 正在自动生成最新主简历 PDF 并打开所在文件夹...';
    post({ action: 'prepare_sync_resume_pdf', baseResume: resume });
  };
  document.querySelectorAll('.sync-plat-btn').forEach(function(btn) {
    btn.onclick = function() {
      var tab = btn.getAttribute('data-tab');
      var url = btn.getAttribute('data-url');
      if (tab && url) {
        post({ action: 'open_platform_resume_page', tab: tab, url: url });
      }
    };
  });
  document.getElementById('btn-ai-opt-pdf').onclick = function() {
    var resume = (document.getElementById('master-resume').value || '').trim();
    if (resume.length < 20) { document.getElementById('resume-status').textContent = '请先导入或粘贴简历（至少 20 字）'; return; }
    post({ action: 'save_base_resume', text: resume });
    document.getElementById('resume-status').textContent = '⏳ AI 正在按高频要求重写并生成优化版 A4 PDF...';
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

  window.__BH_RENDER_AI_CENTER__ = function(snap) {
    if (!snap) return;
    var st = snap.settings || {};
    var ai = st.ai || {};
    var amap = st.amap || {};
    aiProvider = ai.provider || 'deepseek';
    document.getElementById('ai-url').value = ai.baseUrl || 'https://api.deepseek.com';
    document.getElementById('ai-key').value = ai.apiKey || '';
    document.getElementById('ai-model').value = ai.model || 'deepseek-chat';
    document.getElementById('ai-min').value = ai.minScore || 70;
    document.getElementById('ai-pref').value = ai.preferencePrompt || '';

    document.getElementById('amap-en').checked = !!amap.enabled;
    document.getElementById('amap-key').value = amap.apiKey || '';
    document.getElementById('amap-orig').value = amap.origin || '';
    document.getElementById('amap-city').value = amap.city || '北京';
    document.getElementById('amap-mode').value = amap.mode || 'transit';
    document.getElementById('amap-km').value = amap.maxStraightKm || 25;
    document.getElementById('amap-min').value = amap.maxMinutes || 60;

    document.getElementById('jd-stat-hint').textContent = '已自动记录 ' + (snap.jdRecordedCount || 0) + ' 份岗位招聘要求 (JD)';
    var topReqs = snap.topRequirements || [];
    var chipsEl = document.getElementById('req-chips');
    chipsEl.innerHTML = topReqs.length
      ? topReqs.map(function(s) { return '<span class="skill-chip">' + esc(s.keyword) + ' <b>' + s.count + '次</b></span>'; }).join('')
      : '<span class="hint">投递岗位后会自动统计高频技能与招聘要求</span>';

    var ta = document.getElementById('master-resume');
    if (snap.savedResume && !ta.value) ta.value = snap.savedResume;
  };

  window.__BH_AIC_TEST_AI__ = function(ok, text) {
    showBox('ai-status', ok ? ('✅ 连接成功：' + text) : ('❌ 连接失败：' + text));
  };
  window.__BH_AIC_TEST_AMAP__ = function(ok, text) {
    showBox('amap-status', ok ? ('✅ ' + text) : ('❌ ' + text));
  };
  window.__BH_AIC_RESUME_SYNCED__ = function(ok, text, err) {
    var st = document.getElementById('resume-status');
    if (ok && text) {
      document.getElementById('master-resume').value = text;
      st.textContent = '✅ 已导入主简历（' + text.length + ' 字），全平台自动共用';
    } else if (err !== 'canceled') {
      st.textContent = '❌ ' + (err || '读取失败');
    } else {
      st.textContent = '';
    }
  };
  window.__BH_AIC_OPT_RESULT__ = function(ok, text) {
    document.getElementById('resume-status').textContent = ok ? '完成 ✓' : '执行失败';
    var out = document.getElementById('ai-opt-out');
    out.classList.add('show');
    out.textContent = ok ? text : ('❌ ' + text);
    document.getElementById('btn-copy-ai').style.display = ok ? 'inline-block' : 'none';
  };

  var chatHistory = [];
  var chatLog = document.getElementById('chat-log');
  var chatInput = document.getElementById('chat-input');
  var chatSendBtn = document.getElementById('btn-chat-send');

  function appendChatMsg(role, text) {
    var div = document.createElement('div');
    div.className = 'msg ' + role;
    div.textContent = text;
    if (role === 'assistant' && text && text.length > 40) {
      var bar = document.createElement('div');
      bar.className = 'msg-actions';
      var copyB = document.createElement('button');
      copyB.className = 'btn btn-ghost';
      copyB.style.cssText = 'padding:3px 8px;font-size:11px;';
      copyB.textContent = '📋 复制';
      copyB.onclick = function() {
        try { navigator.clipboard.writeText(text); copyB.textContent = '已复制 ✓'; setTimeout(function() { copyB.textContent = '📋 复制'; }, 1500); } catch (_) {}
      };
      var applyB = document.createElement('button');
      applyB.className = 'btn btn-primary';
      applyB.style.cssText = 'padding:3px 8px;font-size:11px;';
      applyB.textContent = '✅ 写入主简历框';
      applyB.onclick = function() {
        document.getElementById('master-resume').value = text;
        post({ action: 'save_base_resume', text: text });
        document.getElementById('resume-status').textContent = '✅ 已写入最新主简历并保存！直接点「📄 导出当前主简历 PDF」即可原样导出';
        applyB.textContent = '已写入 ✓';
      };
      bar.appendChild(copyB);
      bar.appendChild(applyB);
      div.appendChild(bar);
    }
    chatLog.appendChild(div);
    chatLog.scrollTop = chatLog.scrollHeight;
  }

  function sendChat(msgText) {
    var text = (msgText || chatInput.value || '').trim();
    if (!text) return;
    chatInput.value = '';
    appendChatMsg('user', text);
    chatSendBtn.disabled = true;
    chatSendBtn.textContent = '思考中...';
    var baseResume = (document.getElementById('master-resume').value || '').trim();
    post({ action: 'chat_resume', baseResume: baseResume, history: chatHistory, message: text });
    chatHistory.push({ role: 'user', content: text });
  }

  chatSendBtn.onclick = function() { sendChat(); };
  chatInput.addEventListener('keydown', function(e) { if (e.key === 'Enter') sendChat(); });
  document.querySelectorAll('.chat-quick').forEach(function(b) {
    b.onclick = function() { sendChat(b.getAttribute('data-q')); };
  });
  document.getElementById('btn-chat-clear').onclick = function() {
    chatHistory = [];
    chatLog.innerHTML = '<div class="msg assistant">对话已清空，请告诉我您想如何修改或优化简历。</div>';
  };

  window.__BH_AIC_CHAT_RESULT__ = function(ok, text) {
    chatSendBtn.disabled = false;
    chatSendBtn.textContent = '发送';
    if (ok) {
      chatHistory.push({ role: 'assistant', content: text });
      appendChatMsg('assistant', text);
    } else {
      appendChatMsg('assistant', '❌ ' + text);
    }
  };

  post({ action: 'refresh' });
</script>
</body>
</html>"#;
