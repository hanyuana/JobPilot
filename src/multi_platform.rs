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
      cardSelectors: '.job-card-pc-container,.job-list-item,[data-selector="job-card"],.job-card-left-box,[class*="job-card-pc"],.rec-job-card,[class*="job-detail-card"]',
      titleSelectors: '.job-title-box .ellipsis-1,.job-title-box,[class*="job-title"],.ellipsis-1,a[href*="/job/"],a[href*="/a/"]',
      companySelectors: '.company-name,.job-company-info-box .ellipsis-1,[class*="company-name"],a[href*="/company/"]',
      applyBtnRe: /^(立即沟通|聊一聊|和TA聊聊|和ta聊聊|打招呼|投递简历|立即投递|申请职位|快速投递|一键投递)$/,
      doneBtnRe: /(已沟通|已投递|已申请|继续沟通|已打招呼)/,
      confirmModalRe: /^(确认投递|立即投递|发送简历|投递简历|确定|确认|发送)$/,
      closeDrawerRe: /^(继续浏览|继续逛逛|留在此页|知道了|稍后再说|关闭)$/
    };
  } else if (host === 'iguopin.com' || host.endsWith('.iguopin.com')) {
    platform = {
      name: '国聘',
      cardSelectors: '.job-item,.position-item,.job-card,.el-card',
      titleSelectors: '.job-name,.position-name,a[href*="/job/"],h3,h4',
      companySelectors: '.company-name,.org-name,[class*="company"]',
      applyBtnRe: /^(投递简历|立即投递|立即申请|申请职位|投递)$/,
      doneBtnRe: /(已投递|已申请)/,
      confirmModalRe: /^(确认投递|立即投递|确定)$/
    };
  } else if (host === 'yingjiesheng.com' || host.endsWith('.yingjiesheng.com')) {
    platform = {
      name: '应届生求职网',
      cardSelectors: '.job-item,.list-item,.search-list-item,.joblist-item',
      titleSelectors: '.job-name,.title,a[href*="/job"],h3,h4',
      companySelectors: '.company-name,.corp-name,[class*="company"]',
      applyBtnRe: /^(立即申请|申请职位|投递简历|立即投递)$/,
      doneBtnRe: /(已申请|已投递)/,
      confirmModalRe: /^(确认投递|立即申请|确定)$/
    };
  } else if (host === 'zhaopin.com' || host.endsWith('.zhaopin.com')) {
    platform = {
      name: '智联招聘',
      cardSelectors: '.joblist-box__item,.positionlist__item,.jobinfo,.position-card,[class*="joblist-box__item"],[class*="position-card"],[class*="job-card"],.recommend-list .item',
      titleSelectors: '.jobinfo__name,.iteminfo__line1__jobname__name,.position-card__job-name,[class*="jobname"],[class*="job-name"],a[href*="jobdetail"],a[href*="/CC"]',
      companySelectors: '.companyinfo__name,.iteminfo__line1__compname__name,.company-name,[class*="compname"],[class*="company-name"],a[href*="company"]',
      applyBtnRe: /^(申请职位|立即申请|立即投递|投递简历|立即沟通|打招呼|聊一聊|申请|投递)$/,
      doneBtnRe: /(已投递|已申请|已沟通|已打招呼|继续沟通)/,
      confirmModalRe: /^(确认投递|立即申请|投递简历|确定|确认|发送)$/,
      closeDrawerRe: /^(继续浏览|继续找工作|知道了|关闭|留在此页)$/,
      batchApplyRe: /^(申请职位|批量申请|一键投递|投递选中职位|立即投递)$/
    };
  } else if (host === '51job.com' || host.endsWith('.51job.com')) {
    platform = {
      name: '前程无忧 51Job',
      cardSelectors: '.joblist-item,.j_joblist .e,.sensors_exposure',
      titleSelectors: '.jname,.job-name,a[href*="/job/"]',
      companySelectors: '.cname,.company-name,[class*="company"]',
      applyBtnRe: /^(申请职位|立即申请|投递简历|立即投递|聊一聊)$/,
      doneBtnRe: /(已申请|已投递)/,
      confirmModalRe: /^(确认投递|立即申请|确定)$/
    };
  } else if (host === 'maimai.cn' || host.endsWith('.maimai.cn')) {
    platform = {
      name: '脉脉',
      cardSelectors: '[class*="job-card"],[class*="jobItem"],.job-list-item,.card-item',
      titleSelectors: '[class*="job-name"],[class*="jobTitle"],a[href*="/job"],h3,h4',
      companySelectors: '[class*="company"],[class*="org"],[class*="brand"]',
      applyBtnRe: /^(立即沟通|聊一聊|投递简历|立即投递|申请职位|和TA聊聊)$/,
      doneBtnRe: /(已沟通|已投递|已申请|继续沟通)/,
      confirmModalRe: /^(确认投递|发送简历|确定|确认)$/
    };
  } else if (host === 'lagou.com' || host.endsWith('.lagou.com')) {
    platform = {
      name: '拉勾',
      cardSelectors: '[class*="item__"],.con_list_item,.job-card,.position-card',
      titleSelectors: '[class*="p-top"] a,.position_link,a[href*="/jobs/"]',
      companySelectors: '[class*="company-name"] a,.company_name a,[class*="company"]',
      applyBtnRe: /^(投个简历|立即投递|投递简历|聊一聊|立即沟通|申请职位)$/,
      doneBtnRe: /(已投递|已沟通|已申请)/,
      confirmModalRe: /^(确认投递|投递简历|确定|确认)$/
    };
  } else if (host === 'linkedin.com' || host.endsWith('.linkedin.com')) {
    platform = {
      name: '领英 LinkedIn',
      safeSemiAuto: true,
      cardSelectors: '.jobs-search-results__list-item,.job-card-container,li[data-occludable-job-id]',
      titleSelectors: '.job-card-list__title,.job-card-container__link,a[href*="/jobs/view/"]',
      companySelectors: '.job-card-container__primary-description,.artdeco-entity-lockup__subtitle',
      applyBtnRe: /^(Easy Apply|简易申请|Apply|立即申请)$/i,
      doneBtnRe: /(Applied|已申请)/i,
      confirmModalRe: /^(Submit application|提交申请)$/i
    };
  }

  if (!platform) return;
  window.__BH_MULTI_PLATFORM_HELPER__ = true;

  var OUTSOURCE_RE = /软通动力|中软国际|法本|博彦|文思海辉|东软|润和软件|诚迈科技|德科|科锐|锐仕方达|中科创达|微创软件|纬创软件|汉得信息|神州信息|神州数码|宇信科技|高伟达|中科软|佰钧成|亿达|柯莱特|华路时代|易思博|科蓝|长亮科技|信雅达|南天信息|FESCO|外企德科|万宝盛华|任仕达|中智|人力派遣|劳务派遣|外包|驻场|派驻|外派|华为OD|某大型|某知名|某互联网|free岗|freelance|兼职|短期|外聘|\d+\s*个月/i;
  var CAMPUS_RE = /校招|校园招聘|应届|202\d届|2[4-9]届|实习生?|暑期实习|寒假实习|管培生|毕业生/i;
  var SOFT_WHITELIST_RE = /前端|后端|全栈|开发|研发|架构|程序员|软件|web|h5|vue|react|angular|node|typescript|javascript|小程序|uniapp|flutter|java|python|golang|\bgo\b|rust|c\+\+|c#|php|android|ios|算法|大模型|ai|测试|qa|运维|devops|dba|数据|安全|技术|工程师/i;
  var NON_TECH_TITLE_RE = /汽车美容|汽车维修|汽车销售|汽修|美容师|美发|美甲|纹绣|洗车|贴膜|打蜡|钣金|喷漆|机修|修理工|维修工|司机|货车|代驾|外卖|快递|骑手|保安|保洁|阿姨|月嫂|育儿嫂|护工|厨师|切配|洗碗|服务员|迎宾|收银|店员|导购|理货|仓管|搬运|装卸|普工|操作工|流水线|焊工|电工|木工|水电工|泥瓦|装修工|施工员|监理|造价|土建|暖通|消防员|房产中介|置业顾问|房产销售|经纪人|保险销售|贷款|催收|电销|网销|地推|招商|加盟|商务拓展|销售代表|销售专员|客服|话务|主播|带货|助播|模特|礼仪|演艺|按摩|足疗|推拿|理疗|养生|健身教练|瑜伽|舞蹈|助教|教务|招生|课程顾问|原画|主美|美术|平面设计|美工|插画|3d建模|动画师|视频剪辑|摄影|摄像|后期|文案|新媒体运营|行政|前台|文员|助理|秘书|财务|会计|出纳|审计|税务|人事|招聘专员|法务|律师|酒店前台|酒店服务|餐饮服务|护士|医生|药师|宠物美容|养殖/i;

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

  var runtimeCfg = {
    customBlacklist: [],
    appliedCompanies: [],
    dailyLimit: 80,
    todayCount: 0
  };
  var dedupApplied = true;
  var autoNextPage = true;

  function parseSalaryRangeK(text) {
    var s = String(text || '');
    var km = s.match(/(\d+)\s*[-~]\s*(\d+)\s*[kK]/);
    if (km) return { minK: parseInt(km[1], 10) || 0, maxK: parseInt(km[2], 10) || 0, raw: km[0] };
    var wm = s.match(/(\d+(?:\.\d+)?)\s*[-~]\s*(\d+(?:\.\d+)?)\s*万/);
    if (wm) {
      return {
        minK: Math.round((parseFloat(wm[1]) || 0) * 10),
        maxK: Math.round((parseFloat(wm[2]) || 0) * 10),
        raw: wm[0]
      };
    }
    var qm = s.match(/(\d+(?:\.\d+)?)\s*[-~]\s*(\d+(?:\.\d+)?)\s*千/);
    if (qm) {
      return {
        minK: Math.round(parseFloat(qm[1]) || 0),
        maxK: Math.round(parseFloat(qm[2]) || 0),
        raw: qm[0]
      };
    }
    return { minK: 0, maxK: 0, raw: '' };
  }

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
      '.soupager__btn:not(.soupager__btn--disable)',
      'button.btn-next:not([disabled])',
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
      '#bh-mp-root{position:fixed;right:20px;top:74px;z-index:2147483640;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI","Microsoft YaHei",sans-serif;font-size:13px;color:#0f172a;}',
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
      '.bh-mp-dup-badge{display:inline-block;margin-left:6px;padding:1px 6px;border-radius:999px;background:#fef3c7;color:#b45309;font-size:11px;font-weight:600;}',
      '.bh-mp-ai-badge{display:inline-block;margin-left:6px;padding:1px 6px;border-radius:999px;font-size:11px;font-weight:600;}',
      '.bh-mp-ai-badge.ok{background:#dcfce7;color:#15803d;}',
      '.bh-mp-ai-badge.skip{background:#f1f5f9;color:#64748b;}'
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
      '<div class="bh-mp-hdr"><span>⚡ JobPilot · ' + platform.name + ' AI 投递</span><button type="button" class="bh-mp-close" title="折叠">✕</button></div>' +
      '<div class="bh-mp-body">' +
        '<div class="bh-mp-row"><label style="display:flex;align-items:center;gap:4px;cursor:pointer;font-size:12px;"><input id="bh-mp-outsource" type="checkbox"> 屏蔽外包/Free</label><label style="display:flex;align-items:center;gap:4px;cursor:pointer;font-size:12px;"><input id="bh-mp-autonext" type="checkbox" checked> 自动翻页</label><span id="bh-mp-stat" class="bh-mp-stat" style="margin-left:auto;"></span></div>' +
        '<div class="bh-mp-row"><label style="display:flex;align-items:center;gap:4px;cursor:pointer;font-size:12px;"><input id="bh-mp-ai-en" type="checkbox"> 🤖 AI筛选打分</label><span style="font-size:12px;color:#64748b;">最低分</span><input id="bh-mp-ai-min" class="bh-mp-input" type="number" min="1" max="100" value="65" style="flex:0 0 54px;min-width:54px;padding:3px 6px;"></div>' +
        '<div class="bh-mp-row"><input id="bh-mp-kw" class="bh-mp-input" type="text" placeholder="目标岗位词(模糊匹配,如 前端开发)"></div>' +
        '<div class="bh-mp-row"><input id="bh-mp-city" class="bh-mp-input" type="text" placeholder="限制城市/地区(如 北京 或 北京,上海)"></div>' +
        '<div class="bh-mp-row"><span style="font-size:12px;color:#64748b;">月薪(K)</span><input id="bh-mp-sal-min" class="bh-mp-input" type="number" min="0" max="200" placeholder="最低" style="flex:0 0 64px;min-width:64px;padding:3px 6px;"><span style="color:#94a3b8;">~</span><input id="bh-mp-sal-max" class="bh-mp-input" type="number" min="0" max="300" placeholder="最高" style="flex:0 0 64px;min-width:64px;padding:3px 6px;"></div>' +
        '<div class="bh-mp-row">' +
          '<button id="bh-mp-batch" type="button" class="bh-mp-btn primary">' + (platform.safeSemiAuto ? '🛡️ 半自动定位下一岗' : '▶ 开始 AI 自动投递') + '</button>' +
          '<span id="bh-mp-batch-status" class="bh-mp-stat">' + (platform.safeSemiAuto ? '领英防封保护模式' : '') + '</span>' +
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
    var chkAi = panel.querySelector('#bh-mp-ai-en');
    var aiMinInput = panel.querySelector('#bh-mp-ai-min');
    var kwInput = panel.querySelector('#bh-mp-kw');
    var cityInput = panel.querySelector('#bh-mp-city');
    var salMinInput = panel.querySelector('#bh-mp-sal-min');
    var salMaxInput = panel.querySelector('#bh-mp-sal-max');
    var statEl = panel.querySelector('#bh-mp-stat');
    var batchBtn = panel.querySelector('#bh-mp-batch');
    var batchStatus = panel.querySelector('#bh-mp-batch-status');
    var scoreBtn = panel.querySelector('#bh-mp-ai-score');
    var greetBtn = panel.querySelector('#bh-mp-ai-greet');
    var copyBtn = panel.querySelector('#bh-mp-copy');
    var outBox = panel.querySelector('#bh-mp-out');

    chkOut.checked = localStorage.getItem('__BH_FILTER_OUTSOURCE__') !== '0';
    chkNext.checked = localStorage.getItem('__BH_MP_AUTONEXT__') !== '0';
    chkAi.checked = localStorage.getItem('__BH_MP_AI_ENABLE__') !== '0';
    aiMinInput.value = localStorage.getItem('__BH_MP_AI_MIN__') || '65';
    autoNextPage = chkNext.checked;
    kwInput.value = localStorage.getItem('__BH_INCLUDE_KW__') || '';
    cityInput.value = localStorage.getItem('__BH_TARGET_CITY__') || '';
    salMinInput.value = localStorage.getItem('__BH_MP_SAL_MIN__') || '';
    salMaxInput.value = localStorage.getItem('__BH_MP_SAL_MAX__') || '';
    cityInput.oninput = function() { localStorage.setItem('__BH_TARGET_CITY__', cityInput.value.trim()); applyDomFilter(); };
    salMinInput.oninput = function() { localStorage.setItem('__BH_MP_SAL_MIN__', salMinInput.value.trim()); applyDomFilter(); };
    salMaxInput.oninput = function() { localStorage.setItem('__BH_MP_SAL_MAX__', salMaxInput.value.trim()); applyDomFilter(); };
    chkNext.onchange = function() {
      autoNextPage = chkNext.checked;
      localStorage.setItem('__BH_MP_AUTONEXT__', chkNext.checked ? '1' : '0');
    };
    chkAi.onchange = function() {
      localStorage.setItem('__BH_MP_AI_ENABLE__', chkAi.checked ? '1' : '0');
    };
    aiMinInput.onchange = function() {
      localStorage.setItem('__BH_MP_AI_MIN__', String(parseInt(aiMinInput.value, 10) || 65));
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
      var fuzzyKws = expandFuzzyKeywords(kwInput.value || '');
      var customBl = runtimeCfg.customBlacklist || [];
      var total = cards.length;
      var hidden = 0;
      var minSal = parseInt(salMinInput.value, 10) || 0;
      var maxSal = parseInt(salMaxInput.value, 10) || 0;
      var targetCities = String(cityInput.value || '').split(/[,，\s、\/]+/).map(function(s) { return s.trim().replace(/[市区]$/, '').toLowerCase(); }).filter(Boolean);
      for (var i = 0; i < cards.length; i++) {
        var card = cards[i];
        var fullText = card.textContent || '';
        var lowerFull = fullText.toLowerCase();
        var titleNode = card.querySelector(platform.titleSelectors);
        var cleanTitle = ((titleNode && titleNode.textContent) || fullText.slice(0, 80)).trim();
        var matchHaystack = (cleanTitle + ' ' + fullText.slice(0, 180)).toLowerCase();
        var hide = false;
        if (chkOut.checked && OUTSOURCE_RE.test(fullText)) hide = true;
        if (!hide && CAMPUS_RE.test(cleanTitle)) hide = true;
        if (!hide && NON_TECH_TITLE_RE.test(cleanTitle) && !SOFT_WHITELIST_RE.test(cleanTitle)) hide = true;
        if (!hide && targetCities.length > 0 && !targetCities.some(function(c) { return lowerFull.indexOf(c) !== -1; })) {
          hide = true;
        }
        if (!hide && (minSal > 0 || maxSal > 0)) {
          var sr = parseSalaryRangeK(fullText.slice(0, 260));
          if (minSal > 0 && sr.minK > 0 && sr.minK < minSal) hide = true;
          if (maxSal > 0 && sr.minK > 0 && sr.minK > maxSal) hide = true;
        }
        if (!hide && customBl.length > 0 && customBl.some(function(b) { return b && lowerFull.indexOf(b.toLowerCase()) !== -1; })) {
          hide = true;
        }
        if (!hide && fuzzyKws.length > 0 && !fuzzyKws.some(function(k) { return matchHaystack.indexOf(k) !== -1; })) {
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

    // Real-DOM AI auto-delivery runner (Liepin, Zhaopin, IGuopin, Yingjiesheng, 51Job)
    var running = false;
    var stopFlag = false;
    var deliveredCards = new WeakSet();
    var roundProcessed = new WeakSet();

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

    function callAiPromise(mode, pageTitle, jdText) {
      return new Promise(function(resolve) {
        var reqId = 'mpai-' + (++aiSeq) + '-' + Date.now();
        var timer = setTimeout(function() {
          aiCallbacks.delete(reqId);
          resolve({ ok: false, text: 'AI 请求超时' });
        }, 45000);
        aiCallbacks.set(reqId, function(ok, text) {
          clearTimeout(timer);
          resolve({ ok: ok, text: text });
        });
        postIpc({
          kind: 'ai:quick-assist',
          requestId: reqId,
          mode: mode,
          platform: platform.name,
          pageTitle: pageTitle,
          jdText: jdText
        });
      });
    }

    function markCardAi(card, ok, label) {
      if (!card) return;
      var titleNode = card.querySelector(platform.titleSelectors);
      if (!titleNode) return;
      var old = titleNode.querySelector('.bh-mp-ai-badge');
      if (old) old.remove();
      var span = document.createElement('span');
      span.className = 'bh-mp-ai-badge ' + (ok ? 'ok' : 'skip');
      span.textContent = label;
      titleNode.appendChild(span);
    }

    function findApplyBtnInCard(card) {
      var scope = card || document;
      var btns = scope.querySelectorAll('button,a,[role="button"],span[class*="btn"],div[class*="btn"],div[class*="chat"],span[class*="chat"],div[class*="apply"],span[class*="apply"]');
      var hiddenMatch = null;
      for (var i = 0; i < btns.length; i++) {
        var b = btns[i];
        if (root.contains(b)) continue;
        if (b.children && b.children.length > 3) continue;
        var txt = (b.textContent || '').replace(/\s+/g, '').trim();
        if (!txt || txt.length > 10) continue;
        if (platform.doneBtnRe.test(txt)) return { done: true, el: null };
        if (platform.applyBtnRe.test(txt)) {
          if (b.offsetParent !== null) return { done: false, el: b };
          if (!hiddenMatch) hiddenMatch = b;
        }
      }
      if (hiddenMatch) {
        try {
          hiddenMatch.style.visibility = 'visible';
          hiddenMatch.style.opacity = '1';
          hiddenMatch.style.pointerEvents = 'auto';
          if (getComputedStyle(hiddenMatch).display === 'none') {
            hiddenMatch.style.display = 'inline-flex';
          }
        } catch (_) {}
        return { done: false, el: hiddenMatch };
      }
      return { done: false, el: null };
    }

    function findDetailPaneApplyBtn() {
      var panes = document.querySelectorAll('.job-detail,.position-detail,.detail-box,[class*="job-detail"],[class*="position-detail"],[class*="detail-container"]');
      for (var p = 0; p < panes.length; p++) {
        var pane = panes[p];
        if (root.contains(pane) || pane.offsetParent === null) continue;
        var res = findApplyBtnInCard(pane);
        if (res.done || res.el) return res;
      }
      return { done: false, el: null };
    }

    async function tryCheckboxBatchApply(card) {
      if (!platform.batchApplyRe) return false;
      var cb = card.querySelector('input[type="checkbox"],.el-checkbox__input,.ant-checkbox-input,[class*="checkbox"]');
      if (!cb) return false;
      try {
        // 先取消页面中其他已勾选的卡片复选框，避免重复投递
        var allCbs = document.querySelectorAll(platform.cardSelectors);
        for (var i = 0; i < allCbs.length; i++) {
          if (allCbs[i] === card) continue;
          var other = allCbs[i].querySelector('input[type="checkbox"]:checked');
          if (other) other.click();
        }
        var inputCb = card.querySelector('input[type="checkbox"]');
        if (inputCb) {
          if (!inputCb.checked) inputCb.click();
        } else {
          cb.click();
        }
        await sleepInterruptible(350);
        var globalBtns = document.querySelectorAll('button,a,[role="button"],div[class*="btn"],span[class*="btn"]');
        for (var j = 0; j < globalBtns.length; j++) {
          var gb = globalBtns[j];
          if (root.contains(gb) || card.contains(gb) || gb.offsetParent === null) continue;
          var txt = (gb.textContent || '').replace(/\s+/g, '').trim();
          if (txt && txt.length <= 10 && platform.batchApplyRe.test(txt)) {
            gb.click();
            return true;
          }
        }
      } catch (_) {}
      return false;
    }

    async function handlePostApplyModal() {
      await sleepInterruptible(850);
      if (stopFlag) return;
      var modals = document.querySelectorAll('.ant-modal,.ant-drawer,.el-dialog,.el-drawer,[role="dialog"],[class*="modal"],[class*="dialog"],[class*="popup"],[class*="drawer"],[class*="im-ui"]');
      for (var i = 0; i < modals.length; i++) {
        var m = modals[i];
        if (root.contains(m) || m.offsetParent === null) continue;
        var btns = m.querySelectorAll('button,a,[role="button"],span[class*="btn"],div[class*="btn"]');
        for (var j = 0; j < btns.length; j++) {
          var b = btns[j];
          if (b.offsetParent === null) continue;
          var txt = (b.textContent || '').replace(/\s+/g, '').trim();
          if (platform.confirmModalRe && platform.confirmModalRe.test(txt)) {
            b.click();
            await sleepInterruptible(650);
            break;
          }
        }
      }
      // 自动关闭猎聘/智联弹出的聊天抽屉或成功提示窗，防止遮挡后续卡片
      await sleepInterruptible(450);
      if (stopFlag) return;
      var overlays = document.querySelectorAll('.ant-modal,.ant-drawer,.el-dialog,.el-drawer,[role="dialog"],[class*="im-ui"],[class*="chat-drawer"],[class*="chat-dialog"]');
      for (var k = 0; k < overlays.length; k++) {
        var ov = overlays[k];
        if (root.contains(ov) || ov.offsetParent === null) continue;
        if (platform.closeDrawerRe) {
          var cBtns = ov.querySelectorAll('button,a,[role="button"]');
          var closed = false;
          for (var c = 0; c < cBtns.length; c++) {
            var ct = (cBtns[c].textContent || '').replace(/\s+/g, '').trim();
            if (platform.closeDrawerRe.test(ct)) {
              cBtns[c].click();
              closed = true;
              break;
            }
          }
          if (closed) continue;
        }
        var closeIcon = ov.querySelector('.ant-drawer-close,.ant-modal-close,.el-dialog__headerbtn,.el-drawer__close-btn,[class*="close-btn"],[aria-label="Close"],[aria-label="关闭"]');
        if (closeIcon && closeIcon.offsetParent !== null) {
          closeIcon.click();
        }
      }
    }

    document.addEventListener('keydown', function(e) {
      if (e.key === 'Escape' && running) {
        stopFlag = true;
        batchBtn.textContent = '⏹ 正在停止...';
        batchStatus.textContent = '已按 Esc 紧急停止';
      }
    });

    batchBtn.onclick = async function() {
      if (running) {
        stopFlag = true;
        batchBtn.textContent = '⏹ 正在停止...';
        batchStatus.textContent = '正在停止...';
        return;
      }
      var mustKws = expandFuzzyKeywords(kwInput.value || '');
      if (mustKws.length === 0) {
        batchStatus.textContent = '请先填目标岗位词再投递！';
        kwInput.style.borderColor = '#ef4444';
        kwInput.focus();
        setTimeout(function() { kwInput.style.borderColor = ''; }, 3000);
        return;
      }
      running = true;
      stopFlag = false;
      roundProcessed = new WeakSet();
      batchBtn.className = 'bh-mp-btn danger';
      batchBtn.textContent = '⏹ 停止投递 (Esc)';
      var totalClicked = 0;
      var totalSkipped = 0;
      var pageTurns = 0;
      var aiMinScore = parseInt(aiMinInput.value, 10) || 65;

      while (!stopFlag) {
        if (detectCaptchaVisible()) {
          postIpc({ kind: 'boss:verification-required', message: platform.name + ' 触发安全验证，已自动暂停批量投递' });
          batchStatus.textContent = '触发验证码已暂停';
          break;
        }
        if (Math.max(runtimeCfg.todayCount, totalClicked) >= runtimeCfg.dailyLimit) {
          batchStatus.textContent = '已达今日上限 (' + runtimeCfg.dailyLimit + ')';
          break;
        }

        applyDomFilter();
        var cards = Array.from(document.querySelectorAll(platform.cardSelectors)).filter(function(c) {
          return !deliveredCards.has(c)
            && !roundProcessed.has(c)
            && !c.classList.contains('bh-mp-filtered')
            && c.dataset.bhCrossDup !== '1'
            && c.offsetParent !== null;
        });

        if (!cards.length) {
          var allMatchedCards = document.querySelectorAll(platform.cardSelectors).length;
          if (allMatchedCards === 0) {
            batchStatus.textContent = '未检测到职位列表，请先在页面搜索职位';
            break;
          }
          if (!autoNextPage || pageTurns >= 10) {
            batchStatus.textContent = totalClicked > 0 ? ('完成（已投 ' + totalClicked + ' · 跳过 ' + totalSkipped + '）') : '本页无可投递岗位（请检查关键词/城市筛选）';
            break;
          }
          var nextBtn = findNextPageButton();
          if (!nextBtn) {
            batchStatus.textContent = '已到最后一页（已投 ' + totalClicked + '）';
            break;
          }
          pageTurns++;
          batchStatus.textContent = '自动翻第 ' + (pageTurns + 1) + ' 页...';
          nextBtn.click();
          await sleepInterruptible(3200);
          continue;
        }

        for (var j = 0; j < cards.length; j++) {
          if (stopFlag) break;
          if (detectCaptchaVisible()) {
            postIpc({ kind: 'boss:verification-required', message: platform.name + ' 触发安全验证，已自动暂停批量投递' });
            stopFlag = true;
            batchStatus.textContent = '触发验证码已暂停';
            break;
          }
          if (Math.max(runtimeCfg.todayCount, totalClicked) >= runtimeCfg.dailyLimit) {
            stopFlag = true;
            batchStatus.textContent = '已达今日上限 (' + runtimeCfg.dailyLimit + ')';
            break;
          }

          var card = cards[j];
          roundProcessed.add(card);
          var titleNode = card.querySelector(platform.titleSelectors);
          var jobTitle = ((titleNode && titleNode.textContent) || '').replace(/✓\s*已投过/g, '').trim().slice(0, 60);
          var compNode = card.querySelector(platform.companySelectors || '[class*="company"],[class*="brand"],[class*="corp"],a[href*="company"]');
          var compName = ((compNode && compNode.textContent) || '').trim().slice(0, 48);
          var cardText = (card.innerText || card.textContent || '').replace(/\s+/g, ' ').trim();

          // 1. 触发卡片 hover，确保猎聘/智联隐藏的“聊一聊/申请职位”按钮显形
          try {
            card.scrollIntoView({ behavior: 'smooth', block: 'center' });
            card.dispatchEvent(new MouseEvent('mouseenter', { bubbles: true }));
            card.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
          } catch (_) {}
          await sleepInterruptible(350);
          if (stopFlag) break;

          var btnInfo = findApplyBtnInCard(card);
          if (btnInfo.done) {
            deliveredCards.add(card);
            totalSkipped++;
            markCardAi(card, false, '已投过');
            continue;
          }
          var applyBtn = btnInfo.el;
          var usedBatchCheckbox = false;

          // 如果卡片内没找到直接按钮：先尝试点击卡片非外链区展开右侧详情页按钮
          if (!applyBtn && !platform.safeSemiAuto) {
            var nonBlankTarget = card.querySelector('.job-card-left-box,.jobinfo__top,.position-card__top') || card;
            if (nonBlankTarget.tagName !== 'A') {
              try { nonBlankTarget.click(); } catch (_) {}
              await sleepInterruptible(850);
              if (stopFlag) break;
              var detailBtnInfo = findDetailPaneApplyBtn();
              if (detailBtnInfo.done) {
                deliveredCards.add(card);
                totalSkipped++;
                markCardAi(card, false, '已投过');
                continue;
              }
              applyBtn = detailBtnInfo.el;
            }
          }

          if (!applyBtn && !platform.batchApplyRe) {
            totalSkipped++;
            markCardAi(card, false, '无投递按钮');
            continue;
          }

          // 2. AI 实时匹配度打分筛选（复用 Rust 已配置的 DeepSeek/豆包/Ollama/Magpie）
          if (chkAi.checked) {
            batchStatus.textContent = 'AI 评估：' + (jobTitle || '当前岗位').slice(0, 14) + '...';
            var aiRes = await callAiPromise('score', jobTitle + ' - ' + compName, cardText.slice(0, 1200));
            if (stopFlag) break;
            if (!aiRes.ok) {
              outBox.classList.add('show');
              outBox.textContent = '⚠️ AI 调用失败：' + aiRes.text + '\n（请先在顶部「🤖 AI / 高德」配置模型，或取消勾选「AI筛选打分」直接按关键词投递）';
              stopFlag = true;
              batchStatus.textContent = 'AI 未配置已暂停';
              break;
            }
            var scoreMatch = String(aiRes.text || '').match(/(\d{1,3})\s*分/);
            var score = scoreMatch ? parseInt(scoreMatch[1], 10) : 75;
            if (score < aiMinScore) {
              totalSkipped++;
              markCardAi(card, false, 'AI ' + score + '分跳过');
              batchStatus.textContent = '已投 ' + totalClicked + ' · 跳过 ' + totalSkipped;
              continue;
            }
            markCardAi(card, true, 'AI ' + score + '分✓');
          }

          // 3. 点击投递（支持单卡按钮、hover 隐藏按钮、右侧详情按钮、以及智联勾选批量投递）
          try {
            var srRec = parseSalaryRangeK(cardText.slice(0, 260));
            if (platform.safeSemiAuto) {
              card.style.outline = '2px solid #0a66c2';
              batchStatus.textContent = '已高亮匹配岗，请人工确认 Easy Apply（防领英封号）';
              postIpc({ kind: 'delivery:record', platform: platform.name, company: compName, jobTitle: jobTitle, salary: srRec.raw, jobDesc: cardText.slice(0, 1000) });
              stopFlag = true;
              break;
            }
            if (applyBtn) {
              applyBtn.click();
            } else {
              usedBatchCheckbox = await tryCheckboxBatchApply(card);
              if (!usedBatchCheckbox) {
                totalSkipped++;
                markCardAi(card, false, '无投递按钮');
                continue;
              }
            }
            await handlePostApplyModal();
            deliveredCards.add(card);
            totalClicked++;
            if (!chkAi.checked) markCardAi(card, true, '✓ 已投递');
            postIpc({ kind: 'delivery:record', platform: platform.name, company: compName, jobTitle: jobTitle, salary: srRec.raw, jobDesc: cardText.slice(0, 1000) });
            batchStatus.textContent = '已投 ' + totalClicked + ' · 跳过 ' + totalSkipped + '（今日 ' + Math.max(runtimeCfg.todayCount, totalClicked) + '/' + runtimeCfg.dailyLimit + '）';
          } catch (_) {}

          if (j + 1 < cards.length && !stopFlag) {
            var delay = 6500 + Math.floor(Math.random() * 5500);
            await sleepInterruptible(delay);
          }
        }

        if (stopFlag || !autoNextPage || pageTurns >= 10) break;
        var nextBtnAfter = findNextPageButton();
        if (!nextBtnAfter) break;
        pageTurns++;
        batchStatus.textContent = '本页完成，自动翻第 ' + (pageTurns + 1) + ' 页...';
        nextBtnAfter.click();
        await sleepInterruptible(3500);
      }

      running = false;
      batchBtn.className = 'bh-mp-btn primary';
      batchBtn.textContent = platform.safeSemiAuto ? '🛡️ 半自动定位下一岗' : '▶ 开始 AI 自动投递';
      if (!batchStatus.textContent) {
        batchStatus.textContent = '完成（已投 ' + totalClicked + ' · 跳过 ' + totalSkipped + '）';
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
