/// Lightweight native Boss直聘 automation engine (~18 KB, zero Vue/Nuxt/PDF.js bloat),
/// replacing the legacy 4.65 MB bundled `boss.js`.
///
/// Features Apple HIG / Liquid Glass toolbar + drawer UI, smart filtering (outsource/Free,
/// cross-domain guard, custom blacklist, cross-platform company dedup, salary/activity/keywords),
/// Amap commute filtering (via Rust `amap:commute`), AI job scoring & greeting, and one-click
/// AI tailored A4 PDF resume export (via Rust `ai:tailor-pdf`).
pub const NATIVE_BOSS_ENGINE_JS: &str = r#"(function() {
  if (window !== window.top) return;
  if (window.__BH_NATIVE_BOSS_ENGINE__) return;

  var host = (location.hostname || '').toLowerCase();
  if (host !== 'zhipin.com' && !host.endsWith('.zhipin.com')) return;
  var pathLower = (location.pathname || '').toLowerCase();
  if (pathLower.startsWith('/web/user') || pathLower.startsWith('/web/passport')) return;
  window.__BH_NATIVE_BOSS_ENGINE__ = true;

  var OUTSOURCE_RE = /软通动力|中软国际|法本|博彦|文思海辉|东软|润和软件|诚迈科技|德科|科锐|锐仕方达|中科创达|微创软件|纬创软件|汉得信息|神州信息|神州数码|宇信科技|高伟达|中科软|佰钧成|亿达|柯莱特|华路时代|易思博|科蓝|长亮科技|信雅达|南天信息|FESCO|外企德科|万宝盛华|任仕达|中智|人力派遣|劳务派遣|外包|驻场|派驻|外派|华为OD|某大型|某知名|某互联网|free岗|freelance|兼职|短期|外聘|\d+\s*个月/i;
  var FRONTEND_EXPECT_RE = /前端|web|h5|vue|react|angular|javascript|typescript|小程序|uniapp/i;
  var TECH_EXPECT_RE = /前端|后端|开发|工程师|架构|全栈|软件|研发|程序员|java|python|golang|\bgo\b|rust|c\+\+|c#|php|android|ios|flutter|算法|大模型|ai|测试|qa|运维|devops|dba|数据|安全|vue|react|web|node/i;
  var SOFT_WHITELIST_RE = /前端|后端|全栈|开发|研发|架构|程序员|软件|web|h5|vue|react|angular|node|typescript|javascript|小程序|uniapp|flutter|java|python|golang|\bgo\b|rust|c\+\+|c#|php|android|ios|算法|大模型|ai|测试|qa|运维|devops|dba|数据|安全|技术|工程师/i;
  var NON_TECH_TITLE_RE = /汽车美容|汽车维修|汽车销售|汽修|美容师|美发|美甲|纹绣|洗车|贴膜|打蜡|钣金|喷漆|机修|修理工|维修工|司机|货车|代驾|外卖|快递|骑手|保安|保洁|阿姨|月嫂|育儿嫂|护工|厨师|切配|洗碗|服务员|迎宾|收银|店员|导购|理货|仓管|搬运|装卸|普工|操作工|流水线|焊工|电工|木工|水电工|泥瓦|装修工|施工员|监理|造价|土建|暖通|消防员|房产中介|置业顾问|房产销售|经纪人|保险销售|贷款|催收|电销|网销|地推|招商|加盟|商务拓展|销售代表|销售专员|客服|话务|主播|带货|助播|模特|礼仪|演艺|按摩|足疗|推拿|理疗|养生|健身教练|瑜伽|舞蹈|助教|教务|招生|课程顾问|原画|主美|美术|平面设计|美工|插画|3d建模|动画师|视频剪辑|摄影|摄像|后期|文案|新媒体运营|行政|前台|文员|助理|秘书|财务|会计|出纳|审计|税务|人事|招聘专员|法务|律师|酒店前台|酒店服务|餐饮服务|护士|医生|药师|宠物美容|养殖/i;

  var CFG_KEY = '__BH_NATIVE_BOSS_CFG_V1__';
  var RESUME_KEY = '__BH_NATIVE_BASE_RESUME_V1__';

  var defaultCfg = {
    filterOutsource: true,
    filterCrossDomain: true,
    filterHeadhunter: true,
    filterInactive: true,
    dedupCrossPlatform: true,
    autoNextPage: true,
    includeKw: '',
    excludeKw: '',
    excludeCompany: '',
    minSalaryK: 0,
    delayMinSec: 3,
    delayMaxSec: 6,
    amapEnable: false,
    amapKey: '',
    amapOrigin: '',
    amapCity: '北京',
    amapMode: 'transit',
    amapMaxStraightKm: 25,
    amapMaxMinutes: 60,
    aiProvider: 'deepseek',
    aiBaseUrl: 'https://api.deepseek.com',
    aiApiKey: '',
    aiModel: 'deepseek-chat',
    aiFilterEnable: false,
    aiMinScore: 70
  };

  function loadCfg() {
    try {
      var saved = JSON.parse(localStorage.getItem(CFG_KEY) || '{}');
      return Object.assign({}, defaultCfg, saved);
    } catch (_) {
      return Object.assign({}, defaultCfg);
    }
  }

  var cfg = loadCfg();
  var runtimeCfg = {
    customBlacklist: [],
    appliedCompanies: [],
    dailyLimit: 80,
    todayCount: 0
  };

  var pendingCallbacks = new Map();
  var reqSeq = 0;

  function postIpc(msg) {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(JSON.stringify(msg));
      }
    } catch (_) {}
  }

  function callHost(kind, payload, timeoutMs) {
    return new Promise(function(resolve) {
      var id = 'nb-' + (++reqSeq) + '-' + Date.now();
      var timer = setTimeout(function() {
        pendingCallbacks.delete(id);
        resolve({ ok: false, error: '请求超时' });
      }, timeoutMs || 65000);
      pendingCallbacks.set(id, function(res) {
        clearTimeout(timer);
        resolve(res);
      });
      postIpc(Object.assign({ kind: kind, requestId: id }, payload));
    });
  }

  window.__BH_NATIVE_CALLBACK__ = function(reqId, result) {
    var cb = pendingCallbacks.get(reqId);
    if (!cb) return;
    pendingCallbacks.delete(reqId);
    cb(result);
  };

  var uiRefreshStat = null;
  window.__BH_SYNC_RUNTIME_CONFIG__ = function(rc) {
    if (!rc) return;
    runtimeCfg.customBlacklist = Array.isArray(rc.customBlacklist) ? rc.customBlacklist : [];
    runtimeCfg.appliedCompanies = Array.isArray(rc.appliedCompanies) ? rc.appliedCompanies : [];
    if (rc.dailyLimit) runtimeCfg.dailyLimit = Number(rc.dailyLimit) || 80;
    if (rc.todayCount != null) runtimeCfg.todayCount = Number(rc.todayCount) || 0;
    if (typeof uiRefreshStat === 'function') uiRefreshStat();
  };

  function formatBossResumeJson(zp) {
    if (!zp || typeof zp !== 'object') return '';
    var parts = [];
    var base = zp.geekDetailInfo || zp.baseInfo || zp.userInfo || zp;
    var name = base.name || base.geekName || '';
    var gender = base.gender === 1 ? '男' : (base.gender === 2 ? '女' : '');
    var age = base.ageDesc || base.age || '';
    var workYears = base.workYearDesc || base.yearDesc || '';
    var degree = base.degreeCategory || base.degreeName || '';
    var header = [name, gender, age, workYears, degree].filter(Boolean).join(' | ');
    if (header) parts.push('【基本信息】\n' + header);

    var expects = zp.expectList || zp.userExpectList || zp.geekExpectList || [];
    if (Array.isArray(expects) && expects.length) {
      var expLines = expects.map(function(e) {
        return [e.positionName || e.expectPosition, e.cityName || e.locationName, e.salaryDesc || ((e.lowSalary || '') + '-' + (e.highSalary || '') + 'K')].filter(Boolean).join(' · ');
      }).filter(Boolean);
      if (expLines.length) parts.push('【求职期望】\n' + expLines.join('\n'));
    }

    var adv = base.userDescription || zp.userDescription || (zp.advantage && zp.advantage.content) || zp.advantage || '';
    if (typeof adv === 'string' && adv.trim()) parts.push('【个人优势】\n' + adv.trim());

    var works = zp.workExpList || zp.geekWorkExpList || [];
    if (Array.isArray(works) && works.length) {
      var wLines = works.map(function(w) {
        var title = [w.company || w.companyName, w.positionName || w.responsibility, [w.startDate, w.endDate || '至今'].filter(Boolean).join('-')].filter(Boolean).join(' | ');
        var desc = (w.workDescription || w.performance || w.responsibilityDesc || '').trim();
        return title + (desc ? '\n' + desc : '');
      }).filter(Boolean);
      if (wLines.length) parts.push('【工作经历】\n' + wLines.join('\n\n'));
    }

    var projs = zp.projectExpList || zp.geekProjectExpList || [];
    if (Array.isArray(projs) && projs.length) {
      var pLines = projs.map(function(p) {
        var title = [p.name || p.projectName, p.roleName || p.role, [p.startDate, p.endDate || '至今'].filter(Boolean).join('-')].filter(Boolean).join(' | ');
        var desc = [p.projectDescription || p.description, p.performance].filter(Boolean).join('\n').trim();
        return title + (desc ? '\n' + desc : '');
      }).filter(Boolean);
      if (pLines.length) parts.push('【项目经历】\n' + pLines.join('\n\n'));
    }

    var edus = zp.eduExpList || zp.geekEduExpList || [];
    if (Array.isArray(edus) && edus.length) {
      var eLines = edus.map(function(e) {
        return [e.school || e.schoolName, e.major, e.degreeName || e.degree, [e.startDate, e.endDate].filter(Boolean).join('-')].filter(Boolean).join(' | ');
      }).filter(Boolean);
      if (eLines.length) parts.push('【教育背景】\n' + eLines.join('\n'));
    }
    return parts.join('\n\n').trim();
  }

  function arrayBufferToBase64(buf) {
    var bytes = new Uint8Array(buf);
    var chunk = 0x8000;
    var parts = [];
    for (var i = 0; i < bytes.length; i += chunk) {
      parts.push(String.fromCharCode.apply(null, bytes.subarray(i, i + chunk)));
    }
    return btoa(parts.join(''));
  }

  async function tryFetchBossAttachmentPdf() {
    var listUrls = [
      '/wapi/zpgeek/resume/attachment/list.json',
      '/wapi/zpgeek/geek/resume/attachment/list.json'
    ];
    for (var i = 0; i < listUrls.length; i++) {
      try {
        var r = await fetch(listUrls[i], { credentials: 'include' });
        if (!r.ok) continue;
        var j = await r.json();
        var zp = j && j.zpData;
        var list = (zp && (zp.resumeList || zp.attachmentList || zp.list)) || (Array.isArray(zp) ? zp : []);
        if (!Array.isArray(list) || !list.length) continue;
        var first = list[0];
        var dlUrl = first.downloadUrl || first.previewUrl || first.fileUrl || first.url || '';
        if (!dlUrl && first.resumeId) {
          dlUrl = '/wapi/zpgeek/resume/attachment/download?resumeId=' + encodeURIComponent(first.resumeId);
        }
        if (!dlUrl) continue;
        var pdfRes = await fetch(dlUrl, { credentials: 'include' });
        if (!pdfRes.ok) continue;
        var buf = await pdfRes.arrayBuffer();
        if (buf && buf.byteLength > 200) {
          var b64 = arrayBufferToBase64(buf);
          postIpc({
            kind: 'boss:resume-pdf-synced',
            base64Pdf: b64,
            fileName: String(first.showName || first.name || 'BOSS附件简历.pdf')
          });
          return true;
        }
      } catch (_) {}
    }
    return false;
  }

  window.__BH_APPLY_RESUME_TEXT__ = function(text) {
    if (!text) return;
    localStorage.setItem(RESUME_KEY, text);
    var ta = document.getElementById('c-resume');
    if (ta) ta.value = text;
  };

  window.__BH_FETCH_BOSS_RESUME__ = async function() {
    try {
      // 1. 优先尝试直接读取 BOSS 上传的 PDF 附件简历
      var gotPdf = await tryFetchBossAttachmentPdf();
      if (gotPdf) return;

      // 2. 其次读取 BOSS 在线简历结构化接口
      var endpoints = [
        '/wapi/zpgeek/resume/detail.json',
        '/wapi/zpgeek/resume/baseinfo.json',
        '/wapi/zpgeek/geek/get/resume.json'
      ];
      var text = '';
      for (var i = 0; i < endpoints.length; i++) {
        try {
          var res = await fetch(endpoints[i], { credentials: 'include' });
          if (!res.ok) continue;
          var json = await res.json();
          if (json && json.code === 0 && json.zpData) {
            var formatted = formatBossResumeJson(json.zpData);
            if (formatted.length >= 20) {
              text = formatted;
              break;
            }
          }
        } catch (_) {}
      }
      if (!text && /\/web\/geek\/resume/i.test(location.pathname || '')) {
        var domNode = document.querySelector('.resume-box,.user-resume-box,.resume-detail-box,.page-resume-main');
        var domText = ((domNode && domNode.innerText) || '').replace(/\n{3,}/g, '\n\n').trim();
        if (domText.length >= 20) text = domText.slice(0, 8000);
      }
      if (text && text.length >= 20) {
        window.__BH_APPLY_RESUME_TEXT__(text);
        postIpc({ kind: 'boss:resume-synced', ok: true, text: text });
      } else {
        postIpc({
          kind: 'boss:resume-synced',
          ok: false,
          text: '',
          error: '未能自动读到 BOSS 简历，请点击「📂 导入本地简历 (PDF/Word)」直接导入您电脑上的附件简历！'
        });
      }
    } catch (err) {
      postIpc({ kind: 'boss:resume-synced', ok: false, text: '', error: String(err && err.message || err) });
    }
  };

  function normCompany(s) {
    return String(s || '')
      .replace(/股份有限公司|有限责任公司|有限公司/g, '')
      .replace(/[()（）\s]/g, '')
      .toLowerCase();
  }

  // Passive cache for BOSS /wapi/ JSON job metadata (plaintext salaryDesc, brandName, goldHunter)
  var jobMetaByKey = new Map();
  function cacheJobList(list) {
    if (!Array.isArray(list)) return;
    for (var i = 0; i < list.length; i++) {
      var j = list[i];
      if (!j || !j.jobName) continue;
      var meta = {
        salaryDesc: String(j.salaryDesc || ''),
        brandName: String(j.brandName || ''),
        goldHunter: Number(j.goldHunter || 0),
        activeTimeDesc: String(j.activeTimeDesc || '')
      };
      var k1 = (String(j.jobName).trim() + '|' + meta.brandName.trim()).toLowerCase();
      jobMetaByKey.set(k1, meta);
      var k2 = String(j.jobName).trim().toLowerCase();
      if (!jobMetaByKey.has(k2)) jobMetaByKey.set(k2, meta);
    }
  }
  function lookupJobMeta(title, comp) {
    var t = String(title || '').trim().toLowerCase();
    var c = String(comp || '').trim().toLowerCase();
    if (c && jobMetaByKey.has(t + '|' + c)) return jobMetaByKey.get(t + '|' + c);
    return jobMetaByKey.get(t) || null;
  }
  try {
    var origOpen = XMLHttpRequest.prototype.open;
    var origSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.open = function(method, url) {
      this.__bhUrl = String(url || '');
      return origOpen.apply(this, arguments);
    };
    XMLHttpRequest.prototype.send = function() {
      if (this.__bhUrl && /\/wapi\/zpgeek\/(search\/joblist|pc\/recommend\/job\/list|job\/detail)/.test(this.__bhUrl)) {
        this.addEventListener('load', function() {
          try {
            var json = JSON.parse(this.responseText || '{}');
            var zp = json && json.zpData;
            if (zp && Array.isArray(zp.jobList)) cacheJobList(zp.jobList);
            if (zp && zp.jobInfo) cacheJobList([zp.jobInfo]);
          } catch (_) {}
        });
      }
      return origSend.apply(this, arguments);
    };
  } catch (_) {}
  try {
    var origFetch = window.fetch;
    if (typeof origFetch === 'function') {
      window.fetch = function(input) {
        var url = typeof input === 'string' ? input : (input && input.url) || '';
        var p = origFetch.apply(this, arguments);
        if (/\/wapi\/zpgeek\/(search\/joblist|pc\/recommend\/job\/list|job\/detail)/.test(url)) {
          p.then(function(res) {
            try {
              res.clone().json().then(function(json) {
                var zp = json && json.zpData;
                if (zp && Array.isArray(zp.jobList)) cacheJobList(zp.jobList);
                if (zp && zp.jobInfo) cacheJobList([zp.jobInfo]);
              }).catch(function() {});
            } catch (_) {}
          }).catch(function() {});
        }
        return p;
      };
    }
  } catch (_) {}

  function decodeBossSalary(raw) {
    var s = String(raw || '');
    var out = '';
    for (var i = 0; i < s.length; i++) {
      var code = s.charCodeAt(i);
      // BOSS 直聘私有字体加密：U+E031..U+E03A -> '0'..'9'
      if (code >= 0xE031 && code <= 0xE03A) {
        out += String(code - 0xE031);
      } else {
        out += s.charAt(i);
      }
    }
    return out;
  }

  function parseMinSalaryK(salaryText) {
    var decoded = decodeBossSalary(salaryText);
    var m = decoded.match(/(\d+)\s*[-~]\s*(\d+)\s*[kK]/);
    if (m) return parseInt(m[1], 10) || 0;
    var ym = decoded.match(/(\d+)\s*[-~]\s*(\d+)\s*元\s*\/\s*月/);
    if (ym) return Math.round((parseInt(ym[1], 10) || 0) / 1000);
    var dm = decoded.match(/(\d+)\s*[-~]\s*(\d+)\s*元\s*\/\s*天/);
    if (dm) return Math.max(1, Math.round(((parseInt(dm[1], 10) || 0) * 22) / 1000));
    return 0;
  }

  function detectCurrentExpectText() {
    var sels = [
      '.expect-item.active',
      '.c-expect-select .active',
      '.expect-select-filter .current-text',
      '.expect-list .active',
      '.job-expect-item.active',
      '.search-input-box input',
      'input.input[placeholder*="搜索"]'
    ];
    for (var i = 0; i < sels.length; i++) {
      var el = document.querySelector(sels[i]);
      var val = el ? (el.value || el.textContent || '').trim() : '';
      if (val && val.length >= 2 && val.length <= 40) return val;
    }
    try {
      var q = new URLSearchParams(location.search).get('query');
      if (q && q.trim().length >= 2) return q.trim();
    } catch (_) {}
    return '';
  }

  function extractExpectTokens(expectText) {
    var cleaned = String(expectText || '')
      .replace(/不限|推荐|北京|上海|广州|深圳|杭州|成都|武汉|南京|西安|苏州|全国|面议|\d+[-~]\d+k/gi, ' ')
      .trim();
    if (!cleaned) return [];
    var parts = cleaned.split(/[\s\/、,，·\-|()（）]+/).map(function(s) { return s.trim().toLowerCase(); }).filter(function(s) { return s.length >= 2; });
    return parts;
  }

  function detectCaptchaVisible() {
    var p = (location.pathname || '').toLowerCase();
    if (p.indexOf('security') !== -1 || p.indexOf('verify') !== -1) return true;
    var sels = '.geetest_panel,.geetest_popup_box,.nc_wrapper,iframe[src*="captcha"],iframe[src*="geetest"],.dialog-wrap .verify-slider';
    var nodes = document.querySelectorAll(sels);
    for (var i = 0; i < nodes.length; i++) {
      var r = nodes[i].getBoundingClientRect();
      if (r.width > 120 && r.height > 60 && nodes[i].offsetParent !== null) return true;
    }
    return false;
  }

  function getActiveDetailInfo() {
    var titleEl = document.querySelector('.job-detail-box .job-name,.job-detail-header .name,.job-detail-body .job-name,.detail-box .job-name');
    var compEl = document.querySelector('.job-detail-box .boss-info-attr,.job-detail-header .company-name,.job-detail-box .company-name,.company-info .name');
    var salEl = document.querySelector('.job-detail-header .job-salary,.job-detail-box .job-salary,.job-detail-header .salary,.job-detail-box .salary');
    var descEl = document.querySelector('.job-detail-box .desc,.job-detail-body .desc,.job-sec-text,.job-detail-section .desc');
    var addrEl = document.querySelector('.job-address-desc,.location-address,.job-detail-box .address');
    var activeEl = document.querySelector('.boss-active-time,.boss-info-attr .active-time,.job-detail-box .active-time');
    return {
      title: ((titleEl && titleEl.textContent) || '').trim(),
      company: ((compEl && compEl.textContent) || '').split(/[·•\s]+/)[0].trim(),
      salary: decodeBossSalary((salEl && salEl.textContent) || '').trim(),
      desc: ((descEl && descEl.textContent) || '').trim(),
      address: ((addrEl && addrEl.textContent) || '').trim(),
      activeTime: ((activeEl && activeEl.textContent) || '').trim()
    };
  }

  function saveModelToHost() {
    if (!cfg.aiBaseUrl || !cfg.aiApiKey || !cfg.aiModel) return;
    postIpc({
      kind: 'ai:save-model',
      provider: cfg.aiProvider,
      baseUrl: cfg.aiBaseUrl.trim(),
      apiKey: cfg.aiApiKey.trim(),
      model: cfg.aiModel.trim()
    });
  }

  function mountBossBar() {
    var container = document.querySelector('.job-search-wrapper,.job-recommend-main,.page-jobs-main,#wrap');
    if (!container || document.getElementById('bh-native-root')) return;

    var style = document.createElement('style');
    style.id = 'bh-native-style';
    style.textContent = [
      '#bh-native-root{font-family:-apple-system,BlinkMacSystemFont,"SF Pro Text","Segoe UI","Microsoft YaHei",sans-serif;max-width:1184px;margin:10px auto 12px;padding:0 12px;position:sticky;top:8px;z-index:9999;}',
      '.bh-bar{display:flex;align-items:center;flex-wrap:wrap;gap:10px;padding:10px 14px;border-radius:12px;background:rgba(255,255,255,0.92);backdrop-filter:blur(16px);border:0.5px solid rgba(0,0,0,0.09);box-shadow:0 4px 16px rgba(15,23,42,0.06);}',
      '.bh-brand{font-weight:700;font-size:14px;color:#0f172a;display:inline-flex;align-items:center;gap:6px;margin-right:4px;}',
      '.bh-dot{width:8px;height:8px;border-radius:50%;background:#00bebd;display:inline-block;}',
      '.bh-btn{cursor:pointer;border:0.5px solid rgba(0,0,0,0.12);border-radius:8px;padding:6px 12px;font-size:12.5px;font-weight:500;background:#fff;color:#1d1d1f;transition:all 150ms ease;}',
      '.bh-btn:hover{border-color:#00bebd;color:#008f8f;}',
      '.bh-btn.primary{background:#00bebd;border-color:#00bebd;color:#fff;font-weight:600;}',
      '.bh-btn.primary:hover{background:#00a6a6;color:#fff;}',
      '.bh-btn.danger{background:#ef4444;border-color:#ef4444;color:#fff;font-weight:600;}',
      '.bh-stat{font-size:12px;color:#515154;background:#f5f5f7;padding:4px 10px;border-radius:999px;}',
      '.bh-log{margin-left:auto;font-size:12px;color:#6e6e73;max-width:340px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;}',
      '.bh-drawer{display:none;margin-top:8px;border-radius:12px;background:rgba(255,255,255,0.96);border:0.5px solid rgba(0,0,0,0.09);box-shadow:0 10px 28px rgba(15,23,42,0.1);overflow:hidden;}',
      '.bh-drawer.open{display:block;}',
      '.bh-tabs{display:flex;gap:4px;padding:8px 12px;background:#f5f5f7;border-bottom:1px solid rgba(0,0,0,0.06);}',
      '.bh-tab{cursor:pointer;border:none;background:transparent;padding:5px 12px;border-radius:7px;font-size:12.5px;font-weight:500;color:#515154;}',
      '.bh-tab.active{background:#fff;color:#1d1d1f;font-weight:600;box-shadow:0 1px 3px rgba(0,0,0,0.08);}',
      '.bh-pane{display:none;padding:14px 16px;font-size:12.5px;color:#1d1d1f;}',
      '.bh-pane.active{display:block;}',
      '.bh-grid{display:grid;grid-template-columns:repeat(3,1fr);gap:10px 14px;align-items:center;}',
      '.bh-field{display:flex;flex-direction:column;gap:4px;}',
      '.bh-field label{font-size:12px;color:#6e6e73;font-weight:500;}',
      '.bh-inp,.bh-sel,.bh-txt{border:1px solid #d2d2d7;border-radius:7px;padding:6px 8px;font-size:12.5px;font-family:inherit;outline:none;background:#fff;color:#1d1d1f;}',
      '.bh-inp:focus,.bh-txt:focus{border-color:#00bebd;}',
      '.bh-txt{width:100%;min-height:110px;resize:vertical;}',
      '.bh-chk-row{display:flex;flex-wrap:wrap;gap:14px;margin-bottom:12px;}',
      '.bh-chk{display:inline-flex;align-items:center;gap:5px;cursor:pointer;user-select:none;font-size:12.5px;}',
      '.bh-card-tag{display:inline-block;margin-left:6px;padding:1px 6px;border-radius:999px;font-size:11px;font-weight:600;}',
      '.bh-card-tag.skip{background:#f1f5f9;color:#64748b;}',
      '.bh-card-tag.ok{background:#dcfce7;color:#15803d;}'
    ].join('');
    (document.head || document.documentElement).appendChild(style);

    var root = document.createElement('div');
    root.id = 'bh-native-root';
    root.innerHTML =
      '<div class="bh-bar">' +
        '<span class="bh-brand"><span class="bh-dot"></span>BossHelper</span>' +
        '<button type="button" id="bh-run-btn" class="bh-btn primary">▶ 开始自动投递</button>' +
        '<input type="text" id="bh-quick-inc" class="bh-inp" style="width:190px;padding:5px 8px;" placeholder="必填目标词: 如 前端,Vue,React" title="职位标题必须包含此处任一词（逗号分隔），彻底防止误投无关岗位">' +
        '<button type="button" id="bh-pdf-btn" class="bh-btn">📄 定制当前岗位 PDF 简历</button>' +
        '<button type="button" id="bh-cfg-btn" class="bh-btn">⚙ 筛选 / 高德 / AI / 简历</button>' +
        '<span class="bh-stat" id="bh-stat-pill">已投 0 · 跳过 0</span>' +
        '<span class="bh-log" id="bh-log-line">极速原生引擎就绪</span>' +
      '</div>' +
      '<div class="bh-drawer" id="bh-drawer">' +
        '<div class="bh-tabs">' +
          '<button type="button" class="bh-tab active" data-p="filter">筛选规则</button>' +
          '<button type="button" class="bh-tab" data-p="amap">高德地图通勤</button>' +
          '<button type="button" class="bh-tab" data-p="ai">AI 模型与筛选</button>' +
          '<button type="button" class="bh-tab" data-p="resume">我的原始简历 (PDF 定制)</button>' +
        '</div>' +
        '<div class="bh-pane active" data-pane="filter">' +
          '<div class="bh-chk-row">' +
            '<label class="bh-chk"><input type="checkbox" id="c-outsource"> 屏蔽外包/Free岗</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-cross"> 防跨行业误投</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-hunter"> 过滤猎头</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-inactive"> 过滤不活跃Boss</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-dedup"> 跨平台同公司去重</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-autonext"> 自动翻页续投</label>' +
          '</div>' +
          '<div class="bh-grid">' +
            '<div class="bh-field"><label>标题必含词（逗号分隔）</label><input class="bh-inp" id="c-inc" placeholder="如 前端,Vue,React"></div>' +
            '<div class="bh-field"><label>标题排除词（逗号分隔）</label><input class="bh-inp" id="c-exc" placeholder="如 实习,驻场,销售"></div>' +
            '<div class="bh-field"><label>公司排除词（逗号分隔）</label><input class="bh-inp" id="c-comp" placeholder="如 某外包公司"></div>' +
            '<div class="bh-field"><label>最低月薪下限 (K，0为不限)</label><input class="bh-inp" type="number" id="c-sal" min="0" max="200"></div>' +
            '<div class="bh-field"><label>投递最短间隔 (秒)</label><input class="bh-inp" type="number" id="c-dmin" min="2" max="60"></div>' +
            '<div class="bh-field"><label>投递最长间隔 (秒)</label><input class="bh-inp" type="number" id="c-dmax" min="3" max="120"></div>' +
          '</div>' +
        '</div>' +
        '<div class="bh-pane" data-pane="amap">' +
          '<div class="bh-chk-row"><label class="bh-chk"><input type="checkbox" id="c-amap-en"> 启用高德地图通勤距离/时间筛选</label></div>' +
          '<div class="bh-grid">' +
            '<div class="bh-field"><label>高德 Web 服务 Key</label><input class="bh-inp" id="c-amap-key" placeholder="在高德开放平台申请"></div>' +
            '<div class="bh-field"><label>居住地（地址或 经度,纬度）</label><input class="bh-inp" id="c-amap-orig" placeholder="如 北京市朝阳区望京SOHO"></div>' +
            '<div class="bh-field"><label>所在城市</label><input class="bh-inp" id="c-amap-city" placeholder="如 北京"></div>' +
            '<div class="bh-field"><label>通勤方式</label><select class="bh-sel" id="c-amap-mode"><option value="transit">公交地铁</option><option value="driving">驾车</option><option value="straight">仅直线距离</option></select></div>' +
            '<div class="bh-field"><label>最大直线距离 (公里)</label><input class="bh-inp" type="number" id="c-amap-km" min="1" max="200"></div>' +
            '<div class="bh-field"><label>最大通勤时间 (分钟)</label><input class="bh-inp" type="number" id="c-amap-min" min="5" max="300"></div>' +
          '</div>' +
        '</div>' +
        '<div class="bh-pane" data-pane="ai">' +
          '<div class="bh-chk-row">' +
            '<label class="bh-chk"><input type="checkbox" id="c-ai-en"> 启用 AI 岗位匹配筛选</label>' +
            '<button type="button" class="bh-btn" id="p-ds">DeepSeek预设</button>' +
            '<button type="button" class="bh-btn" id="p-db">豆包预设</button>' +
            '<button type="button" class="bh-btn" id="p-ol">本地Ollama</button>' +
            '<button type="button" class="bh-btn primary" id="p-test-ai">🔌 测试连接</button>' +
          '</div>' +
          '<div class="bh-grid">' +
            '<div class="bh-field"><label>API 接口地址 (Base URL)</label><input class="bh-inp" id="c-ai-url"></div>' +
            '<div class="bh-field"><label>API Key</label><input class="bh-inp" type="password" id="c-ai-key" placeholder="sk-..."></div>' +
            '<div class="bh-field"><label>模型名 (Model)</label><input class="bh-inp" id="c-ai-model"></div>' +
            '<div class="bh-field"><label>AI 最低通过分数 (0-100)</label><input class="bh-inp" type="number" id="c-ai-score" min="1" max="100"></div>' +
          '</div>' +
        '</div>' +
        '<div class="bh-pane" data-pane="resume">' +
          '<div class="bh-chk-row"><button type="button" class="bh-btn primary" id="p-sync-resume">🔄 读取 BOSS 简历</button><button type="button" class="bh-btn" id="p-import-resume">📂 导入本地 PDF/Word 简历</button><span style="font-size:12px;color:#6e6e73;">自动与仪表盘同步</span></div>' +
          '<div class="bh-field"><label>原始简历正文（本地安全存储，点击顶部“定制当前岗位 PDF 简历”时由 AI 严格基于真实经历生成 A4 PDF）</label>' +
          '<textarea class="bh-txt" id="c-resume" placeholder="点击上方读取 BOSS 简历或导入本地 PDF/Word 简历..."></textarea></div>' +
        '</div>' +
      '</div>';

    container.insertBefore(root, container.firstChild);

    var $ = function(sel) { return root.querySelector(sel); };
    var runBtn = $('#bh-run-btn');
    var pdfBtn = $('#bh-pdf-btn');
    var cfgBtn = $('#bh-cfg-btn');
    var drawer = $('#bh-drawer');
    var statPill = $('#bh-stat-pill');
    var logLine = $('#bh-log-line');

    function setLog(msg) { logLine.textContent = msg; }

    cfgBtn.onclick = function() { drawer.classList.toggle('open'); };
    root.querySelectorAll('.bh-tab').forEach(function(tab) {
      tab.onclick = function() {
        var target = tab.getAttribute('data-p');
        root.querySelectorAll('.bh-tab').forEach(function(t) { t.classList.toggle('active', t === tab); });
        root.querySelectorAll('.bh-pane').forEach(function(p) { p.classList.toggle('active', p.getAttribute('data-pane') === target); });
      };
    });

    // Hydrate form inputs
    $('#c-outsource').checked = cfg.filterOutsource;
    $('#c-cross').checked = cfg.filterCrossDomain;
    $('#c-hunter').checked = cfg.filterHeadhunter;
    $('#c-inactive').checked = cfg.filterInactive;
    $('#c-dedup').checked = cfg.dedupCrossPlatform;
    $('#c-autonext').checked = cfg.autoNextPage;
    $('#c-inc').value = cfg.includeKw;
    $('#bh-quick-inc').value = cfg.includeKw;
    $('#bh-quick-inc').addEventListener('input', function() {
      $('#c-inc').value = $('#bh-quick-inc').value;
      syncCfgFromUi();
    });
    $('#c-inc').addEventListener('input', function() {
      $('#bh-quick-inc').value = $('#c-inc').value;
    });
    $('#c-exc').value = cfg.excludeKw;
    $('#c-comp').value = cfg.excludeCompany;
    $('#c-sal').value = cfg.minSalaryK;
    $('#c-dmin').value = cfg.delayMinSec;
    $('#c-dmax').value = cfg.delayMaxSec;
    $('#c-amap-en').checked = cfg.amapEnable;
    $('#c-amap-key').value = cfg.amapKey;
    $('#c-amap-orig').value = cfg.amapOrigin;
    $('#c-amap-city').value = cfg.amapCity;
    $('#c-amap-mode').value = cfg.amapMode;
    $('#c-amap-km').value = cfg.amapMaxStraightKm;
    $('#c-amap-min').value = cfg.amapMaxMinutes;
    $('#c-ai-en').checked = cfg.aiFilterEnable;
    $('#c-ai-url').value = cfg.aiBaseUrl;
    $('#c-ai-key').value = cfg.aiApiKey;
    $('#c-ai-model').value = cfg.aiModel;
    $('#c-ai-score').value = cfg.aiMinScore;
    $('#c-resume').value = localStorage.getItem(RESUME_KEY) || '';

    function syncCfgFromUi() {
      cfg.filterOutsource = $('#c-outsource').checked;
      cfg.filterCrossDomain = $('#c-cross').checked;
      cfg.filterHeadhunter = $('#c-hunter').checked;
      cfg.filterInactive = $('#c-inactive').checked;
      cfg.dedupCrossPlatform = $('#c-dedup').checked;
      cfg.autoNextPage = $('#c-autonext').checked;
      cfg.includeKw = $('#c-inc').value.trim();
      cfg.excludeKw = $('#c-exc').value.trim();
      cfg.excludeCompany = $('#c-comp').value.trim();
      cfg.minSalaryK = parseInt($('#c-sal').value, 10) || 0;
      cfg.delayMinSec = Math.max(2, parseInt($('#c-dmin').value, 10) || 3);
      cfg.delayMaxSec = Math.max(cfg.delayMinSec, parseInt($('#c-dmax').value, 10) || 6);
      cfg.amapEnable = $('#c-amap-en').checked;
      cfg.amapKey = $('#c-amap-key').value.trim();
      cfg.amapOrigin = $('#c-amap-orig').value.trim();
      cfg.amapCity = $('#c-amap-city').value.trim() || '北京';
      cfg.amapMode = $('#c-amap-mode').value || 'transit';
      cfg.amapMaxStraightKm = parseInt($('#c-amap-km').value, 10) || 25;
      cfg.amapMaxMinutes = parseInt($('#c-amap-min').value, 10) || 60;
      cfg.aiFilterEnable = $('#c-ai-en').checked;
      cfg.aiBaseUrl = $('#c-ai-url').value.trim();
      cfg.aiApiKey = $('#c-ai-key').value.trim();
      cfg.aiModel = $('#c-ai-model').value.trim();
      cfg.aiMinScore = parseInt($('#c-ai-score').value, 10) || 70;
      localStorage.setItem(CFG_KEY, JSON.stringify(cfg));
      localStorage.setItem(RESUME_KEY, $('#c-resume').value || '');
      saveModelToHost();
    }

    drawer.addEventListener('change', syncCfgFromUi);
    drawer.addEventListener('input', syncCfgFromUi);
    $('#c-resume').addEventListener('blur', syncCfgFromUi);
    saveModelToHost();

    $('#p-sync-resume').onclick = async function() {
      var btn = $('#p-sync-resume');
      btn.disabled = true;
      btn.textContent = '⏳ 正在读取...';
      setLog('正在从 BOSS 直聘读取简历...');
      await window.__BH_FETCH_BOSS_RESUME__();
      btn.disabled = false;
      btn.textContent = '🔄 读取 BOSS 简历';
    };
    $('#p-import-resume').onclick = function() {
      setLog('请选择本地 PDF / DOCX / TXT 附件简历...');
      postIpc({ kind: 'resume:import-local' });
    };

    $('#p-test-ai').onclick = async function() {
      syncCfgFromUi();
      if (!cfg.aiApiKey && cfg.aiProvider !== 'ollama') {
        setLog('⚠️ 请先填写 API Key 再测试连接');
        return;
      }
      var btn = $('#p-test-ai');
      btn.disabled = true;
      btn.textContent = '⏳ 测试中...';
      setLog('正在测试 AI 模型连接：' + cfg.aiModel);
      var res = await callHost('ai:quick-assist', {
        mode: 'score',
        platform: '连接测试',
        pageTitle: '前端开发工程师',
        jdText: '熟悉 Vue/React/TypeScript，负责 Web 前端开发。'
      }, 25000);
      btn.disabled = false;
      btn.textContent = '🔌 测试连接';
      if (res && res.ok) {
        setLog('✅ AI 连接正常：' + String(res.text || '').replace(/\s+/g, ' ').slice(0, 48));
      } else {
        setLog('❌ AI 连接失败：' + ((res && (res.text || res.error)) || '请检查地址与 Key'));
      }
    };

    $('#p-ds').onclick = function() {
      cfg.aiProvider = 'deepseek';
      $('#c-ai-url').value = 'https://api.deepseek.com';
      $('#c-ai-model').value = 'deepseek-chat';
      syncCfgFromUi();
      setLog('已切换 DeepSeek 预设 (deepseek-chat)');
    };
    $('#p-db').onclick = function() {
      cfg.aiProvider = 'doubao';
      $('#c-ai-url').value = 'https://ark.cn-beijing.volces.com/api/v3';
      $('#c-ai-model').value = 'doubao-seed-2-0-lite-260215';
      syncCfgFromUi();
      setLog('已切换豆包方舟预设');
    };
    $('#p-ol').onclick = function() {
      cfg.aiProvider = 'ollama';
      $('#c-ai-url').value = 'http://127.0.0.1:11434/v1';
      $('#c-ai-model').value = 'qwen2.5:7b';
      syncCfgFromUi();
      setLog('已切换本地 Ollama 预设');
    };

    // One-click AI Tailored A4 PDF Resume
    pdfBtn.onclick = async function() {
      syncCfgFromUi();
      var baseResume = ($('#c-resume').value || '').trim();
      if (baseResume.length < 20) {
        drawer.classList.add('open');
        root.querySelector('.bh-tab[data-p="resume"]').click();
        setLog('请先在“我的原始简历”标签页粘贴您的简历内容');
        return;
      }
      var detail = getActiveDetailInfo();
      if (!detail.desc || detail.desc.length < 10) {
        setLog('请先在左侧点击选中一个岗位以加载职位描述');
        return;
      }
      pdfBtn.disabled = true;
      pdfBtn.textContent = '⏳ AI 正在定制并生成 PDF...';
      setLog('正在为 ' + (detail.company || '目标公司') + ' · ' + detail.title + ' 定制简历...');
      var res = await callHost('ai:tailor-pdf', {
        company: detail.company,
        jobTitle: detail.title,
        jdText: detail.desc,
        baseResume: baseResume
      }, 120000);
      pdfBtn.disabled = false;
      pdfBtn.textContent = '📄 定制当前岗位 PDF 简历';
      if (res && res.success) {
        setLog('✅ 定制 PDF 已保存：' + (res.filePath || '成功'));
      } else if (res && res.canceled) {
        setLog('已取消保存 PDF');
      } else {
        setLog('❌ 定制简历失败：' + ((res && res.error) || '未知错误'));
      }
    };

    // Real-DOM Auto-Delivery Loop
    var running = false;
    var stopFlag = false;
    var sentCount = 0;
    var skipCount = 0;
    var deliveredCards = new WeakSet();
    var roundVisited = new WeakSet();

    function updateStatPill() {
      var today = Math.max(runtimeCfg.todayCount || 0, sentCount);
      var lim = runtimeCfg.dailyLimit || 80;
      statPill.textContent = '今日已投 ' + today + '/' + lim + ' · 本轮 ' + sentCount + ' · 跳过 ' + skipCount;
    }
    uiRefreshStat = updateStatPill;
    updateStatPill();

    function findBossNextPageBtn() {
      var sels = [
        '.options-pages a:not(.disabled) .ui-icon-arrow-right',
        '.options-pages .next:not(.disabled)',
        '.pagination-area .next:not(.disabled)',
        'a.next:not(.disabled)'
      ];
      for (var i = 0; i < sels.length; i++) {
        var el = document.querySelector(sels[i]);
        if (el && el.offsetParent !== null) {
          return el.closest('a,button') || el;
        }
      }
      return null;
    }

    function scrollJobListDown(cards) {
      var containers = document.querySelectorAll('.rec-job-list,.job-list-container,.search-job-result,.job-list-box');
      for (var i = 0; i < containers.length; i++) {
        try { containers[i].scrollTop = containers[i].scrollHeight; } catch (_) {}
      }
      if (cards && cards.length > 0) {
        try { cards[cards.length - 1].scrollIntoView({ behavior: 'smooth', block: 'end' }); } catch (_) {}
      }
      window.scrollTo({ top: document.body.scrollHeight, behavior: 'smooth' });
    }

    function triggerNextRoundFeed() {
      // 优先点击“推荐/最新”或“搜索”按钮刷新下一批职位（不刷新整页，保留自动投递状态）
      var searchBtn = document.querySelector('.search-btn,button.btn-search,.job-search-box .search-btn');
      if (searchBtn && searchBtn.offsetParent !== null) {
        searchBtn.click();
        return '搜索刷新';
      }
      var tabBtns = Array.from(document.querySelectorAll('.c-expect-select .expect-item,.expect-list .expect-item,.recommend-tab-item'));
      var otherTab = tabBtns.find(function(b) { return b.offsetParent !== null && !b.classList.contains('active'); });
      if (otherTab) {
        otherTab.click();
        return '切换期望/推荐';
      }
      var activeTab = tabBtns.find(function(b) { return b.offsetParent !== null && b.classList.contains('active'); });
      if (activeTab) {
        activeTab.click();
        return '刷新当前期望';
      }
      return null;
    }

    function markCard(card, ok, reason) {
      var titleEl = card.querySelector('.job-name,.job-title');
      if (!titleEl) return;
      var old = titleEl.querySelector('.bh-card-tag');
      if (old) old.remove();
      var tag = document.createElement('span');
      tag.className = 'bh-card-tag ' + (ok ? 'ok' : 'skip');
      tag.textContent = reason;
      titleEl.appendChild(tag);
    }

    var FUZZY_SYNONYMS = [
      { test: /前端|web|h5|vue|react|angular|小程序|uniapp/i, add: ['前端', 'web', 'h5', 'vue', 'react', 'angular', 'typescript', 'javascript', '小程序', 'uniapp', '跨端', 'node', '全栈'] },
      { test: /后端|服务端|java|golang|python|php|rust/i, add: ['后端', '服务端', 'java', 'golang', 'python', 'php', 'rust', 'node', '微服务', '全栈'] },
      { test: /全栈/i, add: ['全栈', '前端', '后端', 'node', 'vue', 'react'] },
      { test: /测试|qa|测开/i, add: ['测试', 'qa', '测开', '自动化'] },
      { test: /运维|devops|sre/i, add: ['运维', 'devops', 'sre', '云原生'] },
      { test: /算法|大模型|ai|llm|机器学习/i, add: ['算法', 'ai', '大模型', 'llm', 'agent', '人工智能', 'nlp', 'cv'] },
      { test: /产品/i, add: ['产品', 'pm'] },
      { test: /设计|ui|ux/i, add: ['ui', 'ux', '交互', '视觉', '设计'] }
    ];

    function expandFuzzyKeywords(raw) {
      var base = String(raw || '').split(/[,，\s、\/]+/).map(function(s) { return s.trim().toLowerCase(); }).filter(Boolean);
      var set = new Set();
      base.forEach(function(item) {
        set.add(item);
        // 剥离常见岗位后缀，如 "前端开发" -> "前端"、"Java开发工程师" -> "java"
        var core = item.replace(/(开发工程师|研发工程师|工程师|开发|研发|专家|架构师|经理|主管|专员|实习生)$/g, '').trim();
        if (core.length >= 2) set.add(core);
        FUZZY_SYNONYMS.forEach(function(group) {
          if (group.test.test(item) || (core && group.test.test(core))) {
            group.add.forEach(function(w) { set.add(w); });
          }
        });
      });
      return Array.from(set);
    }

    function checkPreFilter(title, company, salary, fullText) {
      var cleanTitle = String(title || '').trim();
      var lowerTitle = cleanTitle.toLowerCase();
      var lowerAll = (cleanTitle + ' ' + company + ' ' + fullText).toLowerCase();

      if (!cleanTitle || cleanTitle.length < 2) {
        return '标题无效';
      }
      if (cfg.filterOutsource && OUTSOURCE_RE.test(cleanTitle + ' ' + company + ' ' + String(fullText || '').slice(0, 260))) {
        return '外包/Free岗';
      }
      var customBl = runtimeCfg.customBlacklist || [];
      if (customBl.some(function(b) { return b && lowerAll.indexOf(String(b).toLowerCase()) !== -1; })) {
        return '自定义黑名单';
      }
      if (cfg.filterHeadhunter && /猎头/.test(fullText)) {
        return '猎头岗';
      }
      if (cfg.dedupCrossPlatform && company) {
        var normC = normCompany(company);
        if (normC.length >= 2 && runtimeCfg.appliedCompanies.indexOf(normC) !== -1) {
          return '已投过(跨平台)';
        }
      }

      // Layer 1: 智能模糊匹配（输入"前端开发"自动兼容 前端/Web/Vue/React/H5/小程序/前端工程师 等）
      var rawInc = (cfg.includeKw || '').trim();
      if (rawInc.length > 0) {
        if (cfg.filterCrossDomain && NON_TECH_TITLE_RE.test(cleanTitle) && !SOFT_WHITELIST_RE.test(cleanTitle)) {
          return '跨行业无关';
        }
        var fuzzyKws = expandFuzzyKeywords(rawInc);
        // 标题或卡片前段标签模糊命中任一词即通过
        var matchHaystack = (cleanTitle + ' ' + String(fullText || '').slice(0, 160)).toLowerCase();
        if (!fuzzyKws.some(function(k) { return matchHaystack.indexOf(k) !== -1; })) {
          return '非目标方向';
        }
      } else if (cfg.filterCrossDomain) {
        var ex = detectCurrentExpectText();
        if (!ex || TECH_EXPECT_RE.test(ex)) {
          if (NON_TECH_TITLE_RE.test(cleanTitle) || !SOFT_WHITELIST_RE.test(cleanTitle)) {
            return '跨行业无关';
          }
        } else {
          var tokens = expandFuzzyKeywords(ex);
          if (tokens.length > 0 && !tokens.some(function(t) { return lowerTitle.indexOf(t) !== -1; })) {
            return '与期望不符';
          }
        }
      }

      var excList = (cfg.excludeKw || '').split(/[,，\s]+/).map(function(s) { return s.trim().toLowerCase(); }).filter(Boolean);
      if (excList.some(function(k) { return lowerTitle.indexOf(k) !== -1; })) {
        return '标题排除';
      }
      var compExc = (cfg.excludeCompany || '').split(/[,，\s]+/).map(function(s) { return s.trim().toLowerCase(); }).filter(Boolean);
      if (compExc.some(function(k) { return company.toLowerCase().indexOf(k) !== -1; })) {
        return '公司排除';
      }
      if (cfg.minSalaryK > 0) {
        var minK = parseMinSalaryK(salary);
        if (minK > 0 && minK < cfg.minSalaryK) return '薪资低于' + cfg.minSalaryK + 'K';
      }
      return null;
    }

    function sleepInterruptible(ms) {
      return new Promise(function(resolve) {
        var elapsed = 0;
        var step = 120;
        var timer = setInterval(function() {
          elapsed += step;
          if (stopFlag || elapsed >= ms) {
            clearInterval(timer);
            resolve();
          }
        }, step);
      });
    }

    function requestStop(reason) {
      if (!running) return;
      stopFlag = true;
      runBtn.textContent = '⏹ 正在停止...';
      setLog(reason || '⏹ 已手动停止自动投递');
    }

    document.addEventListener('keydown', function(e) {
      if (e.key === 'Escape' && running) {
        requestStop('⏹ 已按 Esc 紧急停止投递');
      }
    });

    runBtn.onclick = async function() {
      if (running) {
        requestStop('⏹ 已手动停止自动投递');
        return;
      }
      syncCfgFromUi();
      var incCheck = (cfg.includeKw || '').split(/[,，\s、\/]+/).map(function(s) { return s.trim(); }).filter(Boolean);
      var detectedExpect = detectCurrentExpectText();
      if (incCheck.length === 0 && !detectedExpect) {
        setLog('⚠️ 为防误投，请先在顶部输入目标岗位词（如 前端,Vue,React）！');
        var qInp = $('#bh-quick-inc');
        if (qInp) {
          qInp.style.borderColor = '#ef4444';
          qInp.focus();
          setTimeout(function() { qInp.style.borderColor = ''; }, 3000);
        }
        return;
      }
      running = true;
      stopFlag = false;
      roundVisited = new WeakSet();
      runBtn.className = 'bh-btn danger';
      runBtn.textContent = '⏹ 停止投递 (Esc)';
      setLog(incCheck.length > 0 ? ('已锁定目标词：' + incCheck.join('/')) : ('已按期望保护启动：' + detectedExpect));

      var noNewRounds = 0;
      var autoRound = 1;
      while (!stopFlag) {
        if (detectCaptchaVisible()) {
          postIpc({ kind: 'boss:verification-required', message: 'BOSS 直聘触发安全验证，请手动完成后继续' });
          setLog('⚠️ 触发安全验证已暂停');
          break;
        }
        if (Math.max(runtimeCfg.todayCount, sentCount) >= runtimeCfg.dailyLimit) {
          setLog('✅ 已达到今日单平台投递上限 (' + runtimeCfg.dailyLimit + ')');
          break;
        }

        var cards = Array.from(document.querySelectorAll('.job-card-wrapper,.job-card-box,.rec-job-list > li,.job-list-box > li'));
        var nextCard = cards.find(function(c) { return !deliveredCards.has(c) && !roundVisited.has(c) && c.offsetParent !== null; });

        if (!nextCard) {
          if (!cfg.autoNextPage) {
            setLog('本轮职位已全部处理完毕');
            break;
          }
          var nextBtn = findBossNextPageBtn();
          if (nextBtn) {
            noNewRounds = 0;
            setLog('📄 正在自动翻下一页...');
            nextBtn.click();
            await sleepInterruptible(3000);
            continue;
          }
          if (noNewRounds < 3) {
            noNewRounds++;
            setLog('正在滚动加载更多职位 (' + noNewRounds + '/3)...');
            scrollJobListDown(cards);
            await sleepInterruptible(2200);
            continue;
          }
          // 连续滚动无新职位 -> 自动刷新/切换开启下一轮（最多连续 5 轮防死循环）
          if (autoRound >= 5) {
            setLog('已完成 5 轮自动扫描，暂未发现更多新岗位');
            break;
          }
          var actionLabel = triggerNextRoundFeed();
          if (!actionLabel) {
            setLog('本轮职位已全部处理完毕（可切换搜索词后继续）');
            break;
          }
          autoRound++;
          noNewRounds = 0;
          roundVisited = new WeakSet();
          setLog('🔄 第 ' + autoRound + ' 轮：已通过「' + actionLabel + '」加载下一批职位...');
          window.scrollTo({ top: 0, behavior: 'smooth' });
          await sleepInterruptible(3200);
          continue;
        }

        noNewRounds = 0;
        roundVisited.add(nextCard);
        var titleText = ((nextCard.querySelector('.job-name,.job-title') || {}).textContent || '').trim();
        var compText = ((nextCard.querySelector('.boss-name,.company-name,.brand-name,.job-card-footer .boss-name') || {}).textContent || '').trim();
        var salText = decodeBossSalary((nextCard.querySelector('.job-salary,.salary') || {}).textContent || '').trim();
        var fullText = (nextCard.textContent || '').trim();
        var meta = lookupJobMeta(titleText, compText);
        if (meta) {
          if (meta.salaryDesc) salText = decodeBossSalary(meta.salaryDesc);
          if (meta.brandName && !compText) compText = meta.brandName;
          if (cfg.filterHeadhunter && meta.goldHunter === 1) {
            skipCount++;
            markCard(nextCard, false, '跳过:猎头岗');
            updateStatPill();
            continue;
          }
        }
        if (cfg.filterHeadhunter && nextCard.querySelector('[class*="hunter"],[class*="headhunter"]')) {
          skipCount++;
          markCard(nextCard, false, '跳过:猎头岗');
          updateStatPill();
          continue;
        }

        var preSkip = checkPreFilter(titleText, compText, salText, fullText);
        if (preSkip) {
          skipCount++;
          markCard(nextCard, false, '跳过:' + preSkip);
          updateStatPill();
          continue;
        }

        // Click card to load right-side detail panel
        nextCard.scrollIntoView({ behavior: 'smooth', block: 'center' });
        nextCard.click();
        setLog('查看详情：' + titleText);
        await sleepInterruptible(1100);
        if (stopFlag) break;

        if (detectCaptchaVisible()) {
          postIpc({ kind: 'boss:verification-required', message: 'BOSS 直聘触发安全验证，请手动完成后继续' });
          setLog('⚠️ 触发安全验证已暂停');
          break;
        }

        var detail = getActiveDetailInfo();
        // Layer 3: 右侧详情页真实标题 + 真实薪资二次校验
        var realTitle = detail.title || titleText;
        var realSalary = detail.salary || salText;
        var detailSkip = checkPreFilter(realTitle, detail.company || compText, realSalary, fullText + ' ' + detail.desc.slice(0, 300));
        if (detailSkip) {
          skipCount++;
          markCard(nextCard, false, '拦截:' + detailSkip);
          updateStatPill();
          continue;
        }
        var chatBtn = document.querySelector('.job-detail-box .op-btn-chat,.job-detail-header .btn-startchat,a.op-btn-chat');
        var chatTxt = ((chatBtn && chatBtn.textContent) || '').trim();
        if (!chatBtn || /继续沟通/.test(chatTxt)) {
          deliveredCards.add(nextCard);
          skipCount++;
          markCard(nextCard, false, '已沟通');
          updateStatPill();
          continue;
        }

        if (cfg.filterInactive && /本月活跃|半年前|较久|年前/.test(detail.activeTime)) {
          skipCount++;
          markCard(nextCard, false, '不活跃');
          updateStatPill();
          continue;
        }

        // Amap commute check via Rust backend
        if (cfg.amapEnable && cfg.amapKey && cfg.amapOrigin && detail.address) {
          setLog('高德测算通勤：' + detail.address);
          var amapRes = await callHost('amap:commute', {
            apiKey: cfg.amapKey,
            origin: cfg.amapOrigin,
            destination: detail.address,
            city: cfg.amapCity,
            mode: cfg.amapMode
          }, 15000);
          if (amapRes && amapRes.ok) {
            if (amapRes.straightKm != null && amapRes.straightKm > cfg.amapMaxStraightKm) {
              skipCount++;
              markCard(nextCard, false, '距离' + amapRes.straightKm + 'km超限');
              updateStatPill();
              continue;
            }
            if (amapRes.commuteMinutes != null && amapRes.commuteMinutes > cfg.amapMaxMinutes) {
              skipCount++;
              markCard(nextCard, false, '通勤' + amapRes.commuteMinutes + '分超限');
              updateStatPill();
              continue;
            }
          }
        }

        // AI screening via Rust backend
        if (cfg.aiFilterEnable && detail.desc) {
          setLog('AI 评估匹配度：' + titleText);
          var aiRes = await callHost('ai:quick-assist', {
            mode: 'score',
            platform: 'BOSS 直聘',
            pageTitle: titleText + ' - ' + (detail.company || compText),
            jdText: detail.desc
          }, 45000);
          if (aiRes && aiRes.ok && aiRes.text) {
            var scoreMatch = aiRes.text.match(/(\d{1,3})\s*分/);
            var score = scoreMatch ? parseInt(scoreMatch[1], 10) : 75;
            if (score < cfg.aiMinScore) {
              skipCount++;
              markCard(nextCard, false, 'AI ' + score + '分跳过');
              updateStatPill();
              continue;
            }
          }
        }

        // Click "立即沟通"
        chatBtn.click();
        deliveredCards.add(nextCard);
        sentCount++;
        markCard(nextCard, true, '✓ 已投递');
        updateStatPill();
        var recordedCompany = (meta && meta.brandName) || compText || detail.company;
        setLog('✅ 已投递：' + (recordedCompany || '目标公司') + ' · ' + realTitle);
        postIpc({
          kind: 'delivery:record',
          platform: 'BOSS 直聘',
          company: recordedCompany,
          jobTitle: realTitle,
          jobDesc: (detail.desc || '').slice(0, 1800)
        });

        // Close optional post-greet modal if it appears
        await sleepInterruptible(900);
        if (stopFlag) break;
        var stayBtn = document.querySelector('.greet-boss-dialog .cancel-btn,.dialog-wrap .btn-outline');
        if (stayBtn && /留在此页|取消|继续浏览/.test(stayBtn.textContent || '')) {
          stayBtn.click();
        }

        var waitMs = (cfg.delayMinSec + Math.random() * Math.max(1, cfg.delayMaxSec - cfg.delayMinSec)) * 1000;
        await sleepInterruptible(waitMs);
      }

      running = false;
      runBtn.className = 'bh-btn primary';
      runBtn.textContent = '▶ 开始自动投递';
    };
  }

  function tryMount() {
    mountBossBar();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', tryMount, { once: true });
  } else {
    tryMount();
  }
  setInterval(tryMount, 1500);
})();"#;
