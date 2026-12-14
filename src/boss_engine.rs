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
  var CAMPUS_RE = /校招|校园招聘|应届|202\d届|2[4-9]届|实习生?|暑期实习|寒假实习|日常实习|管培生|毕业生|在校生/i;
  var FRONTEND_EXPECT_RE = /前端|web|h5|vue|react|angular|javascript|typescript|小程序|uniapp/i;
  var TECH_EXPECT_RE = /前端|后端|开发|工程师|架构|全栈|软件|研发|程序员|java|python|golang|\bgo\b|rust|c\+\+|c#|php|android|ios|flutter|算法|大模型|ai|测试|qa|运维|devops|dba|数据|安全|vue|react|web|node/i;
  var SOFT_WHITELIST_RE = /前端|后端|全栈|开发|研发|架构|程序员|软件|web|h5|vue|react|angular|node|typescript|javascript|小程序|uniapp|flutter|java|python|golang|\bgo\b|rust|c\+\+|c#|php|android|ios|算法|大模型|ai|测试|qa|运维|devops|dba|数据|安全|技术|工程师/i;
  var NON_TECH_TITLE_RE = /汽车美容|汽车维修|汽车销售|汽修|美容师|美发|美甲|纹绣|洗车|贴膜|打蜡|钣金|喷漆|机修|修理工|维修工|司机|货车|代驾|外卖|快递|骑手|保安|保洁|阿姨|月嫂|育儿嫂|护工|厨师|切配|洗碗|服务员|迎宾|收银|店员|导购|理货|仓管|搬运|装卸|普工|操作工|流水线|焊工|电工|木工|水电工|泥瓦|装修工|施工员|监理|造价|土建|暖通|消防员|房产中介|置业顾问|房产销售|经纪人|保险销售|贷款|催收|电销|网销|地推|招商|加盟|商务拓展|销售代表|销售专员|客服|话务|主播|带货|助播|模特|礼仪|演艺|按摩|足疗|推拿|理疗|养生|健身教练|瑜伽|舞蹈|助教|教务|招生|课程顾问|原画|主美|美术|平面设计|美工|插画|3d建模|动画师|视频剪辑|摄影|摄像|后期|文案|新媒体运营|行政|前台|文员|助理|秘书|财务|会计|出纳|审计|税务|人事|招聘专员|法务|律师|酒店前台|酒店服务|餐饮服务|护士|医生|药师|宠物美容|养殖/i;

  var CFG_KEY_OLD = '__BH_NATIVE_BOSS_CFG_V1__';
  var CFG_KEY = '__BH_NATIVE_BOSS_CFG_V2__';
  var RESUME_KEY = '__BH_NATIVE_BASE_RESUME_V1__';

  var defaultCfg = {
    filterOutsource: true,
    filterCampus: true,
    filterCrossDomain: true,
    filterHeadhunter: true,
    filterInactive: true,
    dedupCrossPlatform: false,
    autoNextPage: true,
    includeKw: '',
    targetCity: '',
    excludeKw: '',
    excludeCompany: '',
    minSalaryK: 0,
    maxSalaryK: 0,
    delayMinSec: 15,
    delayMaxSec: 28,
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
    aiCustomGreet: false,
    aiMinScore: 70
  };

  function loadCfg() {
    try {
      var rawV2 = localStorage.getItem(CFG_KEY);
      if (rawV2) {
        return Object.assign({}, defaultCfg, JSON.parse(rawV2));
      }
      // 从 V1 无损迁移关键词与薪资，同时启用新版防风控间隔与允许重投历史未真沟通公司（保留台账数据）
      var rawV1 = localStorage.getItem(CFG_KEY_OLD);
      if (rawV1) {
        var old = JSON.parse(rawV1);
        var migrated = Object.assign({}, defaultCfg, {
          includeKw: old.includeKw || '',
          excludeKw: old.excludeKw || '',
          excludeCompany: old.excludeCompany || '',
          minSalaryK: old.minSalaryK || 0,
          aiFilterEnable: !!old.aiFilterEnable,
          amapEnable: !!old.amapEnable
        });
        localStorage.setItem(CFG_KEY, JSON.stringify(migrated));
        return migrated;
      }
      return Object.assign({}, defaultCfg);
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
    if (rc.aiMinScore) cfg.aiMinScore = Number(rc.aiMinScore) || 70;
    if (rc.amap && typeof rc.amap === 'object') {
      cfg.amapKey = rc.amap.apiKey || cfg.amapKey || '';
      cfg.amapOrigin = rc.amap.origin || cfg.amapOrigin || '';
      cfg.amapCity = rc.amap.city || cfg.amapCity || '北京';
      cfg.amapMode = rc.amap.mode || cfg.amapMode || 'transit';
      if (rc.amap.maxStraightKm) cfg.amapMaxStraightKm = Number(rc.amap.maxStraightKm) || 25;
      if (rc.amap.maxMinutes) cfg.amapMaxMinutes = Number(rc.amap.maxMinutes) || 60;
      if (typeof rc.amap.enabled === 'boolean') {
        cfg.amapEnable = rc.amap.enabled;
        var amapChk = document.getElementById('bh-quick-amap');
        if (amapChk) amapChk.checked = cfg.amapEnable;
      }
    }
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

  // Passive cache for BOSS /wapi/ JSON job metadata + real greeting API result tracker
  var jobMetaByKey = new Map();
  var lastDetailMeta = null;
  var lastGreetApiEvent = { ts: 0, ok: false, message: '' };
  var PENDING_GREETS_KEY = '__BH_PENDING_GREETS_V1__';
  function loadPendingGreets() {
    try { return JSON.parse(localStorage.getItem(PENDING_GREETS_KEY) || '[]') || []; } catch (_) { return []; }
  }
  function savePendingGreets(list) {
    try { localStorage.setItem(PENDING_GREETS_KEY, JSON.stringify((list || []).slice(0, 60))); } catch (_) {}
  }
  function addPendingGreet(company, title, text) {
    var list = loadPendingGreets();
    list.unshift({
      company: String(company || '').trim(),
      title: String(title || '').trim(),
      text: String(text || '').trim(),
      ts: Date.now(),
      sent: false
    });
    savePendingGreets(list);
    return list;
  }
  function recordGreetApi(json) {
    if (!json || typeof json !== 'object') return;
    lastGreetApiEvent = {
      ts: Date.now(),
      ok: Number(json.code) === 0,
      message: String(json.message || (json.zpData && json.zpData.bizMsg) || '')
    };
  }
  function cacheJobList(list) {
    if (!Array.isArray(list)) return;
    for (var i = 0; i < list.length; i++) {
      var j = list[i];
      if (!j || !j.jobName) continue;
      var meta = {
        salaryDesc: String(j.salaryDesc || ''),
        brandName: String(j.brandName || ''),
        goldHunter: Number(j.goldHunter || 0),
        activeTimeDesc: String(j.activeTimeDesc || ''),
        securityId: String(j.securityId || ''),
        encryptJobId: String(j.encryptJobId || j.encryptId || ''),
        encryptBossId: String(j.encryptBossId || j.encryptUserId || ''),
        cityName: String(j.cityName || j.locationName || ''),
        areaDistrict: String(j.areaDistrict || j.district || ''),
        businessDistrict: String(j.businessDistrict || ''),
        address: String(j.address || ''),
        lid: String(j.lid || '')
      };
      var k1 = (String(j.jobName).trim() + '|' + meta.brandName.trim()).toLowerCase();
      var prev1 = jobMetaByKey.get(k1);
      if (prev1) {
        meta.securityId = meta.securityId || prev1.securityId;
        meta.encryptJobId = meta.encryptJobId || prev1.encryptJobId;
        meta.encryptBossId = meta.encryptBossId || prev1.encryptBossId;
        meta.cityName = meta.cityName || prev1.cityName;
        meta.areaDistrict = meta.areaDistrict || prev1.areaDistrict;
        meta.businessDistrict = meta.businessDistrict || prev1.businessDistrict;
        meta.address = meta.address || prev1.address;
        meta.lid = meta.lid || prev1.lid;
        meta.salaryDesc = meta.salaryDesc || prev1.salaryDesc;
        meta.brandName = meta.brandName || prev1.brandName;
      }
      jobMetaByKey.set(k1, meta);
      var k2 = String(j.jobName).trim().toLowerCase();
      jobMetaByKey.set(k2, meta);
    }
  }
  function cacheDetailResponse(zp) {
    if (!zp || !zp.jobInfo) return;
    var encBoss = (zp.bossInfo && (zp.bossInfo.encryptBossId || zp.bossInfo.encryptUserId)) ||
      zp.jobInfo.encryptBossId || zp.jobInfo.encryptUserId || '';
    var merged = Object.assign({}, zp.jobInfo, {
      securityId: zp.securityId || zp.jobInfo.securityId || '',
      lid: zp.lid || zp.jobInfo.lid || '',
      brandName: (zp.brandComInfo && zp.brandComInfo.brandName) || zp.jobInfo.brandName || '',
      encryptJobId: zp.jobInfo.encryptId || zp.jobInfo.encryptJobId || '',
      encryptBossId: encBoss
    });
    cacheJobList([merged]);
    lastDetailMeta = {
      jobName: String(merged.jobName || ''),
      salaryDesc: String(merged.salaryDesc || ''),
      brandName: String(merged.brandName || ''),
      goldHunter: Number(merged.goldHunter || 0),
      securityId: String(merged.securityId || ''),
      encryptJobId: String(merged.encryptJobId || ''),
      encryptBossId: String(merged.encryptBossId || ''),
      cityName: String(merged.cityName || merged.locationName || ''),
      areaDistrict: String(merged.areaDistrict || ''),
      address: String(merged.address || ''),
      lid: String(merged.lid || '')
    };
  }
  function lookupJobMeta(title, comp) {
    var t = String(title || '').trim().toLowerCase();
    var c = String(comp || '').trim().toLowerCase();
    if (lastDetailMeta && lastDetailMeta.jobName && lastDetailMeta.jobName.trim().toLowerCase() === t && lastDetailMeta.securityId && lastDetailMeta.encryptJobId) {
      return lastDetailMeta;
    }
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
      if (this.__bhUrl && /\/wapi\/zpgeek\/(search\/joblist|pc\/recommend\/job\/list|job\/detail|friend\/add)/.test(this.__bhUrl)) {
        var isGreet = /\/wapi\/zpgeek\/friend\/add/.test(this.__bhUrl);
        this.addEventListener('load', function() {
          try {
            var json = JSON.parse(this.responseText || '{}');
            if (isGreet) {
              recordGreetApi(json);
              return;
            }
            var zp = json && json.zpData;
            if (zp && Array.isArray(zp.jobList)) cacheJobList(zp.jobList);
            if (zp && zp.jobInfo) cacheDetailResponse(zp);
          } catch (_) {}
        });
      }
      return origSend.apply(this, arguments);
    };
  } catch (_) {}
  var rawOrigFetch = typeof window.fetch === 'function' ? window.fetch.bind(window) : null;
  try {
    var origFetch = window.fetch;
    if (typeof origFetch === 'function') {
      window.fetch = function(input) {
        var url = typeof input === 'string' ? input : (input && input.url) || '';
        var p = origFetch.apply(this, arguments);
        if (/\/wapi\/zpgeek\/(search\/joblist|pc\/recommend\/job\/list|job\/detail|friend\/add)/.test(url)) {
          var isGreetFetch = /\/wapi\/zpgeek\/friend\/add/.test(url);
          p.then(function(res) {
            try {
              res.clone().json().then(function(json) {
                if (isGreetFetch) {
                  recordGreetApi(json);
                  return;
                }
                var zp = json && json.zpData;
                if (zp && Array.isArray(zp.jobList)) cacheJobList(zp.jobList);
                if (zp && zp.jobInfo) cacheDetailResponse(zp);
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

  function getCookieVal(name) {
    var m = document.cookie.match(new RegExp('(?:^|;\\s*)' + name + '=([^;]*)'));
    return m ? decodeURIComponent(m[1]) : '';
  }

  function getBossZpToken() {
    try {
      if (window.Cookie && typeof window.Cookie.get === 'function') {
        var v = window.Cookie.get('bst');
        if (v) return v;
      }
    } catch (_) {}
    return getCookieVal('bst');
  }

  async function tryApiGreet(meta, extraParams) {
    if (!meta || !meta.securityId || !meta.encryptJobId) return { attempted: false, ok: false, message: '' };
    var zpToken = getBossZpToken();
    if (!zpToken) return { attempted: false, ok: false, message: '未获取到 bst token' };
    try {
      var u = new URL('/wapi/zpgeek/friend/add.json', location.origin);
      u.searchParams.set('securityId', meta.securityId);
      u.searchParams.set('jobId', meta.encryptJobId);
      if (meta.lid) u.searchParams.set('lid', meta.lid);
      if (extraParams) {
        Object.keys(extraParams).forEach(function(k) { u.searchParams.set(k, String(extraParams[k])); });
      }
      var fetcher = rawOrigFetch || window.fetch;
      var resp = await fetcher(u.toString(), {
        method: 'POST',
        credentials: 'include',
        headers: { 'Zp_token': zpToken, 'X-Requested-With': 'XMLHttpRequest' }
      });
      if (!resp.ok) return { attempted: true, ok: false, message: 'HTTP ' + resp.status };
      var json = await resp.json();
      if (json && Number(json.code) === 0) {
        return { attempted: true, ok: true, message: '' };
      }
      var remind = json && json.zpData && json.zpData.bizData && json.zpData.bizData.chatRemindDialog;
      var msg = String((remind && remind.content) || (json && (json.message || (json.zpData && json.zpData.bizMsg))) || ('code=' + (json && json.code)));
      if (Number(json && json.code) === 1 && remind && remind.ba && /120位BOSS/.test(msg) && !(extraParams && extraParams.cid)) {
        try {
          var cu = new URL('/wapi/zpCommon/actionLog/geek/chatremind.json', location.origin);
          cu.searchParams.set('ba', remind.ba);
          cu.searchParams.set('action', 'addf-limit-popup-c');
          await fetcher(cu.toString(), { method: 'POST', credentials: 'include', headers: { 'Zp_token': zpToken } });
          return await tryApiGreet(meta, { cid: 1 });
        } catch (_) {}
      }
      return { attempted: true, ok: false, message: msg };
    } catch (e) {
      return { attempted: false, ok: false, message: String(e && e.message || e) };
    }
  }

  // Zero-dependency native BOSS MQTT-over-WebSocket + TechwolfChatProtocol text message sender
  var bossMqttClient = (function() {
    var ws = null;
    var connected = false;
    var connectingPromise = null;
    var nextPktId = 1;
    var pendingAcks = new Map();
    var textEnc = new TextEncoder();
    // MQTT CONNECT negotiates keepalive=25s; without PINGREQ the broker drops an idle
    // channel before the next greeting (default pacing 15~28s). Ping every 20s to stay alive.
    var pingTimer = null;
    var PING_INTERVAL_MS = 20000;

    function stopPing() {
      if (pingTimer) {
        clearInterval(pingTimer);
        pingTimer = null;
      }
    }

    function startPing() {
      stopPing();
      pingTimer = setInterval(function() {
        if (!ws || ws.readyState !== 1) return;
        try {
          ws.send(new Uint8Array([0xc0, 0x00]));
        } catch (_) {}
      }, PING_INTERVAL_MS);
    }

    function encodeVarintBig(n) {
      var v = BigInt(n);
      if (v < 0n) v = BigInt.asUintN(64, v);
      var out = [];
      do {
        var b = Number(v & 0x7fn);
        v >>= 7n;
        if (v > 0n) b |= 0x80;
        out.push(b);
      } while (v > 0n);
      return out;
    }
    function pbTag(fieldNum, wireType) { return encodeVarintBig((fieldNum << 3) | wireType); }
    function pbVarint(fieldNum, val) { return pbTag(fieldNum, 0).concat(encodeVarintBig(val)); }
    function pbBytes(fieldNum, bytes) {
      return pbTag(fieldNum, 2).concat(encodeVarintBig(bytes.length), Array.from(bytes));
    }
    function pbString(fieldNum, str) { return pbBytes(fieldNum, textEnc.encode(String(str || ''))); }

    function buildChatProtocolTextBytes(myUid, bossUid, encryptBossId, text) {
      var now = Date.now();
      var fromUser = pbVarint(1, myUid).concat(pbVarint(7, 0));
      var toUser = pbVarint(1, bossUid).concat(encryptBossId ? pbString(2, encryptBossId) : [], pbVarint(7, 0));
      var body = pbVarint(1, 1).concat(pbVarint(2, 1), pbString(3, text));
      var msg = pbBytes(1, fromUser)
        .concat(pbBytes(2, toUser))
        .concat(pbVarint(3, 1))
        .concat(pbVarint(4, now))
        .concat(pbVarint(5, now))
        .concat(pbBytes(6, body))
        .concat(pbVarint(11, now));
      var proto = pbVarint(1, 1).concat(pbBytes(3, msg));
      return new Uint8Array(proto);
    }

    function mqttStr(s) {
      var b = textEnc.encode(String(s || ''));
      return [(b.length >> 8) & 0xff, b.length & 0xff].concat(Array.from(b));
    }
    function mqttRemLen(len) {
      var out = [];
      do {
        var d = len % 128;
        len = Math.floor(len / 128);
        if (len > 0) d |= 0x80;
        out.push(d);
      } while (len > 0);
      return out;
    }
    function buildMqttConnect(clientId, username, password) {
      var vh = [0x00, 0x04, 0x4d, 0x51, 0x54, 0x54, 0x04, 0xc2, 0x00, 0x19];
      var pl = mqttStr(clientId).concat(mqttStr(username), mqttStr(password));
      var rem = vh.concat(pl);
      return new Uint8Array([0x10].concat(mqttRemLen(rem.length), rem));
    }
    function buildMqttPublish(topic, payloadBytes, pktId) {
      var vh = mqttStr(topic).concat([(pktId >> 8) & 0xff, pktId & 0xff]);
      var remLen = vh.length + payloadBytes.length;
      var head = [0x33].concat(mqttRemLen(remLen), vh);
      var out = new Uint8Array(head.length + payloadBytes.length);
      out.set(head, 0);
      out.set(payloadBytes, head.length);
      return out;
    }

    async function ensureConnected() {
      if (ws && connected && ws.readyState === 1) return true;
      if (connectingPromise) return await connectingPromise;
      connectingPromise = (async function() {
        var fetcher = rawOrigFetch || window.fetch;
        var wtResp = await fetcher('/wapi/zppassport/get/wt', { credentials: 'include' });
        var wtJson = await wtResp.json();
        if (!wtJson || Number(wtJson.code) !== 0 || !wtJson.zpData || !wtJson.zpData.wt2) {
          throw new Error('获取聊天令牌 wt2 失败');
        }
        var wt2 = String(wtJson.zpData.wt2);
        var pageToken = (window._PAGE && window._PAGE.token) || '';
        if (!pageToken) throw new Error('页面未找到 _PAGE.token');
        var cid = 'ws-' + Math.random().toString(16).slice(2) + Math.random().toString(16).slice(2);
        cid = cid.slice(0, 19);

        return await new Promise(function(resolve, reject) {
          var timer = setTimeout(function() {
            try { sock.close(); } catch (_) {}
            reject(new Error('BOSS 聊天通道连接超时'));
          }, 8000);
          var sock = new WebSocket('wss://ws6.zhipin.com/chatws', [wt2]);
          sock.binaryType = 'arraybuffer';
          sock.onopen = function() {
            sock.send(buildMqttConnect(cid, pageToken + '|0', wt2));
          };
          sock.onmessage = function(ev) {
            var u8 = new Uint8Array(ev.data || []);
            if (!u8.length) return;
            var ptype = u8[0] >> 4;
            if (ptype === 2 && !connected) {
              clearTimeout(timer);
              if (u8.length >= 4 && u8[3] === 0) {
                ws = sock;
                connected = true;
                startPing();
                resolve(true);
              } else {
                reject(new Error('BOSS 聊天鉴权被拒绝(' + (u8[3] || -1) + ')'));
              }
            } else if (ptype === 4 && u8.length >= 4) {
              var ackId = (u8[2] << 8) | u8[3];
              var cb = pendingAcks.get(ackId);
              if (cb) {
                pendingAcks.delete(ackId);
                cb(true);
              }
            }
          };
          sock.onerror = function() {
            clearTimeout(timer);
            stopPing();
            connected = false;
            reject(new Error('BOSS 聊天 WebSocket 连接错误'));
          };
          sock.onclose = function() {
            stopPing();
            connected = false;
            ws = null;
            pendingAcks.clear();
          };
        });
      })();
      try {
        return await connectingPromise;
      } finally {
        connectingPromise = null;
      }
    }

    async function fetchBossUid(meta) {
      if (!meta || !meta.encryptBossId || !meta.securityId) return null;
      var zpToken = getBossZpToken();
      if (!zpToken) return null;
      var fetcher = rawOrigFetch || window.fetch;
      for (var attempt = 0; attempt < 3; attempt++) {
        var fd = new FormData();
        fd.append('bossId', meta.encryptBossId);
        fd.append('securityId', meta.securityId);
        fd.append('bossSrc', '0');
        var r = await fetcher('/wapi/zpchat/geek/getBossData', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Zp_token': zpToken },
          body: fd
        });
        var j = await r.json();
        if (j && Number(j.code) === 0 && j.zpData && j.zpData.data && j.zpData.data.bossId) {
          return {
            bossUid: Number(j.zpData.data.bossId),
            encryptBossId: String(j.zpData.data.encryptBossId || meta.encryptBossId)
          };
        }
        await new Promise(function(res) { setTimeout(res, 600); });
      }
      return null;
    }

    return {
      sendAutoGreeting: async function(meta, text) {
        var myUid = Number(window._PAGE && (window._PAGE.uid || window._PAGE.userId));
        if (!myUid) return { ok: false, error: '未获取当前用户 uid' };
        var bossInfo = await fetchBossUid(meta);
        if (!bossInfo || !bossInfo.bossUid) return { ok: false, error: '未获取到 Boss UID' };
        await ensureConnected();
        var payload = buildChatProtocolTextBytes(myUid, bossInfo.bossUid, bossInfo.encryptBossId, text);
        var pktId = nextPktId;
        nextPktId = (nextPktId % 65000) + 1;
        var frame = buildMqttPublish('chat', payload, pktId);
        // Channel may have dropped between resolving the boss uid and publishing.
        if (!ws || ws.readyState !== 1) {
          connected = false;
          ws = null;
          await ensureConnected();
        }
        return await new Promise(function(resolve) {
          var t = setTimeout(function() {
            pendingAcks.delete(pktId);
            resolve({ ok: false, error: '等待 BOSS 签收超时' });
          }, 5000);
          pendingAcks.set(pktId, function() {
            clearTimeout(t);
            resolve({ ok: true, error: '' });
          });
          try {
            ws.send(frame);
          } catch (e) {
            clearTimeout(t);
            pendingAcks.delete(pktId);
            resolve({ ok: false, error: String(e && e.message || e) });
          }
        });
      }
    };
  })();

  function parseSalaryRangeK(salaryText) {
    var decoded = decodeBossSalary(salaryText);
    var m = decoded.match(/(\d+)\s*[-~]\s*(\d+)\s*[kK]/);
    if (m) return { minK: parseInt(m[1], 10) || 0, maxK: parseInt(m[2], 10) || 0 };
    var ym = decoded.match(/(\d+)\s*[-~]\s*(\d+)\s*元\s*\/\s*月/);
    if (ym) return { minK: Math.round((parseInt(ym[1], 10) || 0) / 1000), maxK: Math.round((parseInt(ym[2], 10) || 0) / 1000) };
    var dm = decoded.match(/(\d+)\s*[-~]\s*(\d+)\s*元\s*\/\s*天/);
    if (dm) {
      var k = Math.max(1, Math.round(((parseInt(dm[1], 10) || 0) * 22) / 1000));
      return { minK: k, maxK: k };
    }
    return { minK: 0, maxK: 0 };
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
    var cityEl = document.querySelector('.job-detail-header .text-city,.job-detail-box .text-city,.job-detail-header .tag-list,.job-detail-header .job-info-list');
    var addrEl = document.querySelector('.job-address-desc,.location-address,.job-detail-box .address');
    var activeEl = document.querySelector('.boss-active-time,.boss-info-attr .active-time,.job-detail-box .active-time');
    return {
      title: ((titleEl && titleEl.textContent) || '').trim(),
      company: ((compEl && compEl.textContent) || '').split(/[·•\s]+/)[0].trim(),
      salary: decodeBossSalary((salEl && salEl.textContent) || '').trim(),
      desc: ((descEl && descEl.textContent) || '').trim(),
      city: ((cityEl && cityEl.textContent) || '').trim(),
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

  function isBossJobListPage() {
    var p = (location.pathname || '').toLowerCase();
    return p.indexOf('/web/geek/job') !== -1 || p.indexOf('/web/geek/search') !== -1;
  }

  function mountBossBar() {
    if (!document.body) return;
    var existing = document.getElementById('bh-native-root');
    if (!isBossJobListPage()) {
      if (existing) existing.style.display = 'none';
      document.body.style.paddingBottom = '';
      return;
    }
    if (existing) {
      existing.style.display = '';
      document.body.style.paddingBottom = '64px';
      return;
    }

    var style = document.createElement('style');
    style.id = 'bh-native-style';
    style.textContent = [
      '#bh-native-root{font-family:-apple-system,BlinkMacSystemFont,"SF Pro Text","Segoe UI","Microsoft YaHei",sans-serif;position:fixed;bottom:12px;left:50%;transform:translateX(-50%);width:min(1184px,calc(100vw - 24px));z-index:2147483640;display:flex;flex-direction:column-reverse;gap:8px;}',
      '#bh-native-root.collapsed{width:auto;left:auto;right:18px;bottom:16px;transform:none;}',
      '#bh-native-root.collapsed .bh-bar > *:not(.bh-brand):not(#bh-min-btn):not(#bh-stat-pill){display:none!important;}',
      '#bh-native-root.collapsed .bh-drawer{display:none!important;}',
      '.bh-bar{display:flex;align-items:center;flex-wrap:wrap;gap:7px 9px;padding:7px 12px;border-radius:14px;background:rgba(255,255,255,0.95);backdrop-filter:blur(20px);border:0.5px solid rgba(0,0,0,0.12);box-shadow:0 8px 28px rgba(15,23,42,0.16);}',
      '.bh-brand{font-weight:700;font-size:13.5px;color:#0f172a;display:inline-flex;align-items:center;gap:6px;margin-right:2px;cursor:grab;user-select:none;}',
      '.bh-brand:active{cursor:grabbing;}',
      '.bh-dot{width:8px;height:8px;border-radius:50%;background:#00bebd;display:inline-block;}',
      '.bh-btn{cursor:pointer;border:0.5px solid rgba(0,0,0,0.12);border-radius:8px;padding:5px 10px;font-size:12px;font-weight:500;background:#fff;color:#1d1d1f;transition:all 150ms ease;white-space:nowrap;}',
      '.bh-btn:hover{border-color:#00bebd;color:#008f8f;}',
      '.bh-btn.primary{background:#00bebd;border-color:#00bebd;color:#fff;font-weight:600;}',
      '.bh-btn.primary:hover{background:#00a6a6;color:#fff;}',
      '.bh-btn.danger{background:#ef4444;border-color:#ef4444;color:#fff;font-weight:600;}',
      '.bh-stat{font-size:11.5px;color:#515154;background:#f5f5f7;padding:3px 9px;border-radius:999px;white-space:nowrap;}',
      '.bh-log{margin-left:auto;font-size:11.5px;color:#6e6e73;max-width:260px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;}',
      '.bh-drawer{display:none;border-radius:14px;background:rgba(255,255,255,0.97);backdrop-filter:blur(18px);border:0.5px solid rgba(0,0,0,0.1);box-shadow:0 12px 32px rgba(15,23,42,0.16);overflow:hidden;}',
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
        '<span class="bh-brand" id="bh-drag-handle" title="按住此处可自由拖拽位置"><span class="bh-dot"></span>JobPilot</span>' +
        '<button type="button" id="bh-run-btn" class="bh-btn primary">▶ 开始自动投递</button>' +
        '<input type="text" id="bh-quick-inc" class="bh-inp" style="width:120px;padding:4px 7px;" placeholder="目标词: 前端" title="智能模糊匹配岗位关键词">' +
        '<input type="text" id="bh-quick-city" class="bh-inp" style="width:76px;padding:4px 7px;" placeholder="城市: 北京" title="强制限制工作城市/地区（多个用逗号分隔，如 北京,上海；留空不限）">' +
        '<label class="bh-chk" title="启用全局 AI 打分筛选（在顶部「🤖 AI / 高德」中心配置模型）"><input type="checkbox" id="bh-quick-ai"> AI筛选</label>' +
        '<label class="bh-chk" title="投递后由 AI 结合 JD 与主简历生成专属破冰招呼语，自动发送并保存到台账"><input type="checkbox" id="bh-quick-greet"> AI招呼语</label>' +
        '<label class="bh-chk" title="启用高德地图通勤筛选（在顶部「🤖 AI / 高德」中心配置居住地与Key）"><input type="checkbox" id="bh-quick-amap"> 通勤</label>' +
        '<button type="button" id="bh-greet-btn" class="bh-btn">💬 招呼语(0)</button>' +
        '<button type="button" id="bh-pdf-btn" class="bh-btn">📄 定制PDF</button>' +
        '<button type="button" id="bh-cfg-btn" class="bh-btn">⚙ 规则</button>' +
        '<span class="bh-stat" id="bh-stat-pill">今日已投 0/80</span>' +
        '<span class="bh-log" id="bh-log-line">极速原生引擎就绪</span>' +
        '<button type="button" id="bh-min-btn" class="bh-btn" style="padding:3px 8px;" title="收起/展开悬浮栏">－</button>' +
      '</div>' +
      '<div class="bh-drawer" id="bh-greet-drawer">' +
        '<div style="padding:12px 16px;max-height:280px;overflow-y:auto;">' +
          '<div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:8px;">' +
            '<span style="font-weight:600;font-size:13px;color:#0f172a;">✨ AI 专属破冰招呼语记录（已同步至台账，进入「沟通」页可一键/自动发送）</span>' +
            '<button type="button" id="bh-greet-clear" class="bh-btn" style="padding:3px 8px;font-size:11.5px;">清空列表</button>' +
          '</div>' +
          '<div id="bh-greet-list" style="display:flex;flex-direction:column;gap:8px;font-size:12px;color:#515154;">暂无记录，请勾选上方「AI招呼语」后开始投递。</div>' +
        '</div>' +
      '</div>' +
      '<div class="bh-drawer" id="bh-drawer">' +
        '<div class="bh-pane active" data-pane="filter">' +
          '<div class="bh-chk-row">' +
            '<label class="bh-chk"><input type="checkbox" id="c-outsource"> 屏蔽外包/Free岗</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-campus"> 过滤校招/实习</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-cross"> 防跨行业误投</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-hunter"> 过滤猎头</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-inactive"> 过滤不活跃Boss</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-dedup"> 跨平台同公司去重</label>' +
            '<label class="bh-chk"><input type="checkbox" id="c-autonext"> 自动翻页续投</label>' +
            '<label class="bh-chk" title="投递后由 AI 生成针对该岗位的个性化破冰招呼语并自动复制"><input type="checkbox" id="c-aigreet"> AI定制招呼语</label>' +
            '<span style="margin-left:auto;font-size:11.5px;color:#86868b;">AI 模型 / 高德通勤 / 主简历请前往顶部「🤖 AI / 高德」中心统一配置</span>' +
          '</div>' +
          '<div class="bh-grid">' +
            '<div class="bh-field"><label>目标岗位词（智能模糊匹配）</label><input class="bh-inp" id="c-inc" placeholder="如 前端开发"></div>' +
            '<div class="bh-field"><label>限制工作城市/地区（留空不限）</label><input class="bh-inp" id="c-city" placeholder="如 北京 或 北京,朝阳"></div>' +
            '<div class="bh-field"><label>标题排除词（逗号分隔）</label><input class="bh-inp" id="c-exc" placeholder="如 实习,驻场,销售"></div>' +
            '<div class="bh-field"><label>公司排除词（逗号分隔）</label><input class="bh-inp" id="c-comp" placeholder="如 某外包公司"></div>' +
            '<div class="bh-field"><label>月薪区间 (K，最低 ~ 最高，0为不限)</label><div style="display:flex;gap:6px;align-items:center;"><input class="bh-inp" type="number" id="c-sal" min="0" max="200" style="width:50%;" placeholder="最低"><span style="color:#86868b;">~</span><input class="bh-inp" type="number" id="c-sal-max" min="0" max="300" style="width:50%;" placeholder="最高"></div></div>' +
            '<div class="bh-field"><label>投递最短间隔 (秒)</label><input class="bh-inp" type="number" id="c-dmin" min="2" max="60"></div>' +
            '<div class="bh-field"><label>投递最长间隔 (秒)</label><input class="bh-inp" type="number" id="c-dmax" min="3" max="120"></div>' +
          '</div>' +
        '</div>' +
      '</div>';

    document.body.style.paddingTop = '';
    document.body.style.paddingBottom = '64px';
    document.body.appendChild(root);

    var $ = function(sel) { return root.querySelector(sel); };
    var minBtn = $('#bh-min-btn');
    var dragHandle = $('#bh-drag-handle');
    var COLLAPSE_KEY = '__BH_BAR_COLLAPSED__';
    function applyCollapsed(col) {
      root.classList.toggle('collapsed', col);
      minBtn.textContent = col ? '＋ 展开' : '－';
      localStorage.setItem(COLLAPSE_KEY, col ? '1' : '0');
    }
    applyCollapsed(localStorage.getItem(COLLAPSE_KEY) === '1');
    minBtn.onclick = function() { applyCollapsed(!root.classList.contains('collapsed')); };

    // 支持按住 JobPilot 自由拖拽悬浮栏位置
    var dragging = false, dragOffX = 0, dragOffY = 0;
    dragHandle.addEventListener('mousedown', function(e) {
      dragging = true;
      var rect = root.getBoundingClientRect();
      root.style.transform = 'none';
      root.style.bottom = 'auto';
      root.style.right = 'auto';
      root.style.left = rect.left + 'px';
      root.style.top = rect.top + 'px';
      dragOffX = e.clientX - rect.left;
      dragOffY = e.clientY - rect.top;
      e.preventDefault();
    });
    document.addEventListener('mousemove', function(e) {
      if (!dragging) return;
      var nx = Math.max(8, Math.min(window.innerWidth - 120, e.clientX - dragOffX));
      var ny = Math.max(8, Math.min(window.innerHeight - 48, e.clientY - dragOffY));
      root.style.left = nx + 'px';
      root.style.top = ny + 'px';
    });
    document.addEventListener('mouseup', function() { dragging = false; });
    var runBtn = $('#bh-run-btn');
    var pdfBtn = $('#bh-pdf-btn');
    var cfgBtn = $('#bh-cfg-btn');
    var drawer = $('#bh-drawer');
    var greetBtn = $('#bh-greet-btn');
    var greetDrawer = $('#bh-greet-drawer');
    var greetListEl = $('#bh-greet-list');
    var statPill = $('#bh-stat-pill');
    var logLine = $('#bh-log-line');

    function setLog(msg) { logLine.textContent = msg; }

    function renderGreetList() {
      var list = loadPendingGreets();
      if (greetBtn) greetBtn.textContent = '💬 招呼语(' + list.length + ')';
      if (!greetListEl) return;
      if (!list.length) {
        greetListEl.innerHTML = '<div style="color:#86868b;">暂无记录，请勾选上方「AI招呼语」后开始投递（或前往「📊 总览与台账」查看历史记录）。</div>';
        return;
      }
      greetListEl.innerHTML = list.slice(0, 20).map(function(item, i) {
        var safeText = String(item.text || '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
        var safeHead = (String(item.company || '目标公司') + ' · ' + String(item.title || '')).replace(/&/g, '&amp;').replace(/</g, '&lt;');
        var badge = item.sent ? '<span style="color:#15803d;font-weight:600;margin-left:6px;">[已发至聊天]</span>' : '<span style="color:#0284c7;margin-left:6px;">[待聊天页发送]</span>';
        return '<div style="padding:8px 10px;border:1px solid #e5e7eb;border-radius:8px;background:#f8fafc;">' +
          '<div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:4px;">' +
            '<span style="font-weight:600;color:#0f172a;">' + safeHead + badge + '</span>' +
            '<button type="button" class="bh-btn bh-copy-g" data-gidx="' + i + '" style="padding:2px 8px;font-size:11.5px;">📋 复制</button>' +
          '</div>' +
          '<div style="white-space:pre-wrap;line-height:1.5;color:#334155;">' + safeText + '</div>' +
        '</div>';
      }).join('');
      greetListEl.querySelectorAll('.bh-copy-g').forEach(function(btn) {
        btn.onclick = function() {
          var idx = parseInt(btn.getAttribute('data-gidx'), 10);
          var cur = loadPendingGreets()[idx];
          if (cur && cur.text) {
            try { navigator.clipboard.writeText(cur.text); } catch (_) {}
            btn.textContent = '已复制 ✓';
            setTimeout(function() { btn.textContent = '📋 复制'; }, 1500);
          }
        };
      });
    }
    renderGreetList();

    cfgBtn.onclick = function() {
      greetDrawer.classList.remove('open');
      drawer.classList.toggle('open');
    };
    greetBtn.onclick = function() {
      drawer.classList.remove('open');
      renderGreetList();
      greetDrawer.classList.toggle('open');
    };
    $('#bh-greet-clear').onclick = function() {
      savePendingGreets([]);
      renderGreetList();
    };

    // Hydrate form inputs
    $('#c-outsource').checked = cfg.filterOutsource;
    $('#c-campus').checked = cfg.filterCampus !== false;
    $('#c-cross').checked = cfg.filterCrossDomain;
    $('#c-hunter').checked = cfg.filterHeadhunter;
    $('#c-inactive').checked = cfg.filterInactive;
    $('#c-dedup').checked = cfg.dedupCrossPlatform;
    $('#c-autonext').checked = cfg.autoNextPage;
    $('#c-aigreet').checked = !!cfg.aiCustomGreet;
    $('#bh-quick-greet').checked = !!cfg.aiCustomGreet;
    $('#c-inc').value = cfg.includeKw;
    $('#bh-quick-inc').value = cfg.includeKw;
    $('#c-city').value = cfg.targetCity || '';
    $('#bh-quick-city').value = cfg.targetCity || '';
    $('#bh-quick-ai').checked = cfg.aiFilterEnable;
    $('#bh-quick-amap').checked = cfg.amapEnable;
    $('#bh-quick-inc').addEventListener('input', function() {
      $('#c-inc').value = $('#bh-quick-inc').value;
      syncCfgFromUi();
    });
    $('#c-inc').addEventListener('input', function() {
      $('#bh-quick-inc').value = $('#c-inc').value;
    });
    $('#bh-quick-city').addEventListener('input', function() {
      $('#c-city').value = $('#bh-quick-city').value;
      syncCfgFromUi();
    });
    $('#c-city').addEventListener('input', function() {
      $('#bh-quick-city').value = $('#c-city').value;
    });
    $('#bh-quick-ai').addEventListener('change', syncCfgFromUi);
    $('#bh-quick-greet').addEventListener('change', function() {
      $('#c-aigreet').checked = $('#bh-quick-greet').checked;
      syncCfgFromUi();
    });
    $('#c-aigreet').addEventListener('change', function() {
      $('#bh-quick-greet').checked = $('#c-aigreet').checked;
      syncCfgFromUi();
    });
    $('#bh-quick-amap').addEventListener('change', syncCfgFromUi);
    $('#c-exc').value = cfg.excludeKw;
    $('#c-comp').value = cfg.excludeCompany;
    $('#c-sal').value = cfg.minSalaryK;
    $('#c-sal-max').value = cfg.maxSalaryK || 0;
    $('#c-dmin').value = cfg.delayMinSec;
    $('#c-dmax').value = cfg.delayMaxSec;

    function syncCfgFromUi() {
      cfg.filterOutsource = $('#c-outsource').checked;
      cfg.filterCampus = $('#c-campus').checked;
      cfg.filterCrossDomain = $('#c-cross').checked;
      cfg.filterHeadhunter = $('#c-hunter').checked;
      cfg.filterInactive = $('#c-inactive').checked;
      cfg.dedupCrossPlatform = $('#c-dedup').checked;
      cfg.autoNextPage = $('#c-autonext').checked;
      cfg.aiCustomGreet = $('#c-aigreet').checked;
      cfg.includeKw = $('#c-inc').value.trim();
      cfg.targetCity = $('#c-city').value.trim();
      cfg.excludeKw = $('#c-exc').value.trim();
      cfg.excludeCompany = $('#c-comp').value.trim();
      cfg.minSalaryK = parseInt($('#c-sal').value, 10) || 0;
      cfg.maxSalaryK = parseInt($('#c-sal-max').value, 10) || 0;
      cfg.delayMinSec = Math.max(2, parseInt($('#c-dmin').value, 10) || 3);
      cfg.delayMaxSec = Math.max(cfg.delayMinSec, parseInt($('#c-dmax').value, 10) || 6);
      cfg.aiFilterEnable = $('#bh-quick-ai').checked;
      cfg.amapEnable = $('#bh-quick-amap').checked;
      localStorage.setItem(CFG_KEY, JSON.stringify(cfg));
    }

    drawer.addEventListener('change', syncCfgFromUi);
    drawer.addEventListener('input', syncCfgFromUi);

    // One-click AI Tailored A4 PDF Resume (uses global master resume stored in AI Center)
    pdfBtn.onclick = async function() {
      syncCfgFromUi();
      var baseResume = (localStorage.getItem(RESUME_KEY) || '').trim();
      var detail = getActiveDetailInfo();
      if (!detail.desc || detail.desc.length < 10) {
        setLog('请先在左侧点击选中一个岗位以加载职位描述');
        return;
      }
      pdfBtn.disabled = true;
      pdfBtn.textContent = '⏳ 正在定制 PDF...';
      setLog('正在为 ' + (detail.company || '目标公司') + ' · ' + detail.title + ' 定制简历...');
      var res = await callHost('ai:tailor-pdf', {
        company: detail.company,
        jobTitle: detail.title,
        jdText: detail.desc,
        baseResume: baseResume
      }, 120000);
      pdfBtn.disabled = false;
      pdfBtn.textContent = '📄 定制当前岗 PDF';
      if (res && res.success) {
        setLog('✅ 定制 PDF 已保存：' + (res.filePath || '成功'));
      } else if (res && res.canceled) {
        setLog('已取消保存 PDF');
      } else {
        setLog('❌ 定制简历失败：' + ((res && res.error) || '请先在顶部「🤖 AI / 高德」导入主简历并配置 AI Key'));
      }
    };

    // Real-DOM Auto-Delivery Loop
    var running = false;
    var stopFlag = false;
    var sentCount = 0;
    var skipCount = 0;
    var deliveredCards = new WeakSet();
    var roundVisited = new WeakSet();
    var scheduledCap = 0;
    var sentThisRun = 0;

    window.__BH_START_SCHEDULED_RUN__ = function(maxPerRun) {
      if (running || !isBossJobListPage()) return;
      scheduledCap = Math.max(1, Number(maxPerRun) || 20);
      setLog('⏰ 定时投递已自动启动（本轮上限 ' + scheduledCap + ' 个）');
      runBtn.click();
    };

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
      { test: /前端|web|h5|vue|react|angular|小程序|uniapp|ai全栈|全栈/i, add: ['前端', 'web', 'h5', 'vue', 'react', 'angular', 'typescript', 'javascript', '小程序', 'uniapp', '跨端', 'node', '全栈', 'ai全栈', 'ai应用', '大模型', 'agent'] },
      { test: /后端|服务端|java|golang|python|php|rust/i, add: ['后端', '服务端', 'java', 'golang', 'python', 'php', 'rust', 'node', '微服务', '全栈'] },
      { test: /测试|qa|测开/i, add: ['测试', 'qa', '测开', '自动化'] },
      { test: /运维|devops|sre/i, add: ['运维', 'devops', 'sre', '云原生'] },
      { test: /算法|大模型|ai|llm|机器学习/i, add: ['算法', 'ai', 'ai全栈', 'ai应用', '大模型', 'llm', 'agent', '人工智能', 'nlp', 'cv', '全栈'] },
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

    function checkPreFilter(title, company, salary, fullText, locationText) {
      var cleanTitle = String(title || '').trim();
      var lowerTitle = cleanTitle.toLowerCase();
      var lowerAll = (cleanTitle + ' ' + company + ' ' + fullText).toLowerCase();

      if (!cleanTitle || cleanTitle.length < 2) {
        return '标题无效';
      }
      var targetCities = String(cfg.targetCity || '').split(/[,，\s、\/]+/).map(function(s) {
        return s.trim().replace(/市$/, '').toLowerCase();
      }).filter(Boolean);
      if (targetCities.length > 0) {
        var locHay = String(locationText || '').trim().toLowerCase();
        var fallbackHay = (locHay || String(fullText || '').slice(0, 220).toLowerCase());
        if (!targetCities.some(function(c) { return fallbackHay.indexOf(c) !== -1; })) {
          return '非' + targetCities.join('/');
        }
      }
      if (cfg.filterOutsource && OUTSOURCE_RE.test(cleanTitle + ' ' + company + ' ' + String(fullText || '').slice(0, 260))) {
        return '外包/Free岗';
      }
      if (cfg.filterCampus !== false && CAMPUS_RE.test(cleanTitle + ' ' + String(fullText || '').slice(0, 200))) {
        return '校招/实习';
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
      if (cfg.minSalaryK > 0 || cfg.maxSalaryK > 0) {
        var salRange = parseSalaryRangeK(salary);
        if (cfg.minSalaryK > 0 && salRange.minK > 0 && salRange.minK < cfg.minSalaryK) {
          return '薪资低于' + cfg.minSalaryK + 'K';
        }
        if (cfg.maxSalaryK > 0 && salRange.minK > 0 && salRange.minK > cfg.maxSalaryK) {
          return '薪资' + salRange.minK + 'K高于上限' + cfg.maxSalaryK + 'K';
        }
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
      sentThisRun = 0;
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
        if (scheduledCap > 0 && sentThisRun >= scheduledCap) {
          setLog('⏰ 本轮定时投递已完成（共投 ' + sentThisRun + ' 个，自动收工防风控）');
          break;
        }

        var cards = Array.from(document.querySelectorAll('.job-card-wrapper,.job-card-box,.rec-job-list > li,.job-list-box > li,.search-job-result li[class*="job"]'));
        var nextCard = cards.find(function(c) {
          if (deliveredCards.has(c) || roundVisited.has(c)) return false;
          var r = c.getBoundingClientRect();
          return r.height > 20 && r.width > 50;
        });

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
        var areaText = ((nextCard.querySelector('.job-area,.job-area-wrapper,.company-location,.job-card-footer .company-location') || {}).textContent || '').trim();
        var fullText = (nextCard.textContent || '').trim();
        var meta = lookupJobMeta(titleText, compText);
        if (meta) {
          if (meta.salaryDesc) salText = decodeBossSalary(meta.salaryDesc);
          if (meta.brandName && !compText) compText = meta.brandName;
          var metaLoc = [meta.cityName, meta.areaDistrict, meta.businessDistrict, meta.address].filter(Boolean).join(' ');
          if (metaLoc) areaText = (areaText + ' ' + metaLoc).trim();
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

        var preSkip = checkPreFilter(titleText, compText, salText, fullText, areaText);
        if (preSkip) {
          skipCount++;
          markCard(nextCard, false, '跳过:' + preSkip);
          updateStatPill();
          continue;
        }

        // 1. 点击卡片内部可点击区，并轮询确认右侧详情页真正切换到了该岗位（防错位空点）
        var prevDetailTitle = (getActiveDetailInfo().title || '').trim();
        nextCard.scrollIntoView({ behavior: 'smooth', block: 'center' });
        var clickTarget = nextCard.querySelector('.job-card-body,.job-info,.job-name,.job-title') || nextCard;
        clickTarget.click();
        setLog('查看详情：' + titleText);
        var detail = getActiveDetailInfo();
        for (var w = 0; w < 10; w++) {
          await sleepInterruptible(250);
          if (stopFlag) break;
          detail = getActiveDetailInfo();
          var curT = (detail.title || '').trim();
          if (curT && (curT === titleText || curT.indexOf(titleText.slice(0, 6)) !== -1 || (prevDetailTitle && curT !== prevDetailTitle))) {
            break;
          }
        }
        if (stopFlag) break;

        if (detectCaptchaVisible()) {
          postIpc({ kind: 'boss:verification-required', message: 'JobPilot 检测到 BOSS 安全验证，请手动完成后继续' });
          setLog('⚠️ 触发安全验证已暂停');
          break;
        }

        // Layer 3: 右侧详情页真实标题 + 真实薪资 + 真实工作城市二次校验
        var realTitle = detail.title || titleText;
        var realSalary = detail.salary || salText;
        var freshLocMeta = lookupJobMeta(realTitle, detail.company || compText) || meta;
        var detailLocText = [
          areaText,
          detail.city,
          detail.address,
          freshLocMeta && freshLocMeta.cityName,
          freshLocMeta && freshLocMeta.areaDistrict,
          freshLocMeta && freshLocMeta.address
        ].filter(Boolean).join(' ');
        var detailSkip = checkPreFilter(realTitle, detail.company || compText, realSalary, fullText + ' ' + detail.desc.slice(0, 300), detailLocText);
        if (detailSkip) {
          skipCount++;
          markCard(nextCard, false, '拦截:' + detailSkip);
          updateStatPill();
          await sleepInterruptible(1200 + Math.floor(Math.random() * 800));
          continue;
        }
        var chatBtn = document.querySelector('.job-detail-box .op-btn-chat,.job-detail-header .btn-startchat,a.op-btn-chat');
        var chatTxt = ((chatBtn && chatBtn.textContent) || '').trim();
        if (!chatBtn || /继续沟通/.test(chatTxt)) {
          deliveredCards.add(nextCard);
          skipCount++;
          markCard(nextCard, false, '已沟通');
          updateStatPill();
          await sleepInterruptible(1000 + Math.floor(Math.random() * 700));
          continue;
        }

        if (cfg.filterInactive && /本月活跃|半年前|较久|年前/.test(detail.activeTime)) {
          skipCount++;
          markCard(nextCard, false, '不活跃');
          updateStatPill();
          await sleepInterruptible(1000 + Math.floor(Math.random() * 700));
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

        // 拟人化阅读详情：轻滚一下 JD 区域并停留 1.5~2.8 秒再决定点击，降低风控概率
        try {
          var jdBox = document.querySelector('.job-detail-body,.job-detail-box');
          if (jdBox) jdBox.scrollTop = Math.min(260, jdBox.scrollHeight / 3);
        } catch (_) {}
        await sleepInterruptible(1500 + Math.floor(Math.random() * 1300));
        if (stopFlag) break;

        // 2. 优先使用 BOSS 官方同源 /friend/add.json 接口直投（结合详情接口最新 securityId），若参数缺失则回退 DOM 点击
        var freshMeta = lookupJobMeta(realTitle, detail.company || compText) || meta;
        var verified = false;
        var lastFailReason = '';
        var apiAttempt = await tryApiGreet(freshMeta);
        if (apiAttempt.attempted) {
          if (apiAttempt.ok) {
            verified = true;
          } else {
            var apiErr = String(apiAttempt.message || '').trim();
            lastFailReason = apiErr;
            if (/上限|频繁|异常|验证|登录|冻结/.test(apiErr)) {
              setLog('⚠️ BOSS 接口提示限制已暂停：' + apiErr);
              postIpc({ kind: 'boss:verification-required', message: 'BOSS 直聘提示：' + apiErr });
              break;
            }
            if (/已沟通|打过招呼|重复/.test(apiErr)) {
              deliveredCards.add(nextCard);
              skipCount++;
              markCard(nextCard, false, '已沟通');
              updateStatPill();
              continue;
            }
            if (/已关闭|下线|停招|不存在|已失效/.test(apiErr)) {
              skipCount++;
              markCard(nextCard, false, '跳过:职位已关闭');
              updateStatPill();
              setLog('⏭ 跳过失效职位：' + realTitle + '（' + apiErr + '）');
              continue;
            }
          }
        }

        if (!verified) {
          var beforeClickTs = Date.now();
          chatBtn.click();
          var domHardStop = false;
          var domSkipErr = '';
          for (var poll = 0; poll < 15; poll++) {
            await sleepInterruptible(300);
            if (stopFlag) break;
            var apiFresh = lastGreetApiEvent && lastGreetApiEvent.ts >= beforeClickTs;
            if (apiFresh) {
              if (lastGreetApiEvent.ok) {
                verified = true;
                break;
              } else {
                var errMsg = String(lastGreetApiEvent.message || 'BOSS 限制操作').trim();
                lastFailReason = errMsg;
                if (/上限|频繁|异常|验证|登录|冻结/.test(errMsg)) {
                  setLog('⚠️ BOSS 返回拦截已暂停：' + errMsg);
                  postIpc({ kind: 'boss:verification-required', message: 'BOSS 直聘提示：' + errMsg });
                  domHardStop = true;
                  break;
                }
                domSkipErr = errMsg;
                break;
              }
            }
            var bodyDialogs = Array.from(document.querySelectorAll('.greet-boss-dialog,.dialog-wrap,.boss-popup__wrapper,.dialog-container,[role="dialog"]'))
              .filter(function(el) { return el.offsetParent !== null; });
            var dialogText = bodyDialogs.map(function(el) { return (el.textContent || '').trim(); }).join(' ');
            if (/今日.*上限|沟通过多|操作过于频繁|明天再试|安全验证|账号异常|请先登录/.test(dialogText)) {
              setLog('⚠️ BOSS 提示限制已自动暂停：' + dialogText.slice(0, 40));
              postIpc({ kind: 'boss:verification-required', message: 'BOSS 直聘提示限制：' + dialogText.slice(0, 60) });
              domHardStop = true;
              break;
            }
            if (/已向|打招呼|留在此页|继续浏览|沟通成功/.test(dialogText)) {
              verified = true;
              var closeTarget = document.querySelector('.greet-boss-dialog .cancel-btn,.dialog-wrap .btn-outline,.greet-boss-dialog .close,.dialog-wrap .icon-close');
              if (closeTarget) closeTarget.click();
              break;
            }
            var afterBtn = document.querySelector('.job-detail-box .op-btn-chat,.job-detail-header .btn-startchat,a.op-btn-chat');
            var afterTxt = ((afterBtn && afterBtn.textContent) || '').trim();
            if (/继续沟通/.test(afterTxt)) {
              verified = true;
              break;
            }
          }
          if (stopFlag || domHardStop) break;
          if (!verified && domSkipErr) {
            skipCount++;
            markCard(nextCard, false, '失败:' + domSkipErr.slice(0, 12));
            updateStatPill();
            setLog('⚠️ BOSS 拒绝沟通（' + domSkipErr + '）：' + realTitle);
            await sleepInterruptible(2200);
            continue;
          }
        }

        if (!verified) {
          var anyClose = document.querySelector('.dialog-wrap .icon-close,.boss-popup__close,.greet-boss-dialog .cancel-btn');
          if (anyClose && anyClose.offsetParent !== null) anyClose.click();
          skipCount++;
          var shortReason = lastFailReason ? ('未发出:' + lastFailReason.slice(0, 10)) : '未发出:无响应';
          markCard(nextCard, false, shortReason);
          updateStatPill();
          setLog('⚠️ ' + (lastFailReason ? ('未发出（' + lastFailReason + '）') : '点击后 4.5s 未收到 BOSS 确认响应') + '：' + realTitle);
          await sleepInterruptible(2600);
          continue;
        }

        deliveredCards.add(nextCard);
        sentCount++;
        sentThisRun++;
        markCard(nextCard, true, '✓ 已投递');
        updateStatPill();
        var recordedCompany = (freshMeta && freshMeta.brandName) || compText || detail.company;
        setLog('✅ 已确认投递：' + (recordedCompany || '目标公司') + ' · ' + realTitle);
        postIpc({
          kind: 'delivery:record',
          platform: 'BOSS 直聘',
          company: recordedCompany,
          jobTitle: realTitle,
          salary: realSalary,
          jobDesc: (detail.desc || '').slice(0, 1800)
        });

        if (cfg.aiCustomGreet && detail.desc) {
          setLog('✨ AI 正在生成专属破冰招呼语...');
          var gRes = await callHost('ai:quick-assist', {
            mode: 'greet',
            platform: 'BOSS 直聘',
            pageTitle: realTitle + ' - ' + (recordedCompany || ''),
            jdText: detail.desc.slice(0, 1800)
          }, 30000);
          if (gRes && gRes.ok && gRes.text) {
            var gText = String(gRes.text).trim();
            try { navigator.clipboard.writeText(gText); } catch (_) {}
            var sentAuto = false;
            var autoErr = '';
            try {
              setLog('🚀 正在通过 BOSS 聊天通道自动发送 AI 招呼语...');
              var wsRes = await bossMqttClient.sendAutoGreeting(freshMeta, gText);
              sentAuto = !!(wsRes && wsRes.ok);
              autoErr = (wsRes && wsRes.error) || '';
            } catch (e) {
              autoErr = String(e && e.message || e);
            }
            var gList = addPendingGreet(recordedCompany || '目标公司', realTitle, gText);
            if (sentAuto && gList[0]) {
              gList[0].sent = true;
              savePendingGreets(gList);
            }
            renderGreetList();
            postIpc({
              kind: 'delivery:update-greeting',
              platform: 'BOSS 直聘',
              company: recordedCompany,
              jobTitle: realTitle,
              greeting: gText
            });
            if (sentAuto) {
              markCard(nextCard, true, '✓ 已投+AI发消息');
              setLog('✅ AI 招呼语已直接发给 Boss：' + gText.slice(0, 32) + '...');
            } else {
              setLog('⚠️ AI 招呼语已生成保存（直发失败:' + (autoErr || '通道未就绪') + '，可点💬招呼语）');
            }
          } else if (gRes && gRes.text) {
            setLog('⚠️ AI 招呼语生成失败：' + String(gRes.text).slice(0, 36));
          }
        }

        // 拟人防风控停顿：默认 8-15 秒，每连续投递 10 个自动休息 25 秒
        var minSec = Math.max(5, cfg.delayMinSec || 8);
        var maxSec = Math.max(minSec + 2, cfg.delayMaxSec || 15);
        var waitMs = (minSec + Math.random() * (maxSec - minSec)) * 1000;
        if (sentCount > 0 && sentCount % 10 === 0) {
          setLog('☕ 已连续投递 ' + sentCount + ' 个，防风控休息 25 秒...');
          waitMs = 25000;
        }
        await sleepInterruptible(waitMs);
      }

      running = false;
      scheduledCap = 0;
      runBtn.className = 'bh-btn primary';
      runBtn.textContent = '▶ 开始自动投递';
    };
  }

  function isBossChatPage() {
    return (location.pathname || '').toLowerCase().indexOf('/web/geek/chat') !== -1;
  }

  function sendTextToBossChat(text) {
    var editor = document.querySelector('#chat-input,.chat-input,[contenteditable="true"].chat-input,.message-controls [contenteditable="true"],textarea.chat-input');
    if (!editor) return false;
    editor.focus();
    if (editor.tagName === 'TEXTAREA' || editor.tagName === 'INPUT') {
      editor.value = text;
    } else {
      editor.innerText = text;
    }
    editor.dispatchEvent(new Event('input', { bubbles: true }));
    editor.dispatchEvent(new Event('change', { bubbles: true }));
    setTimeout(function() {
      var sendBtn = document.querySelector('.btn-send,button.btn-send,.chat-op .btn-send,.send-btn');
      if (sendBtn && !sendBtn.disabled) {
        sendBtn.click();
      } else {
        editor.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true }));
      }
    }, 180);
    return true;
  }

  var lastAutoSentChatKey = '';
  function mountChatGreetBar() {
    if (!document.body) return;
    var existing = document.getElementById('bh-chat-greet-bar');
    if (!isBossChatPage()) {
      if (existing) existing.style.display = 'none';
      return;
    }
    var list = loadPendingGreets();
    var headerText = ((document.querySelector('.chat-conversation .base-info,.chat-user .base-info,.position-content,.chat-record .position-info,.top-info') || {}).textContent || '').trim();
    var matchedIdx = -1;
    if (headerText && list.length) {
      var hLow = headerText.toLowerCase();
      for (var i = 0; i < list.length; i++) {
        var it = list[i];
        var cOk = it.company && it.company.length >= 2 && hLow.indexOf(it.company.toLowerCase()) !== -1;
        var tOk = it.title && it.title.length >= 3 && hLow.indexOf(it.title.slice(0, 6).toLowerCase()) !== -1;
        if (cOk || tOk) {
          matchedIdx = i;
          break;
        }
      }
    }
    if (matchedIdx === -1 && list.length > 0) {
      matchedIdx = 0;
    }
    if (matchedIdx === -1) {
      if (existing) existing.style.display = 'none';
      return;
    }
    var item = list[matchedIdx];
    if (!existing) {
      existing = document.createElement('div');
      existing.id = 'bh-chat-greet-bar';
      existing.style.cssText = 'position:fixed;right:24px;bottom:22px;z-index:2147483640;max-width:460px;background:rgba(255,255,255,0.97);backdrop-filter:blur(16px);border:1px solid rgba(0,190,189,0.35);border-radius:12px;box-shadow:0 8px 28px rgba(15,23,42,0.14);padding:10px 14px;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI","Microsoft YaHei",sans-serif;font-size:12.5px;color:#1d1d1f;';
      document.body.appendChild(existing);
    }
    existing.style.display = '';
    var autoSendOn = localStorage.getItem('__BH_CHAT_AUTOSEND__') === '1';
    var safeHead = (item.company + ' · ' + item.title).replace(/&/g, '&amp;').replace(/</g, '&lt;');
    var safeBody = item.text.replace(/&/g, '&amp;').replace(/</g, '&lt;');
    var sig = matchedIdx + '|' + (item.sent ? '1' : '0') + '|' + (autoSendOn ? '1' : '0') + '|' + item.ts;
    if (existing.getAttribute('data-sig') !== sig) {
      existing.setAttribute('data-sig', sig);
      existing.innerHTML =
        '<div style="display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:6px;">' +
          '<span style="font-weight:600;color:#0f172a;">✨ AI 破冰招呼语 · ' + safeHead + (item.sent ? ' <span style="color:#15803d;">(已发送)</span>' : '') + '</span>' +
          '<button type="button" id="bh-cg-close" style="border:none;background:transparent;cursor:pointer;color:#86868b;font-size:14px;">✕</button>' +
        '</div>' +
        '<div style="background:#f8fafc;border-radius:8px;padding:7px 9px;max-height:84px;overflow-y:auto;line-height:1.45;color:#334155;margin-bottom:8px;white-space:pre-wrap;">' + safeBody + '</div>' +
        '<div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">' +
          '<button type="button" id="bh-cg-send" style="cursor:pointer;border:none;border-radius:7px;padding:5px 12px;background:#00bebd;color:#fff;font-weight:600;font-size:12px;">🚀 一键发送到当前聊天</button>' +
          '<button type="button" id="bh-cg-copy" style="cursor:pointer;border:1px solid #d2d2d7;border-radius:7px;padding:5px 10px;background:#fff;color:#1d1d1f;font-size:12px;">📋 复制</button>' +
          '<label style="display:inline-flex;align-items:center;gap:4px;font-size:11.5px;color:#515154;cursor:pointer;margin-left:auto;"><input type="checkbox" id="bh-cg-auto"' + (autoSendOn ? ' checked' : '') + '> 匹配联系人自动补发</label>' +
        '</div>';
      existing.querySelector('#bh-cg-close').onclick = function() { existing.style.display = 'none'; };
      existing.querySelector('#bh-cg-copy').onclick = function() {
        try { navigator.clipboard.writeText(item.text); } catch (_) {}
        this.textContent = '已复制 ✓';
      };
      existing.querySelector('#bh-cg-auto').onchange = function() {
        localStorage.setItem('__BH_CHAT_AUTOSEND__', this.checked ? '1' : '0');
      };
      existing.querySelector('#bh-cg-send').onclick = function() {
        if (sendTextToBossChat(item.text)) {
          var latest = loadPendingGreets();
          if (latest[matchedIdx]) {
            latest[matchedIdx].sent = true;
            savePendingGreets(latest);
          }
          this.textContent = '✅ 已发送到聊天';
        } else {
          this.textContent = '请先点开左侧对话';
        }
      };
    }
    if (autoSendOn && !item.sent && headerText) {
      var chatKey = item.company + '|' + item.title + '|' + item.ts;
      var hLow2 = headerText.toLowerCase();
      var exactMatch = (item.company && item.company.length >= 2 && hLow2.indexOf(item.company.toLowerCase()) !== -1) ||
        (item.title && item.title.length >= 3 && hLow2.indexOf(item.title.slice(0, 6).toLowerCase()) !== -1);
      if (exactMatch && lastAutoSentChatKey !== chatKey) {
        lastAutoSentChatKey = chatKey;
        if (sendTextToBossChat(item.text)) {
          var latest2 = loadPendingGreets();
          if (latest2[matchedIdx]) {
            latest2[matchedIdx].sent = true;
            savePendingGreets(latest2);
          }
        }
      }
    }
  }

  function tryMount() {
    mountBossBar();
    mountChatGreetBar();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', tryMount, { once: true });
  } else {
    tryMount();
  }
  setInterval(tryMount, 1500);
})();"#;
