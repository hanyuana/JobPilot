/// Universal real-DOM floating helper injected on the 5 additional recruitment platforms:
/// Liepin (猎聘), IGuopin (国聘), Yingjiesheng (应届生), Zhaopin (智联招聘), and 51Job (前程无忧).
///
/// Uses safe real-DOM inspection & button clicking (no fragile reverse-engineered private signatures)
/// while sharing the same outsource/Free pre-filter rules and Rust-backed AI models.
pub const MULTI_PLATFORM_HELPER_JS: &str = r#"(function() {
  if (window !== window.top) return;
  if (window.__BH_MULTI_PLATFORM_HELPER__) return;

  var host = (location.hostname || '').toLowerCase();
  var platform = null;
  if (host === 'liepin.com' || host.endsWith('.liepin.com')) {
    platform = {
      name: '猎聘',
      cardSelectors: '.job-card-pc-container,.job-list-item,[data-selector="job-card"]',
      titleSelectors: '.job-title-box,.ellipsis-1,a[href*="/job/"],a[href*="/a/"]',
      applyBtnRe: /^(立即沟通|聊一聊|投递简历|立即投递|申请职位)$/,
      doneBtnRe: /(已沟通|已投递|已申请|继续沟通)/
    };
  } else if (host === 'iguopin.com' || host.endsWith('.iguopin.com')) {
    platform = {
      name: '国聘',
      cardSelectors: '.job-item,.position-item,.job-card,.el-card',
      titleSelectors: '.job-name,.position-name,a[href*="/job/"],h3,h4',
      applyBtnRe: /^(投递简历|立即投递|立即申请|申请职位|投递)$/,
      doneBtnRe: /(已投递|已申请)/
    };
  } else if (host === 'yingjiesheng.com' || host.endsWith('.yingjiesheng.com')) {
    platform = {
      name: '应届生求职网',
      cardSelectors: '.job-item,.list-item,.search-list-item,.joblist-item',
      titleSelectors: '.job-name,.title,a[href*="/job"],h3,h4',
      applyBtnRe: /^(立即申请|申请职位|投递简历|立即投递)$/,
      doneBtnRe: /(已申请|已投递)/
    };
  } else if (host === 'zhaopin.com' || host.endsWith('.zhaopin.com')) {
    platform = {
      name: '智联招聘',
      cardSelectors: '.joblist-box__item,.positionlist__item,.jobinfo',
      titleSelectors: '.jobinfo__name,.iteminfo__line1__jobname__name,a[href*="jobdetail"]',
      applyBtnRe: /^(立即投递|投递简历|申请职位|立即沟通|打招呼)$/,
      doneBtnRe: /(已投递|已申请|已沟通)/
    };
  } else if (host === '51job.com' || host.endsWith('.51job.com')) {
    platform = {
      name: '前程无忧 51Job',
      cardSelectors: '.joblist-item,.j_joblist .e,.sensors_exposure',
      titleSelectors: '.jname,.job-name,a[href*="/job/"]',
      applyBtnRe: /^(申请职位|立即申请|投递简历|立即投递|聊一聊)$/,
      doneBtnRe: /(已申请|已投递)/
    };
  }

  if (!platform) return;
  window.__BH_MULTI_PLATFORM_HELPER__ = true;

  var OUTSOURCE_RE = /软通动力|中软国际|法本|博彦|文思海辉|东软|润和软件|诚迈科技|德科|科锐|锐仕方达|中科创达|微创软件|纬创软件|汉得信息|神州信息|神州数码|宇信科技|高伟达|中科软|佰钧成|亿达|柯莱特|华路时代|易思博|科蓝|长亮科技|信雅达|南天信息|FESCO|外企德科|万宝盛华|任仕达|中智|人力派遣|劳务派遣|外包|驻场|派驻|外派|华为OD|某大型|某知名|某互联网|free岗|freelance|兼职|短期|外聘|\d+\s*个月/i;

  var runtimeCfg = {
    customBlacklist: [],
    appliedCompanies: [],
    dailyLimit: 80,
    todayCount: 0
  };
  var dedupApplied = true;
  var autoNextPage = true;

  function normCompany(s) {
    return String(s || '')
      .replace(/股份有限公司|有限责任公司|有限公司/g, '')
      .replace(/[()（）\s]/g, '')
      .toLowerCase();
  }

  function detectCaptchaVisible() {
    var selectors = '.geetest_panel,.geetest_popup_box,.nc_wrapper,.captcha-box,[class*="captcha"],iframe[src*="captcha"],iframe[src*="geetest"]';
    var nodes = document.querySelectorAll(selectors);
    for (var i = 0; i < nodes.length; i++) {
      var rect = nodes[i].getBoundingClientRect();
      if (rect.width > 120 && rect.height > 60 && nodes[i].offsetParent !== null) {
        return true;
      }
    }
    return false;
  }

  function findNextPageButton() {
    var sels = [
      '.ant-pagination-next:not(.ant-pagination-disabled) button',
      '.ant-pagination-next:not(.ant-pagination-disabled)',
      '.btn-next:not([disabled])',
      '.pager .next:not(.disabled)',
      'a.next:not(.disabled)',
      'button[aria-label*="下一页"]:not([disabled])'
    ];
    for (var i = 0; i < sels.length; i++) {
      var el = document.querySelector(sels[i]);
      if (el && el.offsetParent !== null) return el;
    }
    var all = document.querySelectorAll('a,button,[role="button"]');
    for (var j = 0; j < all.length; j++) {
      var t = (all[j].textContent || '').trim();
      if ((t === '下一页' || t === '下页') && !all[j].disabled && !/disabled/i.test(all[j].className) && all[j].offsetParent !== null) {
        return all[j];
      }
    }
    return null;
  }

  window.__BH_SYNC_RUNTIME_CONFIG__ = function(cfg) {
    if (!cfg) return;
    runtimeCfg.customBlacklist = Array.isArray(cfg.customBlacklist) ? cfg.customBlacklist : [];
    runtimeCfg.appliedCompanies = Array.isArray(cfg.appliedCompanies) ? cfg.appliedCompanies : [];
    if (cfg.dailyLimit) runtimeCfg.dailyLimit = Number(cfg.dailyLimit) || 80;
    if (cfg.todayCount != null) runtimeCfg.todayCount = Number(cfg.todayCount) || 0;
    if (typeof window.__BH_MP_REAPPLY__ === 'function') window.__BH_MP_REAPPLY__();
  };

  var aiCallbacks = new Map();
  var aiSeq = 0;

  window.__BOSS_HELPER_MULTI_AI_RESULT__ = function(reqId, ok, text) {
    var cb = aiCallbacks.get(reqId);
    if (!cb) return;
    aiCallbacks.delete(reqId);
    cb(ok, text);
  };

  function postIpc(msg) {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(JSON.stringify(msg));
      }
    } catch (_) {}
  }

  function mountWidget() {
    if (!document.body || document.getElementById('bh-mp-root')) return;

    var style = document.createElement('style');
    style.id = 'bh-mp-style';
    style.textContent = [
      '#bh-mp-root{position:fixed;right:18px;bottom:20px;z-index:2147483640;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI","Microsoft YaHei",sans-serif;font-size:13px;color:#0f172a;}',
      '#bh-mp-fab{cursor:pointer;padding:8px 14px;border-radius:999px;border:none;background:linear-gradient(135deg,#00bebd,#0ea5e9);color:#fff;font-weight:600;box-shadow:0 6px 18px rgba(14,165,233,.35);display:flex;align-items:center;gap:6px;}',
      '#bh-mp-panel{width:320px;background:#fff;border:1px solid #e2e8f0;border-radius:12px;box-shadow:0 12px 32px rgba(15,23,42,.18);overflow:hidden;display:none;}',
      '#bh-mp-panel.open{display:block;}',
      '.bh-mp-hdr{display:flex;align-items:center;justify-content:space-between;padding:10px 12px;background:#f8fafc;border-bottom:1px solid #e2e8f0;font-weight:600;}',
      '.bh-mp-close{cursor:pointer;border:none;background:transparent;color:#64748b;font-size:16px;padding:0 4px;}',
      '.bh-mp-body{padding:10px 12px;display:flex;flex-direction:column;gap:8px;}',
      '.bh-mp-row{display:flex;align-items:center;gap:6px;flex-wrap:wrap;}',
      '.bh-mp-input{flex:1;min-width:120px;padding:5px 8px;border:1px solid #cbd5e1;border-radius:6px;font-size:12px;outline:none;}',
      '.bh-mp-input:focus{border-color:#00bebd;}',
      '.bh-mp-btn{cursor:pointer;padding:5px 10px;border-radius:6px;border:1px solid #cbd5e1;background:#fff;color:#0f172a;font-size:12px;font-weight:500;}',
      '.bh-mp-btn.primary{background:#00bebd;border-color:#00bebd;color:#fff;}',
      '.bh-mp-btn.danger{background:#ef4444;border-color:#ef4444;color:#fff;}',
      '.bh-mp-stat{font-size:12px;color:#64748b;}',
      '.bh-mp-out{max-height:170px;overflow-y:auto;padding:8px;border-radius:8px;background:#f8fafc;border:1px solid #e2e8f0;font-size:12px;line-height:1.5;white-space:pre-wrap;display:none;}',
      '.bh-mp-out.show{display:block;}',
      '.bh-mp-filtered{display:none!important;}',
      '.bh-mp-dup-badge{display:inline-block;margin-left:6px;padding:1px 6px;border-radius:999px;background:#fef3c7;color:#b45309;font-size:11px;font-weight:600;}'
    ].join('');
    (document.head || document.documentElement).appendChild(style);

    var root = document.createElement('div');
    root.id = 'bh-mp-root';

    var fab = document.createElement('button');
    fab.id = 'bh-mp-fab';
    fab.type = 'button';
    fab.textContent = '⚡ ' + platform.name + '助手';

    var panel = document.createElement('div');
    panel.id = 'bh-mp-panel';
    panel.innerHTML =
      '<div class="bh-mp-hdr"><span>⚡ BossHelper · ' + platform.name + '</span><button type="button" class="bh-mp-close" title="折叠">✕</button></div>' +
      '<div class="bh-mp-body">' +
        '<div class="bh-mp-row"><label style="display:flex;align-items:center;gap:4px;cursor:pointer;font-size:12px;"><input id="bh-mp-outsource" type="checkbox"> 屏蔽外包/Free岗</label><label style="display:flex;align-items:center;gap:4px;cursor:pointer;font-size:12px;"><input id="bh-mp-autonext" type="checkbox" checked> 自动翻页</label><span id="bh-mp-stat" class="bh-mp-stat" style="margin-left:auto;"></span></div>' +
        '<div class="bh-mp-row"><input id="bh-mp-kw" class="bh-mp-input" type="text" placeholder="标题必含词(逗号分隔,如 前端,Vue)"></div>' +
        '<div class="bh-mp-row">' +
          '<button id="bh-mp-batch" type="button" class="bh-mp-btn primary">一键批量投递</button>' +
          '<span id="bh-mp-batch-status" class="bh-mp-stat"></span>' +
        '</div>' +
        '<div class="bh-mp-row">' +
          '<button id="bh-mp-ai-score" type="button" class="bh-mp-btn">AI 匹配分析</button>' +
          '<button id="bh-mp-ai-greet" type="button" class="bh-mp-btn">AI 生成招呼语</button>' +
          '<button id="bh-mp-copy" type="button" class="bh-mp-btn" style="display:none;">复制</button>' +
        '</div>' +
        '<div id="bh-mp-out" class="bh-mp-out"></div>' +
      '</div>';

    root.appendChild(panel);
    root.appendChild(fab);
    document.body.appendChild(root);

    var closeBtn = panel.querySelector('.bh-mp-close');
    var chkOut = panel.querySelector('#bh-mp-outsource');
    var chkNext = panel.querySelector('#bh-mp-autonext');
    var kwInput = panel.querySelector('#bh-mp-kw');
    var statEl = panel.querySelector('#bh-mp-stat');
    var batchBtn = panel.querySelector('#bh-mp-batch');
    var batchStatus = panel.querySelector('#bh-mp-batch-status');
    var scoreBtn = panel.querySelector('#bh-mp-ai-score');
    var greetBtn = panel.querySelector('#bh-mp-ai-greet');
    var copyBtn = panel.querySelector('#bh-mp-copy');
    var outBox = panel.querySelector('#bh-mp-out');

    chkOut.checked = localStorage.getItem('__BH_FILTER_OUTSOURCE__') !== '0';
    chkNext.checked = localStorage.getItem('__BH_MP_AUTONEXT__') !== '0';
    autoNextPage = chkNext.checked;
    kwInput.value = localStorage.getItem('__BH_INCLUDE_KW__') || '';
    chkNext.onchange = function() {
      autoNextPage = chkNext.checked;
      localStorage.setItem('__BH_MP_AUTONEXT__', chkNext.checked ? '1' : '0');
    };

    fab.onclick = function() {
      panel.classList.add('open');
      fab.style.display = 'none';
      applyDomFilter();
    };
    closeBtn.onclick = function() {
      panel.classList.remove('open');
      fab.style.display = 'flex';
    };

    function isCardCrossPlatformDup(fullText) {
      if (!dedupApplied || !runtimeCfg.appliedCompanies.length) return false;
      var normText = normCompany(fullText);
      for (var i = 0; i < runtimeCfg.appliedCompanies.length; i++) {
        var c = runtimeCfg.appliedCompanies[i];
        if (c && c.length >= 2 && normText.indexOf(c) !== -1) return true;
      }
      return false;
    }

    function applyDomFilter() {
      var cards = document.querySelectorAll(platform.cardSelectors);
      var kws = (kwInput.value || '')
        .split(/[,，\s]+/)
        .map(function(x) { return x.trim().toLowerCase(); })
        .filter(Boolean);
      var customBl = runtimeCfg.customBlacklist || [];
      var total = cards.length;
      var hidden = 0;
      for (var i = 0; i < cards.length; i++) {
        var card = cards[i];
        var fullText = card.textContent || '';
        var lowerFull = fullText.toLowerCase();
        var titleNode = card.querySelector(platform.titleSelectors);
        var titleText = ((titleNode && titleNode.textContent) || fullText.slice(0, 120)).toLowerCase();
        var hide = false;
        if (chkOut.checked && OUTSOURCE_RE.test(fullText)) hide = true;
        if (!hide && customBl.length > 0 && customBl.some(function(b) { return b && lowerFull.indexOf(b.toLowerCase()) !== -1; })) {
          hide = true;
        }
        if (!hide && kws.length > 0 && !kws.some(function(k) { return titleText.indexOf(k) !== -1; })) {
          hide = true;
        }
        if (hide) {
          card.classList.add('bh-mp-filtered');
          hidden++;
        } else {
          card.classList.remove('bh-mp-filtered');
          var isDup = isCardCrossPlatformDup(fullText);
          card.dataset.bhCrossDup = isDup ? '1' : '0';
          var existingBadge = card.querySelector('.bh-mp-dup-badge');
          if (isDup && !existingBadge && titleNode) {
            var badge = document.createElement('span');
            badge.className = 'bh-mp-dup-badge';
            badge.textContent = '✓ 已投过';
            titleNode.appendChild(badge);
          } else if (!isDup && existingBadge) {
            existingBadge.remove();
          }
        }
      }
      statEl.textContent = total > 0 ? ('显示 ' + (total - hidden) + '/' + total) : '等待职位加载';
    }
    window.__BH_MP_REAPPLY__ = applyDomFilter;

    chkOut.onchange = function() {
      localStorage.setItem('__BH_FILTER_OUTSOURCE__', chkOut.checked ? '1' : '0');
      applyDomFilter();
    };
    kwInput.oninput = function() {
      localStorage.setItem('__BH_INCLUDE_KW__', kwInput.value.trim());
      applyDomFilter();
    };

    // Real-DOM batch apply runner with auto-pagination, daily cap, captcha auto-pause & cross-platform recording
    var running = false;
    var stopFlag = false;
    batchBtn.onclick = async function() {
      if (running) {
        stopFlag = true;
        batchBtn.textContent = '正在停止...';
        return;
      }
      var mustKws = kwInput.value.split(/[,，\s、\/]+/).map(function(s) { return s.trim(); }).filter(Boolean);
      if (mustKws.length === 0) {
        batchStatus.textContent = '请先填标题必含词再投递！';
        kwInput.style.borderColor = '#ef4444';
        kwInput.focus();
        setTimeout(function() { kwInput.style.borderColor = ''; }, 3000);
        return;
      }
      running = true;
      stopFlag = false;
      batchBtn.className = 'bh-mp-btn danger';
      batchBtn.textContent = '停止批量投递';
      var totalClicked = 0;
      var pageTurns = 0;

      while (!stopFlag) {
        if (detectCaptchaVisible()) {
          postIpc({ kind: 'boss:verification-required', message: platform.name + ' 触发安全验证，已自动暂停批量投递' });
          batchStatus.textContent = '触发验证码已暂停';
          break;
        }
        if (runtimeCfg.todayCount + totalClicked >= runtimeCfg.dailyLimit) {
          batchStatus.textContent = '已达今日上限 (' + runtimeCfg.dailyLimit + ')';
          break;
        }

        applyDomFilter();
        var candidates = [];
        var btns = document.querySelectorAll('button,a,[role="button"]');
        for (var i = 0; i < btns.length; i++) {
          var b = btns[i];
          if (root.contains(b)) continue;
          var card = b.closest(platform.cardSelectors);
          if (card && (card.classList.contains('bh-mp-filtered') || card.dataset.bhCrossDup === '1')) continue;
          if (b.offsetParent === null) continue;
          var txt = (b.textContent || '').replace(/\s+/g, '').trim();
          if (!txt || platform.doneBtnRe.test(txt)) continue;
          if (platform.applyBtnRe.test(txt)) candidates.push({ btn: b, card: card });
        }

        if (!candidates.length) {
          if (!autoNextPage || pageTurns >= 10) {
            batchStatus.textContent = totalClicked > 0 ? ('完成（共投 ' + totalClicked + '）') : '未找到可投递按钮';
            break;
          }
          var nextBtn = findNextPageButton();
          if (!nextBtn) {
            batchStatus.textContent = '已到最后一页（共投 ' + totalClicked + '）';
            break;
          }
          pageTurns++;
          batchStatus.textContent = '自动翻第 ' + (pageTurns + 1) + ' 页...';
          nextBtn.click();
          await new Promise(function(r) { setTimeout(r, 3200); });
          continue;
        }

        for (var j = 0; j < candidates.length; j++) {
          if (stopFlag) break;
          if (detectCaptchaVisible()) {
            postIpc({ kind: 'boss:verification-required', message: platform.name + ' 触发安全验证，已自动暂停批量投递' });
            stopFlag = true;
            batchStatus.textContent = '触发验证码已暂停';
            break;
          }
          if (runtimeCfg.todayCount + totalClicked >= runtimeCfg.dailyLimit) {
            stopFlag = true;
            batchStatus.textContent = '已达今日上限 (' + runtimeCfg.dailyLimit + ')';
            break;
          }
          var item = candidates[j];
          try {
            item.btn.scrollIntoView({ behavior: 'smooth', block: 'center' });
            await new Promise(function(r) { setTimeout(r, 400); });
            item.btn.click();
            totalClicked++;
            var titleNode = item.card && item.card.querySelector(platform.titleSelectors);
            var jobTitle = (titleNode && titleNode.textContent || '').replace(/✓\s*已投过/g, '').trim().slice(0, 48);
            var compNode = item.card && item.card.querySelector('[class*="company"],[class*="brand"],[class*="corp"],a[href*="company"]');
            var compName = (compNode && compNode.textContent || '').trim().slice(0, 48);
            postIpc({ kind: 'delivery:record', platform: platform.name, company: compName, jobTitle: jobTitle });
            batchStatus.textContent = '已投 ' + totalClicked + '（今日 ' + (runtimeCfg.todayCount + totalClicked) + '/' + runtimeCfg.dailyLimit + '）';
          } catch (_) {}
          if (j + 1 < candidates.length && !stopFlag) {
            var delay = 3000 + Math.floor(Math.random() * 3000);
            await new Promise(function(r) { setTimeout(r, delay); });
          }
        }

        if (stopFlag || !autoNextPage || pageTurns >= 10) break;
        var nextBtnAfter = findNextPageButton();
        if (!nextBtnAfter) break;
        pageTurns++;
        batchStatus.textContent = '本页完成，自动翻第 ' + (pageTurns + 1) + ' 页...';
        nextBtnAfter.click();
        await new Promise(function(r) { setTimeout(r, 3500); });
      }

      running = false;
      batchBtn.className = 'bh-mp-btn primary';
      batchBtn.textContent = '一键批量投递';
      if (!batchStatus.textContent) {
        batchStatus.textContent = '完成（共投 ' + totalClicked + '）';
      }
    };

    function runAi(mode) {
      var selected = (window.getSelection && window.getSelection().toString() || '').trim();
      var pageText = selected || (document.body ? document.body.innerText : '').replace(/\s+/g, ' ').trim();
      outBox.classList.add('show');
      outBox.textContent = mode === 'greet' ? 'AI 正在生成打招呼语...' : 'AI 正在分析当前岗位...';
      copyBtn.style.display = 'none';
      var reqId = 'mpai-' + (++aiSeq) + '-' + Date.now();
      aiCallbacks.set(reqId, function(ok, text) {
        outBox.textContent = ok ? text : ('❌ ' + text);
        if (ok) copyBtn.style.display = 'inline-block';
      });
      postIpc({
        kind: 'ai:quick-assist',
        requestId: reqId,
        mode: mode,
        platform: platform.name,
        pageTitle: document.title || '',
        jdText: pageText.slice(0, 4500)
      });
    }

    scoreBtn.onclick = function() { runAi('score'); };
    greetBtn.onclick = function() { runAi('greet'); };
    copyBtn.onclick = function() {
      try {
        navigator.clipboard.writeText(outBox.textContent || '');
        copyBtn.textContent = '已复制 ✓';
        setTimeout(function() { copyBtn.textContent = '复制'; }, 1500);
      } catch (_) {}
    };

    applyDomFilter();
    setInterval(applyDomFilter, 1800);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', mountWidget, { once: true });
  } else {
    mountWidget();
  }
})();"#;
