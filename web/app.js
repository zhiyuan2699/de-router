(function () {
  'use strict';

  const $ = (sel, root) => (root || document).querySelector(sel);
  const $$ = (sel, root) => Array.from((root || document).querySelectorAll(sel));

  const toast = $('#toast');
  let toastTimer = null;
  function showToast(message) {
    toast.textContent = message;
    toast.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toast.classList.remove('show'), 2200);
  }

  // 导航切换
  const navItems = $$('.nav-item');
  const pages = $$('.page');
  const crumb = $('#crumb');
  const sidebar = $('#sidebar');

  function activatePage(pageId, label) {
    pages.forEach(p => p.classList.toggle('active', p.id === 'page-' + pageId));
    navItems.forEach(item => item.classList.toggle('active', item.dataset.page === pageId));
    if (label) crumb.textContent = label;
    sidebar.classList.remove('open');
    window.scrollTo({ top: 0, behavior: 'smooth' });
  }

  navItems.forEach(item => {
    item.addEventListener('click', () => activatePage(item.dataset.page, item.dataset.crumb));
  });
  $$('[data-go]').forEach(link => {
    link.addEventListener('click', () => {
      const target = navItems.find(i => i.dataset.page === link.dataset.go);
      if (target) activatePage(target.dataset.page, target.dataset.crumb);
    });
  });
  $('#menuToggle').addEventListener('click', () => sidebar.classList.toggle('open'));

  // 顶部时钟
  const clock = $('#clock');
  function tickClock() {
    clock.textContent = new Date().toLocaleTimeString('zh-CN', { hour12: false });
  }
  tickClock();
  setInterval(tickClock, 1000);

  // 流量图
  const downLine = $('#downLine');
  const upLine = $('#upLine');
  const downArea = $('#downArea');
  const upArea = $('#upArea');
  const W = 640;
  const H = 200;
  const MAX = 110;

  function makeSeries(base, spread) {
    return Array.from({ length: 30 }, (_, i) => {
      const wave = Math.sin(i / 2.8) * spread * 0.5 + Math.cos(i / 5) * spread * 0.3;
      return Math.max(6, Math.min(MAX, base + wave + Math.random() * spread * 0.5));
    });
  }

  let downData = [];
  let upData = [];
  let deviceList = [];

  function points(series) {
    return series.map((v, i) => {
      const x = (i / (series.length - 1)) * W;
      const y = H - (v / MAX) * (H - 18) - 9;
      return x.toFixed(1) + ',' + y.toFixed(1);
    }).join(' ');
  }

  function area(series) {
    if (!series.length) return 'M0,' + H + ' L' + W + ',' + H + ' Z';
    return 'M0,' + H + ' L' + points(series).replace(/ /g, ' L') + ' L' + W + ',' + H + ' Z';
  }

  function renderChart() {
    const d = points(downData);
    const u = points(upData);
    downLine.setAttribute('points', d);
    upLine.setAttribute('points', u);
    downArea.setAttribute('d', area(downData));
    upArea.setAttribute('d', area(upData));
    const lastDown = downData.length ? downData[downData.length - 1] : 0;
    const lastUp = upData.length ? upData[upData.length - 1] : 0;
    if ($('#downNow')) $('#downNow').textContent = lastDown.toFixed(1);
    if ($('#upNow')) $('#upNow').textContent = lastUp.toFixed(1);
    if ($('#peakNow')) {
      const peak = Math.max(0, ...downData, ...upData);
      $('#peakNow').textContent = peak.toFixed(1);
    }
  }

  // 每 3 秒拉一次真实采样，不再用随机游走覆盖
  async function stepChart() {
    await loadTraffic();
  }

  renderChart();
  setInterval(stepChart, 3000);

  // 刷新按钮：重新拉取真实数据，不再生成随机数
  async function randomizeStats() {
    await loadStatus();
  }

  // API 数据层：后端不可用时自动保留演示数据
  function esc(value) {
    return String(value == null ? '' : value).replace(/[&<>"']/g, ch => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
    }[ch]));
  }

  // 登录态：Basic 认证凭据存在本机 localStorage，缺失或失效时弹出登录框
  function storedAuth() {
    try { return localStorage.getItem('panelAuth'); } catch (_) { return null; }
  }

  function authHeader() {
    return storedAuth();
  }

  let loginShown = false;

  function showLogin() {
    const mask = $('#loginMask');
    if (!mask) return;
    loginShown = true;
    mask.style.display = 'flex';
  }

  function hideLogin() {
    const mask = $('#loginMask');
    if (mask) mask.style.display = 'none';
    loginShown = false;
  }

  async function doLogin() {
    const user = ($('#loginUser').value || '').trim();
    const pass = $('#loginPass').value || '';
    const err = $('#loginErr');
    if (!user || !pass) {
      if (err) err.textContent = '请输入账号和密码';
      return;
    }
    const header = 'Basic ' + btoa(unescape(encodeURIComponent(user + ':' + pass)));
    try {
      const res = await fetch(new URL('/api/status', location.origin).toString(), {
        headers: { Authorization: header, Accept: 'application/json' },
        signal: AbortSignal.timeout(8000)
      });
      if (!res.ok) {
        if (err) err.textContent = '账号或密码不正确';
        return;
      }
    } catch (_) {
      if (err) err.textContent = '无法连接控制服务';
      return;
    }
    try { localStorage.setItem('panelAuth', header); } catch (_) {}
    hideLogin();
    if (err) err.textContent = '';
    loadAll();
    showToast('登录成功');
  }

  async function apiGet(path) {
    try {
      const headers = { Accept: 'application/json' };
      const auth = authHeader();
      if (auth) headers.Authorization = auth;
      const res = await fetch(new URL(path, location.origin).toString(), { headers });
      if (res.status === 401) {
        showLogin();
        return null;
      }
      if (!res.ok) return null;
      return await res.json();
    } catch (_) {
      return null;
    }
  }

  async function apiPost(path, body) {
    try {
      const headers = { 'Content-Type': 'application/json' };
      const auth = authHeader();
      if (auth) headers.Authorization = auth;
      const res = await fetch(new URL(path, location.origin).toString(), {
        method: 'POST',
        headers,
        body: JSON.stringify(body)
      });
      if (res.status === 401) {
        showLogin();
        return null;
      }
      if (!res.ok) return null;
      return await res.json();
    } catch (_) {
      return null;
    }
  }

  function markLive(live) {
    const el = $('#dataSource');
    if (!el) return;
    el.textContent = live ? '实时数据' : '未登录';
    el.classList.toggle('live', !!live);
  }

  // 综合健康评分：CPU / 内存 / 磁盘 / WAN / 代理内核，五项加权
  let healthState = { cpu: null, mem: null, disks: null, wan: null, proxy: null };

  function renderHealth() {
    if (!$('#healthScore')) return;
    const items = [];
    let score = 100;
    if (healthState.cpu != null) {
      const v = healthState.cpu;
      if (v >= 90) { score -= 20; items.push(['bad', 'CPU ' + v + '%']); }
      else if (v >= 70) { score -= 10; items.push(['warn', 'CPU ' + v + '%']); }
      else items.push(['ok', 'CPU ' + v + '%']);
    }
    if (healthState.mem != null) {
      const v = healthState.mem;
      if (v >= 92) { score -= 15; items.push(['bad', '内存 ' + v + '%']); }
      else if (v >= 80) { score -= 8; items.push(['warn', '内存 ' + v + '%']); }
      else items.push(['ok', '内存 ' + v + '%']);
    }
    if (Array.isArray(healthState.disks) && healthState.disks.length) {
      const worst = healthState.disks.slice().sort((a, b) => b.percent - a.percent)[0];
      const diskLabel = worst.mount === '/' ? '系统盘' : worst.mount;
      if (worst.percent >= 92) { score -= 12; items.push(['bad', diskLabel + ' ' + worst.percent + '%']); }
      else if (worst.percent >= 85) { score -= 6; items.push(['warn', diskLabel + ' ' + worst.percent + '%']); }
      else items.push(['ok', diskLabel + ' ' + worst.percent + '%']);
    }
    if (healthState.wan != null) {
      if (healthState.wan) items.push(['ok', 'WAN 在线']);
      else { score -= 30; items.push(['bad', 'WAN 断开']); }
    }
    if (healthState.proxy != null) {
      if (healthState.proxy) items.push(['ok', '代理内核正常']);
      else { score -= 10; items.push(['warn', '代理内核异常']); }
    }
    score = Math.max(0, Math.min(100, Math.round(score)));
    $('#healthScore').textContent = score;
    const levels = score >= 90 ? ['优秀', 'badge-ok', '#27ae60']
      : score >= 75 ? ['良好', 'badge-info', '#2f80ed']
      : score >= 60 ? ['一般', 'badge-warn', '#f2994a']
      : ['异常', 'badge-bad', '#eb5757'];
    const tag = $('#healthLevel');
    tag.textContent = levels[0];
    tag.className = 'badge ' + levels[1];
    const ring = $('#healthRing');
    if (ring) {
      ring.style.stroke = levels[2];
      ring.style.strokeDashoffset = (326.7 * (1 - score / 100)).toFixed(1);
    }
    $('#healthItems').innerHTML = items.map(i => `<span class="health-item ${i[0]}"><i></i>${esc(i[1])}</span>`).join('');
    const bad = items.filter(i => i[0] !== 'ok').map(i => i[1]);
    $('#healthHint').textContent = bad.length ? ('需关注：' + bad.join('、')) : '各项指标正常，系统运行平稳';
  }

  async function loadStatus() {
    const data = await apiGet('/api/status');
    if (!data) {
      markLive(false);
      return false;
    }
    if (data.uptime) $('#statUptime').textContent = data.uptime;
    if (typeof data.cpu === 'number') {
      $('#statCpu').textContent = data.cpu;
      $('#cpuBar').style.width = data.cpu + '%';
    }
    if (typeof data.memory === 'number') {
      $('#statMem').textContent = data.memory;
      $('#memBar').style.width = data.memory + '%';
    }
    if (typeof data.clients === 'number') $('#statClients').textContent = data.clients;
    if (typeof data.cpu === 'number') healthState.cpu = data.cpu;
    if (typeof data.memory === 'number') healthState.mem = data.memory;
    renderHealth();
    if ($('#statCpuFoot') && typeof data.cores === 'number') {
      const load = typeof data.load1 === 'number' ? data.load1.toFixed(2) : '--';
      $('#statCpuFoot').textContent = data.cores + ' 核 · 负载 ' + load;
    }
    if ($('#statClientsFoot')) $('#statClientsFoot').textContent = '局域网 ARP 表可见设备';
    markLive(true);
    return true;
  }

  // 系统硬件：CPU 温度 / 内存明细 / 磁盘容量
  function diskBarClass(percent) {
    if (percent >= 90) return 'danger';
    if (percent >= 75) return 'warn';
    return '';
  }

  async function loadSystem() {
    const data = await apiGet('/api/system');
    if (!data) return false;
    if ($('#hwCpuTemp')) {
      $('#hwCpuTemp').textContent = typeof data.cpu_temp === 'number' ? data.cpu_temp.toFixed(0) : '--';
    }
    if ($('#hwCpuModel')) $('#hwCpuModel').textContent = data.cpu_model || '--';
    if ($('#hwCores')) {
      const temps = Array.isArray(data.core_temps) ? data.core_temps.filter(v => typeof v === 'number') : [];
      const cores = temps.length
        ? (Math.min(...temps).toFixed(0) === Math.max(...temps).toFixed(0)
            ? Math.min(...temps).toFixed(0) + ' °C'
            : Math.min(...temps).toFixed(0) + '~' + Math.max(...temps).toFixed(0) + ' °C')
        : '--';
      $('#hwCores').textContent = (data.cores || '--') + ' 线程 · 各核 ' + cores;
    }
    if ($('#hwLoad')) {
      $('#hwLoad').textContent = '负载 ' + data.load1.toFixed(2) + ' / ' + data.load5.toFixed(2) + ' / ' + data.load15.toFixed(2)
        + ' · 运行 ' + (data.uptime || '--');
    }
    if (typeof data.mem_percent === 'number') {
      if ($('#hwMemPercent')) $('#hwMemPercent').textContent = data.mem_percent;
      if ($('#hwMemBar')) $('#hwMemBar').style.width = data.mem_percent + '%';
      if ($('#statMem')) $('#statMem').textContent = data.mem_percent;
      if ($('#memBar')) $('#memBar').style.width = data.mem_percent + '%';
    }
    if ($('#hwMemDetail')) $('#hwMemDetail').textContent = '已用 ' + data.mem_used + ' / 总计 ' + data.mem_total;
    if ($('#hwMemAvail')) $('#hwMemAvail').textContent = '可用 ' + data.mem_available;
    if ($('#statMemFoot')) $('#statMemFoot').textContent = data.mem_used + ' / ' + data.mem_total;
    if ($('#hwDisks') && Array.isArray(data.disks)) {
      $('#hwDisks').innerHTML = data.disks.map(d => `
        <div class="hw-disk-row">
          <div class="hw-disk-top"><b>${esc(d.mount)}</b><span>${d.percent}%</span></div>
          <div class="hw-disk-bar"><span class="${diskBarClass(d.percent)}" style="width:${Math.max(2, d.percent)}%"></span></div>
          <div class="hw-disk-sub">${esc(d.used)} / ${esc(d.total)} · 可用 ${esc(d.available)}</div>
        </div>`).join('');
    }
    if ($('#hwStamp')) {
      const now = new Date();
      $('#hwStamp').textContent = '更新于 ' + now.toLocaleTimeString('zh-CN', { hour12: false });
    }
    if ($('#statBootFoot') && data.boot_time && data.boot_time !== '--') {
      $('#statBootFoot').textContent = '最后一次启动：' + data.boot_time;
    }
    if (typeof data.mem_percent === 'number') healthState.mem = data.mem_percent;
    if (Array.isArray(data.disks)) healthState.disks = data.disks;
    renderHealth();
    return true;
  }

  loadSystem();
  setInterval(loadSystem, 5000);

  // 概览补充：WAN 线路卡 + 最近日志
  async function loadWanCard() {
    const list = $('#wanList');
    const data = await apiGet('/api/interfaces');
    if (!list || !Array.isArray(data)) return;
    const wans = data.filter(i => i.role === 'WAN');
    const status = await apiGet('/api/status');
    const pubIp = status && status.wan_ip ? status.wan_ip : '--';
    if ($('#wanBadge')) {
      $('#wanBadge').textContent = wans.length > 1 ? (wans.length + ' 条线路') : (wans.length === 1 ? '单线在线' : '无出口');
    }
    list.innerHTML = wans.length ? wans.map((w, idx) => {
      const parts = String(w.rx || '').split(' ');
      return `
      <div class="wan-item">
        <div class="wan-icon${idx ? ' wan-2' : ''}">W${idx + 1}</div>
        <div class="wan-info"><strong>WAN${idx + 1} · ${esc(w.name)}</strong><span>${esc(w.speed)} · ${esc(w.ip)} · 公网 ${esc(pubIp)}</span></div>
        <div class="wan-meta"><b>${esc(parts[0] || '0')}</b><small>${esc(parts[1] || 'B')} 累计</small></div>
        <span class="badge ${w.status === '未连接' ? 'badge-muted' : 'badge-ok'}">${esc(w.status || '正常')}</span>
      </div>`;
    }).join('') : '<div class="wan-item wan-off"><div class="wan-icon">W</div><div class="wan-info"><strong>未检测到出口线路</strong><span>请到「网络设置 / 接口设置」检查默认路由</span></div><span class="badge badge-muted">未知</span></div>';
    healthState.wan = wans.some(w => w.status !== '未连接' && w.status !== '未分配');
    renderHealth();
  }

  async function loadRecentLogs() {
    const box = $('#recentLogs');
    if (!box) return;
    const rows = await apiGet('/api/logs?limit=5');
    if (!Array.isArray(rows) || !rows.length) {
      box.innerHTML = '<li>暂无日志</li>';
      return;
    }
    box.innerHTML = rows.map(r => {
      const cls = r.level === '警告' ? 'warn' : (r.level === '错误' ? 'err' : 'info');
      return `<li><span class="log-time">${esc(r.time)}</span><span class="log-level ${cls}">${esc(r.level)}</span><span>${esc(r.text)}</span></li>`;
    }).join('');
  }

  // Mihomo 真实状态
  async function loadMihomo() {
    const data = await apiGet('/api/mihomo');
    if (!data) return false;
    const modeText = { rule: 'Rule', global: 'Global', direct: 'Direct' }[data.mode] || data.mode;
    if ($('#mhMode')) $('#mhMode').textContent = modeText;
    if ($('#mhVersion')) $('#mhVersion').textContent = '内核 ' + (data.version || '--');
    if ($('#mhNodes')) $('#mhNodes').textContent = data.node_count;
    if ($('#mhGroups')) $('#mhGroups').textContent = data.group_count + ' 个策略组';
    if ($('#mhRules')) $('#mhRules').textContent = data.rule_count;
    if ($('#mhPort')) $('#mhPort').textContent = '混合端口 ' + (data.mixed_port || '--');
    const groups = (Array.isArray(data.groups) ? data.groups : []).filter(g => g.kind !== 'Compatible');
    const main = groups.find(g => g.now && g.now !== 'DIRECT') || groups[0] || null;
    if ($('#mhCurrent')) $('#mhCurrent').textContent = main ? main.now : '--';
    if ($('#mhGroupName')) $('#mhGroupName').textContent = main ? main.name : '--';
    if ($('#mhListBody')) {
      $('#mhListBody').innerHTML = groups.length ? groups.map(g => `
        <tr><td>${esc(g.name)}</td><td>${esc(g.kind)}</td><td>${esc(g.now)}</td><td>${g.count}</td>
        <td><span class="badge ${g.name === 'GLOBAL' ? 'badge-muted' : 'badge-ok'}">${g.name === 'GLOBAL' ? '内置' : '正常'}</span></td></tr>`).join('')
        : '<tr><td colspan="5">没有读取到策略组</td></tr>';
    }
    if ($('#mhGroupBody')) {
      $('#mhGroupBody').innerHTML = `<tr><td>共 ${data.node_count} 个节点</td><td>节点池</td><td>${groups.length} 组</td><td>${main ? esc(main.name) : '--'}</td><td>${data.node_count}</td><td><span class="badge badge-ok">已加载</span></td></tr>`;
    }
    if ($('#mhRuleBody')) {
      $('#mhRuleBody').innerHTML = `
        <tr><td>分流规则总数</td><td>${data.rule_count}</td></tr>
        <tr><td>运行模式</td><td>${esc(data.mode)}</td></tr>
        <tr><td>混合端口</td><td>${data.mixed_port || '--'}</td></tr>
        <tr><td>内核版本</td><td>${esc(data.version)}</td></tr>`;
    }
    if ($('#mihomoStamp')) $('#mihomoStamp').textContent = '更新于 ' + new Date().toLocaleTimeString('zh-CN', { hour12: false });
    if (!data.ok && $('#subStatus') && !$('#subStatus').dataset.touched) {
      $('#subStatus').textContent = data.message || 'mihomo 控制接口不可用';
    }
    healthState.proxy = !!data.ok;
    renderHealth();
    return !!data.ok;
  }

  async function doMihomoImport(payload) {
    const status = $('#subStatus');
    if (status) { status.dataset.touched = '1'; status.textContent = '正在导入，最多等十几秒…'; }
    const res = await apiPost('/api/mihomo/import', payload);
    if (!res) {
      if (status) status.textContent = '导入失败：接口无响应';
      showToast('导入失败');
      return;
    }
    if (status) {
      status.textContent = (res.ok ? '导入成功：' : '导入失败：') + res.message
        + (res.backup ? '（原配置已备份到 ' + res.backup + '）' : '');
    }
    showToast(res.ok ? '订阅已导入并重载' : '导入失败');
    if (res.ok) loadMihomo();
  }

  // 工具箱
  async function runTool() {
    const cmd = $('#toolCmd') ? $('#toolCmd').value : 'ping';
    const target = $('#toolTarget') ? $('#toolTarget').value.trim() : '';
    const out = $('#toolOut');
    if (!target) { if (out) out.textContent = '请先填写域名或 IP'; return; }
    if (out) out.textContent = '执行中…';
    const res = await apiGet('/api/tool?cmd=' + encodeURIComponent(cmd) + '&target=' + encodeURIComponent(target));
    if (out) out.textContent = res && res.output ? res.output : '执行失败，控制服务无响应';
  }

  // ARP 绑定
  async function loadArp() {
    const body = $('#arpBody');
    if (!body) return;
    const rows = await apiGet('/api/arp');
    if (!Array.isArray(rows)) { body.innerHTML = '<tr><td colspan="4">读取失败</td></tr>'; return; }
    body.innerHTML = rows.length ? rows.map(r => `
      <tr data-ip="${esc(r.ip)}" data-mac="${esc(r.mac)}" style="cursor:pointer">
        <td><b>${esc(r.ip)}</b></td><td>${esc(r.mac)}</td><td>${esc(r.device)}</td>
        <td><span class="badge ${r.state === '静态绑定' ? 'badge-ok' : 'badge-muted'}">${esc(r.state)}</span></td>
      </tr>`).join('') : '<tr><td colspan="4">ARP 表为空</td></tr>';
  }

  async function bindArp() {
    const ip = $('#arpIp') ? $('#arpIp').value.trim() : '';
    const mac = $('#arpMac') ? $('#arpMac').value.trim().toLowerCase() : '';
    const status = $('#arpStatus');
    if (!ip || !mac) { if (status) status.textContent = '请填写 IP 与 MAC'; return; }
    if (status) status.textContent = '正在绑定…';
    const res = await apiPost('/api/arp/bind', { ip, mac });
    if (status) status.textContent = res && res.message ? res.message : '绑定失败';
    if (res && res.ok) { showToast('已绑定为静态'); loadArp(); }
  }

  // 配置备份下载
  async function downloadBackup() {
    try {
      const headers = {};
      const auth = authHeader();
      if (auth) headers.Authorization = auth;
      const res = await fetch(new URL('/api/backup', location.origin).toString(), { headers });
      if (!res.ok) { showToast('备份失败：HTTP ' + res.status); return; }
      const blob = await res.blob();
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = 'debianrouter-backup.tar.gz';
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 3000);
      showToast('备份已下载');
    } catch (_) {
      showToast('备份失败');
    }
  }

  if ($('#backupBtn')) $('#backupBtn').addEventListener('click', downloadBackup);
  if ($('#toolRun')) $('#toolRun').addEventListener('click', runTool);
  if ($('#toolTarget')) $('#toolTarget').addEventListener('keydown', e => { if (e.key === 'Enter') runTool(); });
  if ($('#arpRefresh')) $('#arpRefresh').addEventListener('click', loadArp);
  if ($('#arpBind')) $('#arpBind').addEventListener('click', bindArp);
  if ($('#arpBody')) {
    $('#arpBody').addEventListener('click', e => {
      const tr = e.target.closest('tr[data-ip]');
      if (!tr) return;
      if ($('#arpIp')) $('#arpIp').value = tr.dataset.ip;
      if ($('#arpMac')) $('#arpMac').value = tr.dataset.mac;
      if ($('#arpStatus')) $('#arpStatus').textContent = '已选中 ' + tr.dataset.ip + '，点「绑定为静态」生效';
    });
  }
  if ($('#subImportBtn')) {
    $('#subImportBtn').addEventListener('click', () => {
      const url = ($('#subUrl').value || '').trim();
      if (!url) { showToast('请先填订阅链接'); return; }
      doMihomoImport({ url });
    });
  }
  if ($('#yamlImportBtn')) {
    $('#yamlImportBtn').addEventListener('click', () => {
      const file = $('#yamlFile').files && $('#yamlFile').files[0];
      if (!file) { showToast('请先选择 YAML 文件'); return; }
      const reader = new FileReader();
      reader.onload = () => doMihomoImport({ content: String(reader.result || '') });
      reader.readAsText(file);
    });
  }
  if ($('#mihomoReload')) {
    $('#mihomoReload').addEventListener('click', async () => {
      const btn = $('#mihomoReload');
      btn.disabled = true;
      const res = await apiPost('/api/mihomo/import', { reload: true });
      btn.disabled = false;
      if (res && res.ok) { showToast('配置已重载'); loadMihomo(); }
      else showToast('重载失败：' + (res && res.message ? res.message : '无响应'));
    });
  }

  async function loadTopDevices() {
    const body = $('#topDevBody');
    if (!body) return;
    const data = await apiGet('/api/devices');
    if (!Array.isArray(data) || !data.length) {
      body.innerHTML = '<tr><td colspan="6">暂无代理流量数据</td></tr>';
      return;
    }
    const rows = data.slice()
      .sort((a, b) => (b.traffic_down + b.traffic_up) - (a.traffic_down + a.traffic_up))
      .slice(0, 8);
    if (!rows.some(d => d.traffic_down + d.traffic_up > 0)) {
      body.innerHTML = '<tr><td colspan="6">正在累计，约 10 秒后出现数据</td></tr>';
      return;
    }
    body.innerHTML = rows.map(d => {
      const apps = (d.apps || []).slice(0, 3).map(a => `<span class="tag">${esc(a.name)}</span>`).join('') || '<span class="muted">--</span>';
      return `<tr>
        <td><b>${esc(d.ip)}</b><br><small>${esc(d.vendor || d.mac)}</small></td>
        <td>${esc(d.category)}</td>
        <td>${apps}</td>
        <td>${fmtBytes(d.traffic_down)}</td>
        <td>${fmtBytes(d.traffic_up)}</td>
        <td><b>${fmtBytes(d.traffic_down + d.traffic_up)}</b></td>
      </tr>`;
    }).join('');
  }

  loadWanCard();
  loadRecentLogs();
  loadMihomo();
  loadArp();
  loadTopDevices();

  async function loadInterfaces() {
    const data = await apiGet('/api/interfaces');
    if (!Array.isArray(data) || !data.length) return false;
    const overview = $('#overviewIfaces');
    if (overview) {
      overview.innerHTML = data.slice(0, 3).map(i => `
        <tr>
          <td><b>${esc(i.name)}</b><br><small>${esc(i.role)}</small></td>
          <td>${esc(i.ip)}</td><td>${esc(i.speed)}</td><td>${esc(i.rx)}</td>
          <td><span class="badge ${['正常', '已连接'].includes(i.status) ? 'badge-ok' : 'badge-muted'}">${esc(i.status || '正常')}</span></td>
        </tr>`).join('');
    }
    const rows = $('#ifaceRows');
    if (rows) {
      rows.innerHTML = data.map(i => `
        <tr>
          <td><b>${esc(i.name)}</b></td><td>${esc(i.role)}</td><td>${esc(i.ip)}</td>
          <td>${esc(i.speed)}</td><td>${esc(i.rx)} / ${esc(i.tx)}</td>
          <td>--</td><td>--</td><td><span class="badge ${['正常', '已连接'].includes(i.status) ? 'badge-ok' : 'badge-muted'}">${esc(i.status || '正常')}</span></td>
        </tr>`).join('');
    }
    return true;
  }

  function fmtBytes(n) {
    n = Number(n) || 0;
    if (n <= 0) return '--';
    const u = ['B', 'KB', 'MB', 'GB', 'TB'];
    let i = 0;
    while (n >= 1024 && i < u.length - 1) { n = n / 1024; i++; }
    return (i === 0 ? n : n.toFixed(n >= 100 ? 0 : 1)) + ' ' + u[i];
  }

  async function loadClients(force) {
    const body = $('#devBody');
    if (!body) return false;
    const data = await apiGet('/api/devices' + (force ? '?fresh=1' : ''));
    if (!Array.isArray(data)) {
      body.innerHTML = '<tr><td colspan="6">读取失败</td></tr>';
      return false;
    }
    deviceList = data;
    renderDevices();
    if ($('#devStamp')) {
      $('#devStamp').textContent = '共 ' + data.length + ' 台 · 识别于 ' + new Date().toLocaleTimeString('zh-CN', { hour12: false }) + '（结果缓存 2 分钟）';
    }
    return true;
  }

  function renderDevices() {
    const body = $('#devBody');
    if (!body) return;
    const q = ($('#hostSearch') ? $('#hostSearch').value : '').trim().toLowerCase();
    const rows = deviceList.filter(d => {
      if (!q) return true;
      const hay = [d.ip, d.mac, d.vendor, d.category, d.os, (d.apps || []).map(a => a.name).join(' ')]
        .join(' ').toLowerCase();
      return hay.includes(q);
    });
    body.innerHTML = rows.length ? rows.map(d => {
      const badge = d.category === '手机/平板' ? 'badge-info' : (d.category === '电脑' ? 'badge-ok' : 'badge-muted');
      const apps = (d.apps && d.apps.length)
        ? d.apps.map(a => `<span class="tag">${esc(a.name)}</span>`).join('')
        : '<span class="muted">暂无 DNS 记录</span>';
      return `
        <tr>
          <td><b>${esc(d.ip)}</b><br><small>${esc(d.mac)}</small></td>
          <td><span class="badge ${badge}">${esc(d.category)}</span><br><small>${esc(d.os)}</small></td>
          <td>${esc(d.vendor || '未识别')}</td>
          <td>${d.online ? '<span class="badge badge-ok">在线</span>' : '<span class="badge badge-muted">离线</span>'}</td>
          <td><small>${esc(d.evidence)}</small>${d.ttl && String(d.evidence || '').indexOf('TTL') === -1 ? `<br><small>TTL ${d.ttl}</small>` : ''}</td>
          <td>${apps}</td>
          <td><small>↓ ${fmtBytes(d.traffic_down)}<br>↑ ${fmtBytes(d.traffic_up)}</small></td>
        </tr>`;
    }).join('') : '<tr><td colspan="7">没有匹配的设备</td></tr>';

    const count = cat => deviceList.filter(d => cat.includes(d.category)).length;
    const mobile = count(['手机/平板']);
    const pc = count(['电脑']);
    const server = count(['虚拟机', '服务器', 'NAS', '路由器 / 网关']);
    const other = Math.max(0, deviceList.length - mobile - pc - server);
    if ($('#statMobile')) $('#statMobile').textContent = mobile;
    if ($('#statPc')) $('#statPc').textContent = pc;
    if ($('#statServer')) $('#statServer').textContent = server;
    if ($('#statOther')) $('#statOther').textContent = other;
  }

  async function loadTraffic() {
    const data = await apiGet('/api/traffic');
    if (!Array.isArray(data) || data.length < 2) return false;
    downData = data.map(p => Number(p.down) || 0);
    upData = data.map(p => Number(p.up) || 0);
    renderChart();
    return true;
  }

  // WAN 上网模式：切换时只显示对应配置项
  const WAN_HINTS = {
    'PPPoE 拨号': '适用于家庭宽带，需要运营商提供的账号与密码，路由拨号后获得动态公网 IP。',
    'DHCP 自动获取': '上级设备（光猫/路由器）已拨号时选择，WAN 口自动获取地址，一般无需填写。',
    '静态 IP': '运营商或单位分配了固定 IP 时使用，需完整填写 IP、掩码、网关与 DNS。',
    'PPTP 拨号': '作为 PPTP VPN 客户端连接远端网关上网，需服务器地址与拨号账号。',
    'L2TP 拨号': 'L2TP + IPSec 加密隧道，除账号密码外还需预共享密钥 PSK。',
    '802.1X 认证': '校园网/企业内网常见，端口级认证，需用户名密码与 EAP 方式。',
    'Web 认证': '浏览器强制门户，需在认证页面登录后放行，部分场所可用账号密码自动认证。'
  };

  function applyWanMode(mode) {
    $$('[data-wan-mode]').forEach(el => {
      el.style.display = (el.dataset.wanMode === mode) ? '' : 'none';
    });
    const hint = $('#wanModeHint');
    if (hint) hint.innerHTML = '当前模式：<b>' + esc(mode) + '</b>。' + esc(WAN_HINTS[mode] || '');
    const badge = $('#wanModeBadge');
    if (badge) badge.textContent = mode;
  }

  if ($('#wanMode')) {
    $('#wanMode').addEventListener('change', e => applyWanMode(e.target.value));
    // 首次加载：尝试使用本地缓存，否则按当前下拉值初始化显示
    let cachedMode = null;
    try {
      const cached = JSON.parse(localStorage.getItem('debian-router-config') || 'null');
      if (cached && cached.wan_mode) cachedMode = cached.wan_mode;
    } catch (_) {}
    const MODE_ALIAS = { 'PPPoE': 'PPPoE 拨号', 'DHCP 自动获取': 'DHCP 自动获取', '静态 IP': '静态 IP' };
    if (cachedMode) {
      const normalized = MODE_ALIAS[cachedMode] || cachedMode;
      const opt = Array.from($('#wanMode').options).find(o => o.value === normalized);
      if (opt) $('#wanMode').value = normalized;
    }
    applyWanMode($('#wanMode').value);
  }

  async function loadConfig() {
    const cfg = await apiGet('/api/config');
    if (!cfg) return false;
    const set = (sel, value) => { const el = $(sel); if (el && value != null) el.value = value; };
    const check = (sel, value) => { const el = $(sel); if (el && value != null) el.checked = !!value; };
    const mode = cfg.wan_mode || 'PPPoE 拨号';
    set('#wanMode', mode);
    applyWanMode(mode);
    set('#wanUser', cfg.wan_username || '');
    set('#wanPass', cfg.wan_pass);
    set('#wanService', cfg.wan_service);
    set('#wanDial', cfg.wan_dial);
    set('#wanHostname', cfg.wan_hostname);
    set('#wanStaticIp', cfg.wan_static_ip);
    set('#wanStaticMask', cfg.wan_static_mask);
    set('#wanStaticGw', cfg.wan_static_gw);
    set('#wanStaticDns', cfg.wan_static_dns);
    set('#pptpServer', cfg.pptp_server);
    set('#pptpUser', cfg.pptp_user);
    set('#l2tpServer', cfg.l2tp_server);
    set('#l2tpUser', cfg.l2tp_user);
    set('#dot1xUser', cfg.dot1x_user);
    set('#dot1xEap', cfg.dot1x_eap);
    set('#webAuthUrl', cfg.web_auth_url);
    set('#webAuthUser', cfg.web_auth_user);
    set('#lanIp', cfg.lan_ip || '192.168.10.1');
    set('#dns1', cfg.dns1 || '');
    set('#dns2', cfg.dns2 || '');
    check('#dhcpEnabled', cfg.dhcp_enabled);
    check('#lanDhcp', cfg.dhcp_enabled);
    return true;
  }

  async function saveConfigFromForms() {
    const mode = $('#wanMode') ? $('#wanMode').value : 'PPPoE 拨号';
    const val = (sel, def) => { const el = $(sel); return el ? el.value : (def || ''); };
    const cfg = {
      wan_mode: mode,
      wan_username: mode === 'PPPoE 拨号' ? val('#wanUser') : '',
      wan_pass: val('#wanPass'),
      wan_service: val('#wanService'),
      wan_dial: val('#wanDial', '自动'),
      wan_hostname: val('#wanHostname', 'debian-router'),
      wan_static_ip: val('#wanStaticIp'),
      wan_static_mask: val('#wanStaticMask'),
      wan_static_gw: val('#wanStaticGw'),
      wan_static_dns: val('#wanStaticDns'),
      pptp_server: val('#pptpServer'),
      pptp_user: val('#pptpUser'),
      pptp_pass: val('#pptpPass'),
      l2tp_server: val('#l2tpServer'),
      l2tp_user: val('#l2tpUser'),
      l2tp_pass: val('#l2tpPass'),
      l2tp_psk: val('#l2tpPsk'),
      dot1x_user: val('#dot1xUser'),
      dot1x_pass: val('#dot1xPass'),
      dot1x_eap: val('#dot1xEap', 'PEAP-MSCHAPv2'),
      web_auth_url: val('#webAuthUrl'),
      web_auth_user: val('#webAuthUser'),
      web_auth_pass: val('#webAuthPass'),
      lan_ip: $('#lanIp') ? $('#lanIp').value : '192.168.10.1',
      dhcp_enabled: $('#dhcpEnabled') ? $('#dhcpEnabled').checked : true,
      dns1: $('#dns1') ? $('#dns1').value : '',
      dns2: $('#dns2') ? $('#dns2').value : ''
    };
    const result = await apiPost('/api/config', cfg);
    if (result && result.ok) {
      showToast('配置已保存到控制服务');
    } else {
      try { localStorage.setItem('debian-router-config', JSON.stringify(cfg)); } catch (_) {}
      showToast('演示模式：配置已保存到本地浏览器');
    }
  }

  // IPv6 设置：读取后端状态，离线时保留页面演示数据
  function renderIpv6(data) {
    const enabled = !!data.enabled;
    const sw = $('#ipv6Enabled');
    if (sw) sw.checked = enabled;
    const stateText = $('#ipv6StateText');
    if (stateText) stateText.textContent = enabled ? '已启用' : '已关闭';
    const badge = $('#ipv6WanBadge');
    if (badge) {
      badge.textContent = enabled ? '已获取' : '已关闭';
      badge.className = enabled ? 'badge badge-ok' : 'badge badge-muted';
    }
    if (data.wan_prefix) $('#ipv6WanPrefix') && ($('#ipv6WanPrefix').textContent = data.wan_prefix);
    if (data.lan_addr) $('#ipv6LanAddr') && ($('#ipv6LanAddr').textContent = data.lan_addr);
    if (typeof data.clients === 'number') $('#ipv6Clients') && ($('#ipv6Clients').textContent = data.clients);
    const cfg = data.config || {};
    const set = (sel, value) => { const el = $(sel); if (el && value != null) el.value = value; };
    const check = (sel, value) => { const el = $(sel); if (el && value != null) el.checked = !!value; };
    set('#ipv6WanMode', cfg.wan_mode);
    set('#ipv6PrefixLen', cfg.prefix_len);
    set('#ipv6WanIface', cfg.wan_iface);
    set('#ipv6LanMode', cfg.lan_mode);
    set('#ipv6LanPrefix', cfg.lan_prefix);
    set('#ipv6DnsMode', cfg.dns_mode);
    check('#ipv6Nat66', cfg.nat66);
    check('#ipv6Firewall', cfg.firewall);
    const rows = $('#ipv6AddrRows');
    if (rows && Array.isArray(data.addresses) && data.addresses.length) {
      rows.innerHTML = data.addresses.map(a => `
        <tr><td><b>${esc(a.iface)}</b></td><td>${esc(a.role)}</td><td>${esc(a.address)}</td>
        <td>${esc(a.method)}</td><td>${esc(a.lease)}</td>
        <td><span class="badge badge-ok">${esc(a.status)}</span></td></tr>`).join('');
    }
  }

  async function loadIpv6() {
    const data = await apiGet('/api/ipv6');
    if (!data) return false;
    renderIpv6(data);
    return true;
  }

  function collectIpv6Config() {
    return {
      enabled: $('#ipv6Enabled') ? $('#ipv6Enabled').checked : true,
      wan_mode: $('#ipv6WanMode') ? $('#ipv6WanMode').value : 'DHCPv6-PD',
      prefix_len: $('#ipv6PrefixLen') ? $('#ipv6PrefixLen').value : '/60',
      wan_iface: $('#ipv6WanIface') ? $('#ipv6WanIface').value : 'eth4',
      nat66: $('#ipv6Nat66') ? $('#ipv6Nat66').checked : false,
      lan_mode: $('#ipv6LanMode') ? $('#ipv6LanMode').value : 'SLAAC（无状态）',
      lan_prefix: $('#ipv6LanPrefix') ? $('#ipv6LanPrefix').value : '2409:8a55:1::/64',
      dns_mode: $('#ipv6DnsMode') ? $('#ipv6DnsMode').value : 'RDNSS 本地中继',
      firewall: $('#ipv6Firewall') ? $('#ipv6Firewall').checked : true
    };
  }

  async function saveIpv6() {
    const cfg = collectIpv6Config();
    const result = await apiPost('/api/ipv6', cfg);
    if (result && result.ok) {
      const stateText = $('#ipv6StateText');
      if (stateText) stateText.textContent = cfg.enabled ? '已启用' : '已关闭';
      const badge = $('#ipv6WanBadge');
      if (badge) {
        badge.textContent = cfg.enabled ? '已获取' : '已关闭';
        badge.className = cfg.enabled ? 'badge badge-ok' : 'badge badge-muted';
      }
      if (result.sysctl_applied) {
        showToast(result.message || 'IPv6 设置已保存并生效');
      } else {
        showToast('配置已保存；sysctl 需要 root 权限才能实时生效');
      }
    } else {
      try { localStorage.setItem('debian-router-ipv6', JSON.stringify(cfg)); } catch (_) {}
      showToast('演示模式：IPv6 配置已保存到本地浏览器');
    }
  }

  // DDNS：读取公网 IP 与配置，离线时保留演示数据
  function renderDdns(data) {
    if (data.public_ip) $('#ddnsPublicIp') && ($('#ddnsPublicIp').textContent = data.public_ip);
    const enabled = !!data.enabled;
    const sw = $('#ddnsEnabled');
    if (sw) sw.checked = enabled;
    const stateText = $('#ddnsStateText');
    if (stateText) {
      stateText.textContent = enabled ? '运行中' : '已停止';
      stateText.className = enabled ? 'stat-value text-ok' : 'stat-value';
      if (enabled) stateText.style.fontSize = '20px';
    }
    const cfg = data.config || {};
    const set = (sel, value) => { const el = $(sel); if (el && value != null) el.value = value; };
    const check = (sel, value) => { const el = $(sel); if (el && value != null) el.checked = !!value; };
    set('#ddnsProvider', cfg.provider);
    set('#ddnsDomain', cfg.domain);
    set('#ddnsRecordType', cfg.record_type);
    set('#ddnsTtl', cfg.ttl);
    set('#ddnsInterval', cfg.interval);
    set('#ddnsAccessId', cfg.access_id);
    set('#ddnsAccessSecret', cfg.access_secret);
    set('#ddnsIpService', cfg.ip_service);
    check('#ddnsIpv6', cfg.ipv6);
    check('#ddnsForce', cfg.force);
  }

  async function loadDdns() {
    const data = await apiGet('/api/ddns');
    if (!data) return false;
    renderDdns(data);
    return true;
  }

  function collectDdnsConfig() {
    return {
      enabled: $('#ddnsEnabled') ? $('#ddnsEnabled').checked : true,
      provider: $('#ddnsProvider') ? $('#ddnsProvider').value : '阿里云 DNS',
      domain: $('#ddnsDomain') ? $('#ddnsDomain').value : '',
      record_type: $('#ddnsRecordType') ? $('#ddnsRecordType').value : 'A（IPv4）',
      ttl: $('#ddnsTtl') ? $('#ddnsTtl').value : '600 秒',
      interval: $('#ddnsInterval') ? $('#ddnsInterval').value : '5 分钟',
      access_id: $('#ddnsAccessId') ? $('#ddnsAccessId').value : '',
      access_secret: $('#ddnsAccessSecret') ? $('#ddnsAccessSecret').value : '',
      ip_service: $('#ddnsIpService') ? $('#ddnsIpService').value : 'myip.ipip.net',
      ipv6: $('#ddnsIpv6') ? $('#ddnsIpv6').checked : false,
      force: $('#ddnsForce') ? $('#ddnsForce').checked : false
    };
  }

  async function saveDdns() {
    const cfg = collectDdnsConfig();
    const result = await apiPost('/api/ddns', cfg);
    if (result && result.ok) {
      const stateText = $('#ddnsStateText');
      if (stateText) {
        stateText.textContent = cfg.enabled ? '运行中' : '已停止';
        stateText.className = cfg.enabled ? 'stat-value text-ok' : 'stat-value';
      }
      showToast(result.message || 'DDNS 配置已保存');
    } else {
      try { localStorage.setItem('debian-router-ddns', JSON.stringify(cfg)); } catch (_) {}
      showToast('演示模式：DDNS 配置已保存到本地浏览器');
    }
  }

  // 内网穿透配置：FRP / Cloudflare Tunnel
  function renderTunnel(cfg) {
    const set = (sel, value) => { const el = $(sel); if (el && value != null) el.value = value; };
    const check = (sel, value) => { const el = $(sel); if (el && value != null) el.checked = !!value; };
    set('#frpServer', cfg.frp_server);
    set('#frpServerPort', cfg.frp_server_port);
    set('#frpToken', cfg.frp_token);
    set('#frpHttpPort', cfg.frp_http_port);
    check('#frpTls', cfg.frp_tls);
  }

  async function loadTunnel() {
    const cfg = await apiGet('/api/tunnel');
    if (!cfg) return false;
    renderTunnel(cfg);
    return true;
  }

  async function saveTunnel() {
    const cfg = {
      frp_server: $('#frpServer') ? $('#frpServer').value : '',
      frp_server_port: $('#frpServerPort') ? $('#frpServerPort').value : '7000',
      frp_token: $('#frpToken') ? $('#frpToken').value : '',
      frp_http_port: $('#frpHttpPort') ? $('#frpHttpPort').value : '8080',
      frp_tls: $('#frpTls') ? $('#frpTls').checked : true,
      frp_enabled: true,
      cf_enabled: true
    };
    const result = await apiPost('/api/tunnel', cfg);
    if (result && result.ok) {
      showToast(result.message || '穿透配置已保存');
    } else {
      try { localStorage.setItem('debian-router-tunnel', JSON.stringify(cfg)); } catch (_) {}
      showToast('演示模式：穿透配置已保存到本地浏览器');
    }
  }

  const REBOOT_KIND_LABEL = {
    service: '重启控制服务',
    soft: '软重启系统',
    hard: '强制重启',
    poweroff: '关机'
  };

  function rebootConfigFromForm() {
    const val = (sel, fallback) => {
      const el = $(sel);
      return el ? el.value : (fallback || '');
    };
    const chk = sel => {
      const el = $(sel);
      return el ? el.checked : false;
    };
    const plans = $$('#rebootPlanRows tr').map(row => {
      const cells = row.querySelectorAll('td');
      return {
        name: cells[0] ? cells[0].textContent.trim() : '',
        mode: cells[1] ? cells[1].textContent.trim() : '',
        time: cells[2] ? cells[2].textContent.trim() : '',
        command: cells[3] ? cells[3].textContent.trim() : '',
        enabled: !cells[4] || cells[4].textContent.indexOf('停用') === -1,
        next_run: cells[5] ? cells[5].textContent.trim() : ''
      };
    });
    return {
      enabled: chk('#rebootEnabled'),
      mode: val('#rebootMode', 'daily'),
      time: val('#rebootTime', '03:00'),
      weekday: val('#rebootWeekday', '0'),
      delay: parseInt(val('#rebootDelay', '30'), 10) || 30,
      skip_busy: chk('#rebootSkipBusy'),
      plans
    };
  }

  function updateRebootPlanCount() {
    const el = $('#rebootPlanCount');
    if (el) el.textContent = '共 ' + $$('#rebootPlanRows tr').length + ' 个计划';
  }

  function renderRebootPlans(plans) {
    const body = $('#rebootPlanRows');
    if (!body || !Array.isArray(plans)) return;
    body.innerHTML = '';
    plans.forEach(plan => {
      const row = document.createElement('tr');
      const enabled = plan.enabled !== false;
      const cells = [
        esc(plan.name || ''),
        esc(plan.mode || ''),
        esc(plan.time || ''),
        '<code>' + esc(plan.command || '') + '</code>',
        enabled ? '<span class="badge badge-ok">启用</span>' : '<span class="badge badge-muted">停用</span>',
        esc(plan.next_run || '--'),
        '<button class="btn btn-xs" data-remove-row>删除</button>'
      ];
      row.dataset.role = plan.mode || '';
      row.innerHTML = cells.map(cell => '<td>' + cell + '</td>').join('');
      body.appendChild(row);
    });
    updateRebootPlanCount();
  }

  function applyRebootModeUI() {
    const mode = $('#rebootMode') ? $('#rebootMode').value : 'daily';
    const show = (sel, visible) => {
      const el = $(sel);
      if (el) el.style.display = visible ? '' : 'none';
    };
    show('#rebootTimeRow', mode !== 'delay');
    show('#rebootWeekdayRow', mode === 'weekly');
    show('#rebootDelayRow', mode === 'delay');

    const time = $('#rebootTime') ? $('#rebootTime').value : '03:00';
    const parts = time.split(':');
    const hour = parts[0] || '03';
    const minute = parts[1] || '00';
    const weekday = $('#rebootWeekday') ? $('#rebootWeekday').value : '0';
    const delay = $('#rebootDelay') ? $('#rebootDelay').value : '30';
    let preview;
    if (mode === 'daily') preview = minute + ' ' + hour + ' * * * root /sbin/reboot';
    else if (mode === 'weekly') preview = minute + ' ' + hour + ' * * ' + weekday + ' root /sbin/reboot';
    else if (mode === 'once') preview = 'shutdown -r ' + hour + ':' + minute + '  # 一次性，执行后自动清除';
    else preview = 'shutdown -r +' + delay + '  # ' + delay + ' 分钟后重启';
    const box = $('#rebootCronPreview');
    if (box) box.textContent = preview;
  }

  function rebootNextLabel(cfg) {
    if (!cfg.enabled) return '未设置';
    if (cfg.mode === 'delay') return cfg.delay + ' 分钟后';
    if (cfg.mode === 'once') return '今天 ' + cfg.time;
    const names = { daily: '每天', weekly: '每周', once: '一次性', delay: '延迟' };
    return (names[cfg.mode] || cfg.mode) + ' ' + cfg.time;
  }

  async function loadReboot() {
    const data = await apiGet('/api/reboot');
    if (!data) return false;
    const setText = (sel, value) => {
      const el = $(sel);
      if (el && value != null) el.textContent = value;
    };
    const setVal = (sel, value) => {
      const el = $(sel);
      if (el && value != null) el.value = value;
    };
    const setChk = (sel, value) => {
      const el = $(sel);
      if (el) el.checked = !!value;
    };
    setText('#rebootUptime', data.uptime);
    setText('#rebootLastBoot', data.last_boot);
    setText('#rebootNextRun', data.next_run);
    setText('#rebootTodayCount', data.today_count);

    const cfg = data.config || {};
    setChk('#rebootEnabled', cfg.enabled);
    setVal('#rebootMode', cfg.mode || 'daily');
    setVal('#rebootTime', cfg.time || '03:00');
    setVal('#rebootWeekday', String(cfg.weekday != null ? cfg.weekday : '0'));
    setVal('#rebootDelay', cfg.delay || 30);
    setChk('#rebootSkipBusy', cfg.skip_busy !== false);
    setText('#rebootPlanState', cfg.enabled ? '定时重启已启用' : '定时重启已关闭');
    if (Array.isArray(cfg.plans) && cfg.plans.length) renderRebootPlans(cfg.plans);
    applyRebootModeUI();
    return true;
  }

  async function saveReboot() {
    const cfg = rebootConfigFromForm();
    const result = await apiPost('/api/reboot', { action: 'save', config: cfg });
    const stateText = $('#rebootPlanState');
    const nextText = $('#rebootNextRun');
    if (result && result.ok) {
      if (nextText) nextText.textContent = rebootNextLabel(cfg);
      if (stateText) stateText.textContent = cfg.enabled ? '定时重启已启用' : '定时重启已关闭';
      showToast(result.message || '定时计划已保存');
    } else {
      try { localStorage.setItem('debian-router-reboot', JSON.stringify(cfg)); } catch (_) {}
      if (stateText) stateText.textContent = cfg.enabled ? '演示计划已启用' : '定时重启已关闭';
      showToast('演示模式：定时计划已保存到本地浏览器');
    }
  }

  async function cancelReboot() {
    const result = await apiPost('/api/reboot', { action: 'cancel' });
    const toggle = $('#rebootEnabled');
    if (toggle) toggle.checked = false;
    const stateText = $('#rebootPlanState');
    if (stateText) stateText.textContent = '定时重启已关闭';
    const nextText = $('#rebootNextRun');
    if (nextText) nextText.textContent = '未设置';
    showToast(result && result.ok ? (result.message || '定时重启已取消') : '演示模式：已取消定时计划');
  }

  function triggerReboot(kind) {
    const label = REBOOT_KIND_LABEL[kind] || '重启';
    const extra = kind === 'service'
      ? '控制服务会短暂中断，网络保持连通。'
      : '网络连接将中断，请确认已保存工作。';
    if (!window.confirm('确定要「' + label + '」吗？\n\n' + extra + '\n此操作需要 root 权限。')) return;
    (async () => {
      const result = await apiPost('/api/reboot', { action: kind, confirm: true });
      if (result && result.ok) {
        showToast(label + '指令已下发');
      } else if (result && result.ok === false) {
        showToast(result.message || '执行失败，请检查 root 权限');
      } else {
        showToast('演示模式：已模拟「' + label + '」');
      }
    })();
  }

  let connFilterValue = 'all';

  function connBadgeClass(state) {
    if (state === 'ESTABLISHED') return 'badge badge-ok';
    if (state === 'LISTEN') return 'badge badge-blue';
    return 'badge badge-muted';
  }

  function applyConnFilter() {
    const rows = $$('#connRows tr');
    rows.forEach(row => {
      const proto = row.dataset.proto || '';
      const state = row.dataset.state || '';
      const match = connFilterValue === 'all'
        || proto === connFilterValue
        || state === connFilterValue;
      row.style.display = match ? '' : 'none';
    });
  }

  function renderConnections(items) {
    const body = $('#connRows');
    if (!body || !Array.isArray(items)) return;
    body.innerHTML = '';
    items.forEach(item => {
      const row = document.createElement('tr');
      row.dataset.proto = item.proto || '';
      row.dataset.state = item.state || '';
      const protoClass = item.proto === 'TCP' ? 'badge badge-blue' : 'badge badge-muted';
      row.innerHTML = '<td><span class="' + protoClass + '">' + esc(item.proto) + '</span></td>'
        + '<td>' + esc(item.local) + '</td>'
        + '<td>' + esc(item.remote) + '</td>'
        + '<td><span class="' + connBadgeClass(item.state) + '">' + esc(item.state) + '</span></td>'
        + '<td>' + esc(item.inode) + '</td>';
      body.appendChild(row);
    });
    applyConnFilter();
  }

  async function loadConnections() {
    const data = await apiGet('/api/connections');
    if (!data) return false;
    const setText = (sel, value) => {
      const el = $(sel);
      if (el && value != null) el.textContent = value;
    };
    setText('#flowTcp', data.tcp);
    setText('#flowUdp', data.udp);
    setText('#connSummary', '共 ' + data.total + ' 条连接 · LISTEN ' + data.listen
      + ' · ESTABLISHED ' + data.established);
    if (Array.isArray(data.items)) renderConnections(data.items);
    return true;
  }

  function fmtMbps(value) {
    return (typeof value === 'number' ? value : 0).toFixed(1);
  }

  function renderFlowRows(items) {
    const body = $('#flowRows');
    if (!body || !Array.isArray(items)) return;
    body.innerHTML = '';
    items.forEach(item => {
      const row = document.createElement('tr');
      row.dataset.role = item.role || '';
      const roleClass = item.role === 'WAN'
        ? 'badge badge-blue'
        : item.role === 'LAN'
          ? 'badge badge-ok'
          : 'badge badge-muted';
      row.innerHTML = '<td>' + esc(item.name) + '</td>'
        + '<td><span class="' + roleClass + '">' + esc(item.role) + '</span></td>'
        + '<td>' + esc(item.ip) + '</td>'
        + '<td>' + esc(item.rx_total) + '</td>'
        + '<td>' + esc(item.tx_total) + '</td>'
        + '<td>' + fmtMbps(item.rx_mbps) + ' Mbps</td>'
        + '<td>' + fmtMbps(item.tx_mbps) + ' Mbps</td>';
      body.appendChild(row);
    });
  }

  async function loadFlow() {
    const data = await apiGet('/api/flow');
    if (!data) return false;
    const setText = (sel, value) => {
      const el = $(sel);
      if (el && value != null) el.textContent = value;
    };
    const wanRx = fmtMbps(data.wan_rx);
    const wanTx = fmtMbps(data.wan_tx);
    const lanRx = fmtMbps(data.lan_rx);
    const lanTx = fmtMbps(data.lan_tx);
    setText('#flowWanRate', wanRx + ' Mbps');
    setText('#flowLanRate', lanRx + ' Mbps');
    setText('#flowWanFoot', '下载 ' + wanRx + ' / 上传 ' + wanTx + ' Mbps');
    setText('#flowLanFoot', '接收 ' + lanRx + ' / 发送 ' + lanTx + ' Mbps');
    setText('#flowWanTotalRx', data.wan_total_rx || '--');
    setText('#flowWanTotalTx', data.wan_total_tx || '--');
    setText('#flowWanRx', wanRx + ' Mbps');
    setText('#flowWanTx', wanTx + ' Mbps');
    setText('#flowLanTotalRx', data.lan_total_rx || '--');
    setText('#flowLanTotalTx', data.lan_total_tx || '--');
    setText('#flowLanRx', lanRx + ' Mbps');
    setText('#flowLanTx', lanTx + ' Mbps');
    if (Array.isArray(data.items)) renderFlowRows(data.items);
    return true;
  }

  // 应用统计
  let protoTabValue = 'Ip';
  const PROTO_DESC = {
    Forwarding: 'IP 转发状态：0 关闭 / 1 开启 / 2 忽略',
    DefaultTTL: '默认 TTL',
    InOctets: '接收字节数',
    InUcastPkts: '接收单播包数',
    InDiscards: '接收丢弃包数',
    OutOctets: '发送字节数',
    OutUcastPkts: '发送单播包数',
    OutDiscards: '发送丢弃包数',
    ActiveOpens: '主动建立的连接数',
    PassiveOpens: '被动建立的连接数',
    AttemptFails: '连接尝试失败数',
    EstabResets: '连接被复位数',
    CurrEstab: '当前已建立连接数',
    InSegs: '接收 TCP 段数',
    OutSegs: '发送 TCP 段数',
    RetransSegs: '重传 TCP 段数',
    InErrs: '接收错误段数',
    InDatagrams: '接收 UDP 数据报数',
    NoPorts: '无监听端口而丢弃的数据报',
    InErrors: '接收错误数据报数',
    OutDatagrams: '发送 UDP 数据报数',
    RcvbufErrors: '接收缓冲区不足丢弃数',
    SndbufErrors: '发送缓冲区错误数',
    InMsgs: '接收 ICMP 消息数',
    InErrors: '接收错误 ICMP 消息',
    InDestUnreachs: '接收不可达消息数',
    OutMsgs: '发送 ICMP 消息数',
    OutDestUnreachs: '发送不可达消息数',
    OutEchoreps: '发送 Ping 应答数'
  };

  function fmtCount(value) {
    const n = typeof value === 'number' ? value : Number(value);
    if (!isFinite(n)) return String(value == null ? '--' : value);
    return n.toLocaleString('zh-CN');
  }

  function renderProtoCounters(groups) {
    const body = $('#protoCounterRows');
    if (!body || !Array.isArray(groups)) return;
    const group = groups.find(g => g.proto === protoTabValue) || groups[0];
    body.innerHTML = '';
    if (!group || !Array.isArray(group.counters)) return;
    group.counters.forEach(c => {
      const row = document.createElement('tr');
      row.innerHTML = '<td>' + esc(c.name) + '</td>'
        + '<td>' + fmtCount(c.value) + '</td>'
        + '<td>' + esc(PROTO_DESC[c.name] || '-') + '</td>';
      body.appendChild(row);
    });
  }

  async function loadProtocols() {
    const data = await apiGet('/api/protocols');
    if (!data) return false;
    const setText = (sel, value) => {
      const el = $(sel);
      if (el && value != null) el.textContent = value;
    };
    setText('#protoIpForward', data.ip_forwarding ? '已启用' : '已关闭');
    setText('#protoIpForwardFoot', 'Forwarding = ' + (data.ip_forwarding ? '1' : '0'));
    setText('#protoTcpEstab', fmtCount(data.tcp_curr_estab));
    setText('#protoTcpOpens', '主动 ' + fmtCount(data.tcp_active_opens)
      + ' / 被动 ' + fmtCount(data.tcp_passive_opens));
    setText('#protoUdpratio', fmtCount(data.udp_in) + ' / ' + fmtCount(data.udp_out));
    setText('#protoIcmpratio', fmtCount(data.icmp_in) + ' / ' + fmtCount(data.icmp_out));
    setText('#protoSource', data.source === 'system' ? '实时内核数据' : '演示数据');
    if (Array.isArray(data.distribution)) {
      const tcp = data.distribution.find(d => d.proto === 'TCP');
      const udp = data.distribution.find(d => d.proto === 'UDP');
      setText('#protoDistTcp', tcp ? fmtCount(tcp.count) + '（' + (tcp.percent * 100).toFixed(0) + '%）' : '--');
      setText('#protoDistUdp', udp ? fmtCount(udp.count) + '（' + (udp.percent * 100).toFixed(0) + '%）' : '--');
    }
    if (Array.isArray(data.groups)) {
      window.__protoGroups = data.groups;
      renderProtoCounters(data.groups);
    }
    return true;
  }

  function fmtCountCN(value) {
    const n = typeof value === 'number' ? value : Number(value);
    return isFinite(n) ? n.toLocaleString('zh-CN') : String(value == null ? '--' : value);
  }

  async function loadConnectionSummary() {
    const data = await apiGet('/api/connection-summary');
    if (!data) return false;
    const setText = (sel, value) => {
      const el = $(sel);
      if (el && value != null) el.textContent = value;
    };
    setText('#csTotal', fmtCountCN(data.total));
    setText('#csProtocolSplit', 'TCP ' + fmtCountCN(data.tcp_total) + ' / UDP ' + fmtCountCN(data.udp_total));
    const byState = name => (data.states || []).find(s => s.state === name);
    const established = byState('ESTABLISHED');
    const timeWait = byState('TIME_WAIT');
    const closeWait = byState('CLOSE_WAIT');
    setText('#csEstablished', established ? fmtCountCN(established.count) : '0');
    setText('#csTimeWait', timeWait ? fmtCountCN(timeWait.count) : '0');
    setText('#csCloseWait', closeWait ? fmtCountCN(closeWait.count) : '0');
    const cwFoot = $('#csCloseWaitFoot');
    if (cwFoot && closeWait) {
      cwFoot.textContent = closeWait.count > 20 ? '偏多，检查连接泄漏' : '持续堆积需排查';
      cwFoot.style.color = closeWait.count > 20 ? 'var(--err)' : '';
    }
    setText('#csConntrackCount', fmtCountCN(data.conntrack_count));
    setText('#csConntrackMax', data.conntrack_max ? fmtCountCN(data.conntrack_max) : '未加载模块');
    setText('#csConntrackUsage', (typeof data.conntrack_usage === 'number' ? data.conntrack_usage.toFixed(2) : '0') + '%');
    setText('#csConntrackSource', data.source === 'system' ? '实时内核数据' : '演示数据');
    // 状态表
    const stateBody = $('#csStateRows');
    if (stateBody && Array.isArray(data.states)) {
      stateBody.innerHTML = '';
      const tcp = data.tcp_total || 0;
      data.states.forEach(s => {
        const row = document.createElement('tr');
        const pct = tcp > 0 ? (s.count / tcp * 100).toFixed(1) + '%' : '0%';
        const warn = s.state === 'CLOSE_WAIT' && s.count > 20;
        row.innerHTML = '<td>' + esc(s.state) + '</td>'
          + '<td>' + fmtCountCN(s.count) + '</td>'
          + '<td>' + pct + '</td>'
          + '<td' + (warn ? ' style="color:var(--err)"' : '') + '>' + esc(s.note) + '</td>';
        stateBody.appendChild(row);
      });
      if (!data.states.length) {
        stateBody.innerHTML = '<tr><td colspan="4" style="color:var(--muted)">暂无 TCP 连接</td></tr>';
      }
      setText('#csStateSummary', data.states.length + ' 种状态');
    }
    // 监听端口表
    const listenBody = $('#csListenRows');
    if (listenBody && Array.isArray(data.listen_ports)) {
      listenBody.innerHTML = '';
      data.listen_ports.forEach(p => {
        const row = document.createElement('tr');
        const protoClass = p.proto === 'TCP' ? 'badge badge-blue' : 'badge badge-muted';
        row.innerHTML = '<td><span class="' + protoClass + '">' + esc(p.proto) + '</span></td>'
          + '<td>' + esc(p.addr) + '</td>'
          + '<td>' + esc(p.port) + '</td>';
        listenBody.appendChild(row);
      });
      setText('#csListenCount', data.listen_ports.length + ' 个监听端口');
    }
    return true;
  }

  async function loadAll() {
    const results = await Promise.all([
      loadStatus(), loadInterfaces(), loadClients(), loadTraffic(), loadConfig(), loadIpv6(),
      loadDdns(), loadTunnel(), loadReboot(), loadConnections(), loadFlow(), loadProtocols(),
      loadConnectionSummary()
    ]);
    if (!results[0]) markLive(false);
    return !!results[0];
  }

  $('#refreshBtn').addEventListener('click', async () => {
    const ok = await loadAll();
    showToast(ok ? '状态数据已刷新' : '后端接口不可用，请检查服务');
  });
  $('#ifaceRefresh').addEventListener('click', async () => {
    const ok = await loadInterfaces();
    showToast(ok ? '接口状态已刷新' : '接口状态已刷新（演示）');
  });
  if ($('#flowRefresh')) {
    $('#flowRefresh').addEventListener('click', async () => {
      const results = await Promise.all([loadConnections(), loadFlow()]);
      const ok = results.every(Boolean);
      showToast(ok ? '实时监控已刷新' : '刷新失败');
    });
  }
  if ($('#protoRefresh')) {
    $('#protoRefresh').addEventListener('click', async () => {
      const ok = await loadProtocols();
      showToast(ok ? '应用统计已刷新' : '刷新失败');
    });
  }
  if ($('#connSummaryRefresh')) {
    $('#connSummaryRefresh').addEventListener('click', async () => {
      const ok = await loadConnectionSummary();
      showToast(ok ? '连接分析已刷新' : '演示数据已刷新');
    });
  }
  $$('[data-proto-tab]').forEach(tab => {
    tab.addEventListener('click', () => {
      protoTabValue = tab.dataset.protoTab;
      $$('[data-proto-tab]').forEach(t => t.classList.toggle('active', t === tab));
      if (window.__protoGroups) renderProtoCounters(window.__protoGroups);
    });
  });
  $$('[data-conn-filter]').forEach(chip => {
    chip.addEventListener('click', () => {
      connFilterValue = chip.dataset.connFilter;
      $$('[data-conn-filter]').forEach(item => item.classList.toggle('active', item === chip));
      applyConnFilter();
    });
  });
  if ($('#saveNetwork')) $('#saveNetwork').addEventListener('click', saveConfigFromForms);
  if ($('#saveDhcp')) $('#saveDhcp').addEventListener('click', saveConfigFromForms);
  if ($('#saveIpv6')) $('#saveIpv6').addEventListener('click', saveIpv6);
  if ($('#saveDdns')) $('#saveDdns').addEventListener('click', saveDdns);
  if ($('#ddnsEnabled')) {
    $('#ddnsEnabled').addEventListener('change', e => {
      const stateText = $('#ddnsStateText');
      if (stateText) {
        stateText.textContent = e.target.checked ? '运行中' : '已停止';
        stateText.className = e.target.checked ? 'stat-value text-ok' : 'stat-value';
      }
      saveDdns();
    });
  }
  // FRP 页的“保存配置”按钮
  const frpSave = $('#page-frp .page-head .btn-primary');
  if (frpSave) frpSave.addEventListener('click', saveTunnel);
  const cfSave = $('#page-cftunnel .page-head .btn-primary');
  if (cfSave) cfSave.addEventListener('click', () => showToast('Cloudflare Tunnel 配置已保存（演示）'));
  if ($('#ipv6Enabled')) {
    $('#ipv6Enabled').addEventListener('change', async e => {
      const stateText = $('#ipv6StateText');
      if (stateText) stateText.textContent = e.target.checked ? '已启用' : '已关闭';
      await saveIpv6();
    });
  }
  if ($('#dhcpEnabled') && $('#lanDhcp')) {
    $('#dhcpEnabled').addEventListener('change', e => { $('#lanDhcp').checked = e.target.checked; });
    $('#lanDhcp').addEventListener('change', e => { $('#dhcpEnabled').checked = e.target.checked; });
  }

  // 重启与定时
  if ($('#saveReboot')) $('#saveReboot').addEventListener('click', saveReboot);
  if ($('#cancelReboot')) $('#cancelReboot').addEventListener('click', cancelReboot);
  if ($('#rebootNow')) $('#rebootNow').addEventListener('click', () => triggerReboot('soft'));
  $$('[data-reboot-kind]').forEach(btn => {
    btn.addEventListener('click', () => triggerReboot(btn.dataset.rebootKind));
  });
  ['#rebootMode', '#rebootTime', '#rebootWeekday', '#rebootDelay'].forEach(sel => {
    const el = $(sel);
    if (el) el.addEventListener('change', applyRebootModeUI);
  });
  if ($('#rebootEnabled')) {
    $('#rebootEnabled').addEventListener('change', e => {
      const stateText = $('#rebootPlanState');
      if (stateText) stateText.textContent = e.target.checked ? '定时重启待保存' : '定时重启已关闭';
    });
  }
  const rebootPlanForm = $('#rebootPlanForm');
  if (rebootPlanForm) {
    rebootPlanForm.addEventListener('submit', () => {
      const name = $('#planName') ? $('#planName').value.trim() : '';
      const mode = $('#planMode') ? $('#planMode').value : '每天';
      const time = $('#planTime') ? $('#planTime').value : '03:00';
      const command = $('#planCommand') ? $('#planCommand').value.trim() : '';
      if (!name) {
        showToast('请填写计划名称');
        return;
      }
      const next = mode === '每周'
        ? '下周日 ' + time
        : mode === '延迟'
          ? '待下发'
          : mode === '一次性'
            ? '今天 ' + time
            : '明天 ' + time;
      const row = document.createElement('tr');
      row.dataset.role = mode;
      row.innerHTML = '<td>' + esc(name) + '</td><td>' + esc(mode) + '</td><td>' + esc(time)
        + '</td><td><code>' + esc(command) + '</code></td><td><span class="badge badge-ok">启用</span>'
        + '</td><td>' + esc(next) + '</td><td><button class="btn btn-xs" data-remove-row>删除</button></td>';
      const body = $('#rebootPlanRows');
      if (body) body.appendChild(row);
      updateRebootPlanCount();
      rebootPlanForm.reset();
      showToast('计划已添加，点击「保存定时计划」生效');
    });
  }

  // 主机搜索：按 IP / MAC / 厂商 / 系统 / 应用过滤
  const hostSearch = $('#hostSearch');
  if (hostSearch) {
    hostSearch.addEventListener('input', renderDevices);
  }
  if ($('#devRefresh')) {
    $('#devRefresh').addEventListener('click', async () => {
      const btn = $('#devRefresh');
      btn.disabled = true;
      if ($('#devBody')) $('#devBody').innerHTML = '<tr><td colspan="7">正在重新识别（约 4 秒）…</td></tr>';
      // 让服务端跳过缓存：先取 ARP 变更时间无效，这里直接触发一次探测
      const ok = await loadClients(true);
      btn.disabled = false;
      showToast(ok ? '识别完成' : '识别失败');
    });
  }

  // 分类分组展开 / 收起
  // 折叠分组：默认只展开当前页所在组，手动折叠状态记在本机
  const NAV_KEY = 'panelNavCollapsed';

  function setGroupCollapsed(group, collapsed) {
    const title = $(`.nav-title[data-group="${group}"]`);
    const children = $(`[data-children="${group}"]`);
    if (title) title.classList.toggle('collapsed', collapsed);
    if (children) children.classList.toggle('collapsed', collapsed);
  }

  function saveCollapsed() {
    const list = $$('.nav-children.collapsed').map(el => el.dataset.children);
    try { localStorage.setItem(NAV_KEY, JSON.stringify(list)); } catch (_) {}
  }

  function currentGroup() {
    const active = $('.nav-item.active');
    const group = active ? active.closest('.nav-group') : null;
    const title = group ? group.querySelector('.nav-title') : null;
    return title ? title.dataset.group : null;
  }

  function initNav() {
    let saved = null;
    try { saved = JSON.parse(localStorage.getItem(NAV_KEY) || 'null'); } catch (_) {}
    const active = currentGroup();
    $$('.nav-group').forEach(group => {
      const title = group.querySelector('.nav-title');
      if (!title) return;
      const key = title.dataset.group;
      const collapsed = Array.isArray(saved) ? saved.includes(key) && key !== active : key !== active;
      setGroupCollapsed(key, collapsed);
    });
  }

  $$('.nav-expand').forEach(title => {
    title.addEventListener('click', () => {
      const group = title.dataset.group;
      setGroupCollapsed(group, !title.classList.contains('collapsed'));
      saveCollapsed();
    });
  });

  $$('.nav-item').forEach(item => {
    item.addEventListener('click', () => {
      const group = item.closest('.nav-group');
      const title = group ? group.querySelector('.nav-title') : null;
      const current = title ? title.dataset.group : null;
      // 手风琴：展开当前组，其余组自动折叠
      $$('.nav-children').forEach(children => {
        if (children.dataset.children !== current) setGroupCollapsed(children.dataset.children, true);
      });
      if (current) setGroupCollapsed(current, false);
    });
  });

  initNav();

  // 标签页切换
  $$('[data-tab]').forEach(tab => {
    tab.addEventListener('click', () => {
      const group = tab.dataset.tabGroup;
      const target = tab.dataset.tab;
      $$(`[data-tab-group="${group}"][data-tab]`).forEach(t => t.classList.toggle('active', t === tab));
      $$(`[data-tab-panel="${group}"]`).forEach(p => p.classList.toggle('active', p.dataset.tab === target));
    });
  });

  // 列表筛选
  $$('[data-filter-group]').forEach(chip => {
    chip.addEventListener('click', () => {
      const group = chip.dataset.filterGroup;
      const value = chip.dataset.filter;
      $$(`[data-filter-group="${group}"]`).forEach(c => c.classList.toggle('active', c === chip));
      const groups = {
        iface: { attr: 'role', rows: () => $$('#ifaceRows tr') },
        host: { attr: 'access', rows: () => $$('#hostTable tbody tr') },
        vpn: { attr: 'role', rows: () => $$('#vpnTunnels tr') },
        tunnel: { attr: 'role', rows: () => $$('#tunnelRows tr') },
        ddnslog: { attr: 'role', rows: () => $$('#ddnsLogRows tr') },
        flowrole: { attr: 'role', rows: () => $$('#flowRows tr') }
      };
      const cfg = groups[group];
      if (!cfg) return;
      const rows = cfg.rows();
      rows.forEach(row => {
        row.style.display = (value === 'all' || row.dataset[cfg.attr] === value) ? '' : 'none';
      });
      if (group === 'host') {
        const visible = rows.filter(row => row.style.display !== 'none').length;
        const count = $('#hostCount');
        if (count) count.textContent = visible + ' 台在线';
      }
    });
  });

  // 主机排序
  if ($('#hostSort')) {
    $('#hostSort').addEventListener('change', () => {
      const tbody = $('#hostTable tbody');
      if (!tbody) return;
      const rows = $$('tr', tbody);
      const mode = $('#hostSort').value;
      const number = text => parseFloat(String(text).replace(/[^\d.]/g, '')) || 0;
      rows.sort((a, b) => {
        if (mode === '按 IP 地址') return a.cells[1].textContent.localeCompare(b.cells[1].textContent);
        if (mode === '按在线时长') return number(b.cells[5].textContent) - number(a.cells[5].textContent);
        return number(b.cells[4].textContent) - number(a.cells[4].textContent);
      });
      rows.forEach(row => tbody.appendChild(row));
      showToast('主机列表已排序');
    });
  }

  // 日志过滤与自动刷新
  function applyLogFilter() {
    const level = $('#logLevelFilter') ? $('#logLevelFilter').value : 'all';
    const keyword = ($('#logSearch') ? $('#logSearch').value : '').toLowerCase();
    $$('#logRows tr').forEach(row => {
      const levelOk = level === 'all' || row.dataset.level === level;
      const textOk = row.textContent.toLowerCase().indexOf(keyword) !== -1;
      row.style.display = levelOk && textOk ? '' : 'none';
    });
  }
  if ($('#logLevelFilter')) $('#logLevelFilter').addEventListener('change', applyLogFilter);
  if ($('#logSearch')) $('#logSearch').addEventListener('input', applyLogFilter);

  let logTimer = null;
  if ($('#logAutoRefresh')) {
    $('#logAutoRefresh').addEventListener('change', event => {
      if (logTimer) clearInterval(logTimer);
      if (!event.target.checked) {
        showToast('日志自动刷新已关闭');
        return;
      }
      const labels = { info: '信息', warn: '警告', ok: '正常', err: '错误' };
      const messages = {
        info: '周期性健康检查完成',
        warn: '检测到接口流量波动，正在观察',
        ok: '规则集校验通过',
        err: '发现一次异常连接尝试，已拦截'
      };
      logTimer = setInterval(() => {
        const body = $('#logRows');
        if (!body) return;
        const level = ['info', 'info', 'ok', 'warn', 'err'][Math.floor(Math.random() * 5)];
        const time = new Date().toLocaleTimeString('zh-CN', { hour12: false });
        const row = document.createElement('tr');
        row.dataset.level = level;
        row.innerHTML = `<td>2026-12-14 ${time}</td><td><span class="log-level ${level}">${labels[level]}</span></td><td>system</td><td>${messages[level]}</td>`;
        body.prepend(row);
        applyLogFilter();
      }, 5000);
      showToast('日志自动刷新已开启');
    });
  }

  // 长PING 探测
  let pingTimer = null;
  let pingStats = { sent: 0, recv: 0, delays: [] };
  function renderPingStats() {
    const delays = pingStats.delays;
    const avg = delays.length ? delays.reduce((a, b) => a + b, 0) / delays.length : 0;
    const max = delays.length ? Math.max.apply(null, delays) : 0;
    $('#pingSent').textContent = pingStats.sent;
    $('#pingRecv').textContent = pingStats.recv;
    $('#pingLoss').textContent = (pingStats.sent ? (100 * (pingStats.sent - pingStats.recv) / pingStats.sent) : 0).toFixed(1);
    $('#pingAvg').textContent = avg.toFixed(1);
    $('#pingMax').textContent = max.toFixed(1);
  }
  if ($('#pingStart')) {
    $('#pingStart').addEventListener('click', () => {
      if (pingTimer) clearInterval(pingTimer);
      const target = $('#pingTarget').value || '223.5.5.5';
      const size = $('#pingSize').value || '64';
      const count = Math.max(1, Math.min(100, parseInt($('#pingCount').value, 10) || 20));
      const intervalText = $('#pingInterval').value;
      const delay = intervalText.indexOf('0.2') !== -1 ? 200 : intervalText.indexOf('2 秒') !== -1 ? 2000 : 1000;
      let seq = 0;
      pingStats = { sent: 0, recv: 0, delays: [] };
      $('#pingOutput').textContent = `PING ${target} (${target}): ${size} data bytes\n`;
      $('#pingState').textContent = '探测中';
      $('#pingState').className = 'badge badge-blue';
      renderPingStats();
      pingTimer = setInterval(() => {
        seq++;
        const lost = Math.random() < 0.08;
        const ms = 8 + Math.random() * 22;
        pingStats.sent++;
        if (lost) {
          $('#pingOutput').textContent += `Request timeout for icmp_seq ${seq}\n`;
        } else {
          pingStats.recv++;
          pingStats.delays.push(ms);
          $('#pingOutput').textContent += `64 bytes from ${target}: icmp_seq=${seq} ttl=56 time=${ms.toFixed(1)} ms\n`;
        }
        renderPingStats();
        if (seq >= count) {
          clearInterval(pingTimer);
          pingTimer = null;
          $('#pingState').textContent = '已完成';
          $('#pingState').className = 'badge badge-ok';
          showToast('长PING探测完成');
        }
      }, delay);
    });
  }
  if ($('#pingStop')) {
    $('#pingStop').addEventListener('click', () => {
      if (pingTimer) clearInterval(pingTimer);
      pingTimer = null;
      $('#pingState').textContent = '已停止';
      $('#pingState').className = 'badge badge-muted';
      showToast('长PING已停止');
    });
  }

  // 通用添加 / 删除表格行
  $$('[data-add-target]').forEach(form => {
    form.addEventListener('submit', event => {
      event.preventDefault();
      const target = $(form.dataset.addTarget);
      if (!target) return;
      const values = $$('input, select', form).map(el => el.value || '--');
      const extra = (form.dataset.extraCell || '').split(',').filter(v => v !== '');
      const cells = values.concat(extra)
        .map(v => `<td>${esc(v)}</td>`).join('')
        + '<td><span class="badge badge-ok">启用</span></td>'
        + '<td><button class="btn btn-xs" data-remove-row>删除</button></td>';
      const row = document.createElement('tr');
      row.innerHTML = cells;
      target.appendChild(row);
      showToast('记录已添加');
    });
  });

  // 委托处理提示与删除按钮（包括动态新增的行）
  document.addEventListener('click', event => {
    const removeBtn = event.target.closest('[data-remove-row]');
    if (removeBtn) {
      const row = removeBtn.closest('tr');
      if (row) row.remove();
      updateRebootPlanCount();
      showToast('记录已删除');
      return;
    }
    const toastBtn = event.target.closest('[data-toast]');
    if (toastBtn) showToast(toastBtn.dataset.toast);
  });

  if ($('#loginOk')) $('#loginOk').addEventListener('click', doLogin);
  if ($('#loginPass')) $('#loginPass').addEventListener('keydown', e => { if (e.key === 'Enter') doLogin(); });
  if ($('#loginCancel')) $('#loginCancel').addEventListener('click', hideLogin);

  loadAll();
  setInterval(async () => {
    await loadStatus();
    await loadTraffic();
    await loadConnections();
    await loadFlow();
    await loadProtocols();
    await loadConnectionSummary();
  }, 8000);
})();
