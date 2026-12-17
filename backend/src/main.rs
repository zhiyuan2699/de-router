use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::time::sleep;

#[derive(Serialize)]
struct Status {
    hostname: String,
    uptime: String,
    cpu: u8,
    memory: u8,
    clients: u32,
    wan_ip: String,
    lan_ip: String,
    cores: u32,
    load1: f64,
    source: String,
}

#[derive(Serialize)]
struct DiskInfo {
    device: String,
    mount: String,
    total: String,
    used: String,
    available: String,
    percent: u8,
}

#[derive(Serialize)]
struct SystemInfo {
    cpu_model: String,
    cores: u32,
    cpu_temp: Option<f64>,
    core_temps: Vec<f64>,
    mem_total: String,
    mem_used: String,
    mem_available: String,
    mem_percent: u8,
    load1: f64,
    load5: f64,
    load15: f64,
    uptime: String,
    boot_time: String,
    disks: Vec<DiskInfo>,
}

#[derive(Serialize)]
struct Interface {
    name: String,
    role: String,
    ip: String,
    speed: String,
    rx: String,
    tx: String,
    status: String,
}

#[derive(Serialize)]
struct Client {
    name: String,
    ip: String,
    mac: String,
    down_mbps: f64,
    up_mbps: f64,
}

#[derive(Serialize, Clone)]
struct TrafficPoint {
    time: String,
    down: f64,
    up: f64,
}

#[derive(Serialize)]
struct Connection {
    proto: String,
    local: String,
    remote: String,
    state: String,
    inode: String,
}

#[derive(Serialize)]
struct ConnectionStatus {
    total: u32,
    tcp: u32,
    udp: u32,
    listen: u32,
    established: u32,
    items: Vec<Connection>,
    source: String,
}

#[derive(Serialize)]
struct FlowItem {
    name: String,
    role: String,
    ip: String,
    rx_total: String,
    tx_total: String,
    rx_mbps: f64,
    tx_mbps: f64,
}

#[derive(Serialize)]
struct FlowStatus {
    wan_rx: f64,
    wan_tx: f64,
    lan_rx: f64,
    lan_tx: f64,
    wan_total_rx: String,
    wan_total_tx: String,
    lan_total_rx: String,
    lan_total_tx: String,
    items: Vec<FlowItem>,
    source: String,
}

#[derive(Serialize)]
struct ProtoCounter {
    name: String,
    value: String,
}

#[derive(Serialize)]
struct ProtoGroup {
    proto: String,
    counters: Vec<ProtoCounter>,
}

#[derive(Serialize)]
struct ProtoDist {
    proto: String,
    count: u32,
    percent: f64,
}

#[derive(Serialize)]
struct ProtocolStatus {
    ip_forwarding: bool,
    tcp_curr_estab: u32,
    tcp_active_opens: u32,
    tcp_passive_opens: u32,
    udp_in: u64,
    udp_out: u64,
    icmp_in: u64,
    icmp_out: u64,
    groups: Vec<ProtoGroup>,
    distribution: Vec<ProtoDist>,
    source: String,
}

#[derive(Serialize)]
struct StateCount {
    state: String,
    count: u32,
    note: String,
}

#[derive(Serialize)]
struct ListenPort {
    proto: String,
    addr: String,
    port: String,
}

#[derive(Serialize)]
struct ConnectionSummary {
    total: u32,
    tcp_total: u32,
    udp_total: u32,
    states: Vec<StateCount>,
    listen_ports: Vec<ListenPort>,
    conntrack_count: u64,
    conntrack_max: u64,
    conntrack_usage: f64,
    source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct NetworkConfig {
    wan_mode: String,
    wan_username: String,
    wan_pass: String,
    wan_service: String,
    wan_dial: String,
    wan_hostname: String,
    wan_static_ip: String,
    wan_static_mask: String,
    wan_static_gw: String,
    wan_static_dns: String,
    pptp_server: String,
    pptp_user: String,
    pptp_pass: String,
    l2tp_server: String,
    l2tp_user: String,
    l2tp_pass: String,
    l2tp_psk: String,
    dot1x_user: String,
    dot1x_pass: String,
    dot1x_eap: String,
    web_auth_url: String,
    web_auth_user: String,
    web_auth_pass: String,
    lan_ip: String,
    dhcp_enabled: bool,
    dns1: String,
    dns2: String,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        NetworkConfig {
            wan_mode: "PPPoE 拨号".into(),
            wan_username: "0755xxxxxx@163.gd".into(),
            wan_pass: "********".into(),
            wan_service: String::new(),
            wan_dial: "自动".into(),
            wan_hostname: "debian-router".into(),
            wan_static_ip: "203.0.113.10".into(),
            wan_static_mask: "255.255.255.0".into(),
            wan_static_gw: "203.0.113.1".into(),
            wan_static_dns: "223.5.5.5".into(),
            pptp_server: "vpn.example.com".into(),
            pptp_user: "user001".into(),
            pptp_pass: "********".into(),
            l2tp_server: "l2tp.example.com".into(),
            l2tp_user: "user001".into(),
            l2tp_pass: "********".into(),
            l2tp_psk: "********".into(),
            dot1x_user: "campus001".into(),
            dot1x_pass: "********".into(),
            dot1x_eap: "PEAP-MSCHAPv2".into(),
            web_auth_url: "http://portal.example.com".into(),
            web_auth_user: String::new(),
            web_auth_pass: String::new(),
            lan_ip: "192.168.10.1".into(),
            dhcp_enabled: true,
            dns1: "223.5.5.5".into(),
            dns2: "119.29.29.29".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Ipv6Config {
    enabled: bool,
    wan_mode: String,
    prefix_len: String,
    wan_iface: String,
    nat66: bool,
    lan_mode: String,
    lan_prefix: String,
    dns_mode: String,
    firewall: bool,
}

impl Default for Ipv6Config {
    fn default() -> Self {
        Ipv6Config {
            enabled: true,
            wan_mode: "DHCPv6-PD".into(),
            prefix_len: "/60".into(),
            wan_iface: "eth4".into(),
            nat66: false,
            lan_mode: "SLAAC（无状态）".into(),
            lan_prefix: "2409:8a55:1::/64".into(),
            dns_mode: "RDNSS 本地中继".into(),
            firewall: true,
        }
    }
}

#[derive(Serialize)]
struct Ipv6Status {
    enabled: bool,
    kernel_disabled: bool,
    wan_prefix: String,
    lan_addr: String,
    clients: u32,
    config: Ipv6Config,
    source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DdnsConfig {
    enabled: bool,
    provider: String,
    domain: String,
    record_type: String,
    ttl: String,
    interval: String,
    access_id: String,
    access_secret: String,
    ip_service: String,
    ipv6: bool,
    force: bool,
}

impl Default for DdnsConfig {
    fn default() -> Self {
        DdnsConfig {
            enabled: true,
            provider: "阿里云 DNS".into(),
            domain: "home.example.com".into(),
            record_type: "A（IPv4）".into(),
            ttl: "600 秒".into(),
            interval: "5 分钟".into(),
            access_id: "********".into(),
            access_secret: "********".into(),
            ip_service: "myip.ipip.net".into(),
            ipv6: true,
            force: false,
        }
    }
}

#[derive(Serialize)]
struct DdnsStatus {
    public_ip: String,
    enabled: bool,
    config: DdnsConfig,
    source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TunnelConfig {
    frp_server: String,
    frp_server_port: String,
    frp_token: String,
    frp_http_port: String,
    frp_tls: bool,
    frp_enabled: bool,
    cf_enabled: bool,
}

impl Default for TunnelConfig {
    fn default() -> Self {
        TunnelConfig {
            frp_server: "frp.example.com".into(),
            frp_server_port: "7000".into(),
            frp_token: "********".into(),
            frp_http_port: "8080".into(),
            frp_tls: true,
            frp_enabled: true,
            cf_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct RebootPlan {
    name: String,
    mode: String,
    time: String,
    command: String,
    enabled: bool,
    next_run: String,
}

impl Default for RebootPlan {
    fn default() -> Self {
        RebootPlan {
            name: "每日维护重启".into(),
            mode: "每天".into(),
            time: "03:00".into(),
            command: "shutdown -r 03:00".into(),
            enabled: true,
            next_run: "明天 03:00".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct RebootConfig {
    enabled: bool,
    mode: String,
    time: String,
    weekday: String,
    delay: u32,
    skip_busy: bool,
    plans: Vec<RebootPlan>,
}

impl Default for RebootConfig {
    fn default() -> Self {
        RebootConfig {
            enabled: false,
            mode: "daily".into(),
            time: "03:00".into(),
            weekday: "0".into(),
            delay: 30,
            skip_busy: true,
            plans: vec![RebootPlan::default()],
        }
    }
}

#[derive(Serialize)]
struct RebootStatus {
    uptime: String,
    last_boot: String,
    next_run: String,
    today_count: u32,
    config: RebootConfig,
    source: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RebootRequest {
    action: String,
    config: Option<RebootConfig>,
    confirm: bool,
}

struct NetState {
    last: HashMap<String, (u64, u64)>,
    at: Instant,
}

struct FlowState {
    last: HashMap<String, (u64, u64)>,
    at: Instant,
}

#[derive(Clone)]
struct AppState {
    net: Arc<Mutex<NetState>>,
    flow: Arc<Mutex<FlowState>>,
    history: Arc<Mutex<VecDeque<TrafficPoint>>>,
    config_path: PathBuf,
    ipv6_config_path: PathBuf,
    ddns_config_path: PathBuf,
    tunnel_config_path: PathBuf,
    reboot_config_path: PathBuf,
}

// ---------- 访问鉴权（HTTP Basic） ----------
// 账号密码来自环境变量 PANEL_USER / PANEL_PASS，缺省 admin / admin123（仅用于首次部署，请立即修改）
fn panel_credential() -> &'static str {
    static CRED: OnceLock<String> = OnceLock::new();
    CRED.get_or_init(|| {
        let user = std::env::var("PANEL_USER").unwrap_or_else(|_| "admin".to_string());
        let pass = std::env::var("PANEL_PASS").unwrap_or_else(|_| "admin123".to_string());
        if pass == "admin123" {
            eprintln!("WARNING: panel is using the default password; change PANEL_PASS before exposing this service.");
        }
        base64_encode(format!("{}:{}", user, pass).as_bytes())
    })
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = ((chunk[0] as u32) << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

async fn require_auth(
    headers: HeaderMap,
    req: axum::http::Request<axum::body::Body>,
    next: Next,
) -> Response {
    // 页面与静态资源允许匿名访问（源码泄露已由白名单挡住），只有接口需要认证
    if !req.uri().path().starts_with("/api/") {
        return next.run(req).await;
    }
    let ok = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "))
        .map(|v| v.trim() == panel_credential())
        .unwrap_or(false);
    if ok {
        return next.run(req).await;
    }
    let body = "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\">\
<title>需要登录 - DeRouter</title>\
<style>body{font-family:-apple-system,\"Microsoft YaHei\",sans-serif;background:#eef1f5;\
display:flex;align-items:center;justify-content:center;height:100vh;margin:0;color:#33404d}\
.box{background:#fff;padding:28px 32px;border-radius:4px;box-shadow:0 2px 10px rgba(20,50,80,.12)}\
h1{font-size:17px;margin:0 0 10px}p{font-size:13px;line-height:1.8;margin:6px 0;color:#5a6b7c}\
code{background:#f5f8fc;padding:1px 6px;border-radius:2px}</style></head><body><div class=\"box\">\
<h1>需要登录</h1><p>请在浏览器弹出的登录框里输入账号密码。</p>\
<p>请使用部署时配置的账号和密码。</p>\
<p>如果没弹出登录框，刷新页面即可。</p></div></body></html>";
    let mut resp = (
        StatusCode::UNAUTHORIZED,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        body,
    )
        .into_response();
    if let Ok(value) = "Basic realm=\"DeRouter\", charset=\"UTF-8\"".parse() {
        resp.headers_mut().insert(header::WWW_AUTHENTICATE, value);
    }
    resp
}

// 静态资源根目录
fn static_dir() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        std::env::var("STATIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."))
    })
}

// 只放行白名单后缀的静态文件，杜绝源码/配置被直接下载
async fn static_handler(uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let rel = if path.is_empty() { "index.html" } else { path };
    if rel.contains("..") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let allowed = [
        "html", "css", "js", "svg", "png", "ico", "jpg", "jpeg", "gif", "woff", "woff2", "map",
    ];
    let ext = rel
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if !allowed.contains(&ext.as_str()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mime = match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    match tokio::fs::read(static_dir().join(rel)).await {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "no-cache, must-revalidate"),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

fn read_file(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn run_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn parse_cpu() -> Option<(u64, u64)> {
    let content = read_file("/proc/stat")?;
    let line = content.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let fields: Vec<u64> = parts.filter_map(|v| v.parse().ok()).collect();
    if fields.len() < 4 {
        return None;
    }
    let idle = fields[3];
    let total: u64 = fields.iter().take(8).sum();
    Some((idle, total))
}

async fn cpu_usage() -> u8 {
    let Some((idle_a, total_a)) = parse_cpu() else {
        return 18;
    };
    sleep(Duration::from_millis(200)).await;
    let Some((idle_b, total_b)) = parse_cpu() else {
        return 18;
    };
    let dt = total_b.saturating_sub(total_a);
    let di = idle_b.saturating_sub(idle_a);
    if dt == 0 {
        0
    } else {
        ((100 * dt.saturating_sub(di)) / dt) as u8
    }
}

fn cpu_cores() -> u32 {
    std::thread::available_parallelism()
        .map(|v| v.get() as u32)
        .unwrap_or(1)
}

fn cpu_model() -> String {
    read_file("/proc/cpuinfo")
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split(':').nth(1))
                .map(|v| v.trim().to_string())
        })
        .unwrap_or_else(|| "未知处理器".to_string())
}

// CPU 温度：优先 coretemp 的 temp1（封装），其次 x86_pkg_temp
fn cpu_temps() -> (Option<f64>, Vec<f64>) {
    let mut package: Option<f64> = None;
    let mut cores: Vec<f64> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let name = std::fs::read_to_string(dir.join("name"))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            if name != "coretemp" {
                continue;
            }
            for idx in 1..=16 {
                let file = dir.join(format!("temp{}_input", idx));
                let Ok(raw) = std::fs::read_to_string(&file) else {
                    continue;
                };
                let Ok(milli) = raw.trim().parse::<f64>() else {
                    continue;
                };
                let value = milli / 1000.0;
                if idx == 1 {
                    package = Some(value);
                } else {
                    cores.push(value);
                }
            }
        }
    }
    if package.is_none() {
        for zone in std::fs::read_dir("/sys/class/thermal")
            .into_iter()
            .flatten()
            .flatten()
        {
            let dir = zone.path();
            let kind = std::fs::read_to_string(dir.join("type"))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            if kind != "x86_pkg_temp" {
                continue;
            }
            if let Ok(raw) = std::fs::read_to_string(dir.join("temp")) {
                if let Ok(milli) = raw.trim().parse::<f64>() {
                    package = Some(milli / 1000.0);
                    break;
                }
            }
        }
    }
    cores.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    (package, cores)
}

fn mem_detail() -> (u64, u64, u64) {
    let mut total = 0u64;
    let mut available = 0u64;
    if let Some(content) = read_file("/proc/meminfo") {
        for line in content.lines() {
            if line.starts_with("MemTotal:") {
                total = parse_kb(line);
            } else if line.starts_with("MemAvailable:") {
                available = parse_kb(line);
            }
        }
    }
    let used = total.saturating_sub(available);
    (total * 1024, used * 1024, available * 1024)
}

// 磁盘占用：df -B1 输出（强制英文表头避免解析歧义）
fn disk_usage(mounts: &[&str]) -> Vec<DiskInfo> {
    use std::process::Command;
    let mut cmd = Command::new("df");
    cmd.env("LC_ALL", "C")
        .arg("-B1")
        .arg("--output=source,size,used,avail,pcent,target");
    for mount in mounts {
        cmd.arg(mount);
    }
    let Ok(output) = cmd.output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut result = Vec::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 6 {
            continue;
        }
        let total: u64 = fields[1].parse().unwrap_or(0);
        let used: u64 = fields[2].parse().unwrap_or(0);
        let avail: u64 = fields[3].parse().unwrap_or(0);
        let percent: u8 = fields[4].trim_end_matches('%').parse().unwrap_or(0);
        result.push(DiskInfo {
            device: fields[0].to_string(),
            mount: fields[5].to_string(),
            total: human_bytes(total),
            used: human_bytes(used),
            available: human_bytes(avail),
            percent,
        });
    }
    result
}

// 系统启动时刻（/proc/stat 的 btime，按本机时区格式化为 "YYYY-MM-DD HH:MM"）
fn boot_time() -> String {
    use std::process::Command;
    let Some(ts) = read_file("/proc/stat").and_then(|s| {
        s.lines()
            .find(|l| l.starts_with("btime"))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
    }) else {
        return "--".to_string();
    };
    let Ok(out) = Command::new("date")
        .arg("-d")
        .arg(format!("@{}", ts))
        .arg("+%Y-%m-%d %H:%M")
        .output()
    else {
        return "--".to_string();
    };
    if !out.status.success() {
        return "--".to_string();
    }
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

// ===== 通用 HTTP 客户端：支持自定义方法 / 头 / 体，返回状态码与完整响应体 =====
async fn http_call(
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    extra_headers: &[(&str, &str)],
    body: Option<&str>,
) -> Option<(u16, String)> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let addr = format!("{}:{}", host, port);
    let mut stream =
        tokio::time::timeout(Duration::from_secs(4), tokio::net::TcpStream::connect(addr))
            .await
            .ok()?
            .ok()?;
    let mut request = format!(
        "{} {} HTTP/1.1\r\nHost: {}:{}\r\nUser-Agent: debian-router\r\nConnection: close\r\n",
        method, path, host, port
    );
    for (k, v) in extra_headers {
        request.push_str(&format!("{}: {}\r\n", k, v));
    }
    if let Some(b) = body {
        request.push_str(&format!("Content-Length: {}\r\n", b.len()));
        request.push_str("Content-Type: application/json\r\n");
    }
    request.push_str("\r\n");
    if let Some(b) = body {
        request.push_str(b);
    }
    tokio::time::timeout(Duration::from_secs(4), stream.write_all(request.as_bytes()))
        .await
        .ok()?
        .ok()?;
    let mut buf = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(6), stream.read_to_end(&mut buf)).await;
    let text = String::from_utf8_lossy(&buf).to_string();
    let (head, body_text) = text.split_once("\r\n\r\n")?;
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(0);
    let lower = head.to_ascii_lowercase();
    if lower.contains("transfer-encoding: chunked") {
        return Some((status, dechunk(body_text)));
    }
    Some((status, body_text.to_string()))
}

fn dechunk(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(idx) = rest.find("\r\n") {
        let Ok(size) = usize::from_str_radix(rest[..idx].trim(), 16) else {
            break;
        };
        if size == 0 {
            break;
        }
        let start = idx + 2;
        if rest.len() < start + size {
            break;
        }
        out.push_str(&rest[start..start + size]);
        rest = &rest[(start + size).min(rest.len())..];
        if rest.starts_with("\r\n") {
            rest = &rest[2..];
        }
    }
    out
}

// ===== 系统日志（journalctl） =====
#[derive(Deserialize)]
struct LogQuery {
    limit: Option<usize>,
}

#[derive(Serialize)]
struct LogLine {
    time: String,
    level: String,
    module: String,
    text: String,
}

async fn api_logs(Query(q): Query<LogQuery>) -> Json<Vec<LogLine>> {
    let limit = q.limit.unwrap_or(8).clamp(1, 100);
    let brief = limit <= 8;
    let fetch = if brief { (limit * 40).min(1000) } else { limit };
    let out = Command::new("journalctl")
        .args(["-n", &fetch.to_string(), "--no-pager", "-o", "short-iso"])
        .output();
    let Ok(out) = out else {
        return Json(Vec::new());
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut rows = Vec::new();
    for line in text.lines().rev() {
        let mut it = line.splitn(3, ' ');
        let Some(ts) = it.next() else { continue };
        let Some(host) = it.next() else { continue };
        let _ = host;
        let rest = it.next().unwrap_or("").trim();
        if rest.is_empty() {
            continue;
        }
        let (module, msg) = rest.split_once(':').unwrap_or(("system", rest));
        let lower = msg.to_ascii_lowercase();
        // 概览只看少量日志时，过滤 mihomo 的高频拨号噪音，避免刷屏
        if brief
            && module.trim().starts_with("mihomo")
            && (lower.contains("dial") || lower.contains("[tcp]") || lower.contains("[udp]"))
        {
            continue;
        }
        let level = if lower.contains("level=error") || lower.contains("level=fatal") {
            "错误"
        } else if lower.contains("level=warning") || lower.contains("level=warn") {
            "警告"
        } else if lower.contains("error") || lower.contains("failed") || lower.contains("fail") {
            "错误"
        } else if lower.contains("warn") || lower.contains("警告") {
            "警告"
        } else {
            "信息"
        };
        let time = ts.split('T').nth(1).unwrap_or(ts).chars().take(8).collect::<String>();
        let mut text = msg.trim().to_string();
        if text.chars().count() > 200 {
            text = text.chars().take(200).collect::<String>() + "…";
        }
        rows.push(LogLine {
            time,
            level: level.to_string(),
            module: module.trim().to_string(),
            text,
        });
        if rows.len() >= limit {
            break;
        }
    }
    rows.reverse();
    Json(rows)
}

// ===== 工具箱：ping / traceroute / dig =====
#[derive(Deserialize)]
struct ToolQuery {
    cmd: String,
    target: String,
}

async fn api_tool(Query(q): Query<ToolQuery>) -> Json<Value> {
    let target = q.target.trim().to_string();
    let safe = !target.is_empty()
        && target.len() <= 120
        && target
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_' | '/'));
    if !safe {
        return Json(json!({"ok": false, "output": "目标不合法，只能填域名或 IP"}));
    }
    let args: Vec<String> = match q.cmd.as_str() {
        "ping" => vec!["-c".into(), "4".into(), "-W".into(), "2".into(), target.clone()],
        "trace" => vec![
            "-n".into(),
            "-m".into(),
            "12".into(),
            "-w".into(),
            "2".into(),
            target.clone(),
        ],
        "dig" => vec!["+short".into(), "+time=3".into(), target.clone()],
        _ => return Json(json!({"ok": false, "output": "不支持的命令"})),
    };
    let prog = match q.cmd.as_str() {
        "ping" => "ping",
        "trace" => "traceroute",
        _ => "dig",
    };
    match Command::new(prog).args(&args).output() {
        Ok(out) => {
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            let text: String = text.lines().take(40).collect::<Vec<_>>().join("\n");
            Json(json!({"ok": out.status.success(), "output": if text.trim().is_empty() { "无输出（命令可能未安装）".to_string() } else { text }}))
        }
        Err(e) => Json(json!({"ok": false, "output": format!("执行失败：{}（可能未安装 {}）", e, prog)})),
    }
}

// ===== 配置备份下载 =====
async fn api_backup() -> Response {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let stamp = Command::new("date")
        .arg("+%Y%m%d-%H%M%S")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| ts.to_string());
    let file = format!("/mnt/backup/panel-backup-{}.tar.gz", stamp);
    let out = Command::new("tar")
        .args([
            "czf",
            &file,
            "-C",
            "/",
            "etc/debian-router",
            "etc/mihomo/config.yaml",
            "etc/systemd/system/debian-router.service",
        ])
        .output();
    let ok = matches!(&out, Ok(o) if o.status.success());
    if !ok {
        return (StatusCode::INTERNAL_SERVER_ERROR, "备份失败，请检查 /mnt/backup 是否可写")
            .into_response();
    }
    let Ok(data) = std::fs::read(&file) else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "读取备份文件失败").into_response();
    };
    (
        [
            (header::CONTENT_TYPE, "application/gzip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!(
                    "attachment; filename=\"debianrouter-backup-{}.tar.gz\"",
                    stamp
                ),
            ),
        ],
        data,
    )
        .into_response()
}

// ===== ARP 绑定 =====
#[derive(Serialize)]
struct ArpRow {
    ip: String,
    mac: String,
    device: String,
    state: String,
}

async fn api_arp() -> Json<Vec<ArpRow>> {
    let out = Command::new("ip").args(["neigh", "show"]).output();
    let Ok(out) = out else {
        return Json(Vec::new());
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut rows = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 3 || !fields.contains(&"lladdr") {
            continue;
        }
        let ip = fields[0].to_string();
        if !ip.starts_with("192.168.") && !ip.starts_with("10.") {
            continue;
        }
        let mac = fields[fields.iter().position(|f| *f == "lladdr").map(|i| i + 1).unwrap_or(2)]
            .to_string();
        let device = fields
            .iter()
            .position(|f| *f == "dev")
            .and_then(|i| fields.get(i + 1).copied())
            .unwrap_or("")
            .to_string();
        let upper = line.to_uppercase();
        let state = if upper.contains("PERMANENT") || upper.contains("NOARP") {
            "静态绑定"
        } else if upper.contains("REACHABLE") || upper.contains("STALE") || upper.contains("DELAY")
        {
            "动态"
        } else {
            "其他"
        };
        rows.push(ArpRow {
            ip,
            mac,
            device,
            state: state.to_string(),
        });
    }
    rows.sort_by(|a, b| a.ip.cmp(&b.ip));
    Json(rows)
}

#[derive(Deserialize)]
struct ArpBindReq {
    ip: String,
    mac: String,
}

async fn api_arp_bind(Json(req): Json<ArpBindReq>) -> Json<Value> {
    let ip_ok = req.ip.matches('.').count() == 3
        && req.ip.chars().all(|c| c.is_ascii_digit() || c == '.')
        && req.ip.len() <= 15;
    let mac_ok = req.mac.matches(':').count() == 5
        && req
            .mac
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '-')
        && req.mac.len() == 17;
    if !ip_ok || !mac_ok {
        return Json(json!({"ok": false, "message": "IP 或 MAC 格式不正确"}));
    }
    let device = default_route_iface().unwrap_or_else(|| "enp5s0".to_string());
    let out = Command::new("ip")
        .args([
            "neigh",
            "replace",
            &req.ip,
            "lladdr",
            req.mac.as_str(),
            "dev",
            &device,
            "nud",
            "permanent",
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => Json(json!({"ok": true, "message": format!("已在 {} 上绑定 {}", device, req.ip)})),
        Ok(o) => Json(json!({"ok": false, "message": String::from_utf8_lossy(&o.stderr).trim().to_string()})),
        Err(e) => Json(json!({"ok": false, "message": e.to_string()})),
    }
}

// ===== mihomo 状态与订阅导入 =====
fn mihomo_secret() -> String {
    if let Ok(v) = std::env::var("MIHOMO_SECRET") {
        if !v.trim().is_empty() {
            return v.trim().to_string();
        }
    }
    read_file("/etc/mihomo/config.yaml")
        .and_then(|s| {
            s.lines()
                .find(|l| l.trim_start().starts_with("secret:"))
                .and_then(|l| l.splitn(2, ':').nth(1))
                .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string())
        })
        .unwrap_or_default()
}

#[derive(Serialize)]
struct MihomoGroup {
    name: String,
    kind: String,
    now: String,
    count: usize,
}

#[derive(Serialize)]
struct MihomoInfo {
    ok: bool,
    version: String,
    mode: String,
    mixed_port: u16,
    node_count: usize,
    group_count: usize,
    rule_count: usize,
    groups: Vec<MihomoGroup>,
    message: String,
}

async fn api_mihomo_info() -> Json<MihomoInfo> {
    let secret = mihomo_secret();
    let auth = format!("Bearer {}", secret);
    let headers = [("Authorization", auth.as_str())];
    let mut info = MihomoInfo {
        ok: false,
        version: "-".to_string(),
        mode: "-".to_string(),
        mixed_port: 0,
        node_count: 0,
        group_count: 0,
        rule_count: 0,
        groups: Vec::new(),
        message: String::new(),
    };
    let Some((status, body)) =
        http_call("127.0.0.1", 9090, "GET", "/configs", &headers, None).await
    else {
        info.message = "连不上 127.0.0.1:9090，mihomo 可能未运行".to_string();
        return Json(info);
    };
    if status != 200 {
        info.message = format!("控制接口返回 {}，检查 secret 是否匹配", status);
        return Json(info);
    }
    if let Ok(v) = serde_json::from_str::<Value>(&body) {
        info.mode = v["mode"].as_str().unwrap_or("-").to_string();
        info.mixed_port = v["mixed-port"].as_u64().unwrap_or(0) as u16;
    }
    if let Some((_, txt)) = http_call("127.0.0.1", 9090, "GET", "/proxies", &headers, None).await {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            if let Some(map) = v["proxies"].as_object() {
                for (name, p) in map {
                    let kind = p["type"].as_str().unwrap_or("");
                    if matches!(
                        kind,
                        "Selector" | "URLTest" | "Fallback" | "LoadBalance" | "Relay" | "Compatible"
                    ) {
                        info.groups.push(MihomoGroup {
                            name: name.clone(),
                            kind: kind.to_string(),
                            now: p["now"].as_str().unwrap_or("-").to_string(),
                            count: p["all"].as_array().map(|a| a.len()).unwrap_or(0),
                        });
                    } else if !matches!(
                        name.as_str(),
                        "DIRECT" | "REJECT" | "REJECT-DROP" | "PASS" | "COMPATIBLE" | "GLOBAL"
                    ) {
                        info.node_count += 1;
                    }
                }
            }
        }
    }
    if let Some((_, txt)) = http_call("127.0.0.1", 9090, "GET", "/version", &headers, None).await {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            info.version = v["version"].as_str().unwrap_or("-").to_string();
        }
    }
    if let Some((_, txt)) = http_call("127.0.0.1", 9090, "GET", "/rules", &headers, None).await {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            info.rule_count = v["rules"].as_array().map(|a| a.len()).unwrap_or(0);
        }
    }
    info.groups.sort_by(|a, b| a.name.cmp(&b.name));
    info.group_count = info.groups.len();
    info.ok = true;
    Json(info)
}

fn download_url(url: &str) -> Result<String, String> {
    let script = "import sys,urllib.request\ntry:\n r=urllib.request.urlopen(urllib.request.Request(sys.argv[1],headers={'User-Agent':'clash-verge/2.0'}),timeout=25)\n sys.stdout.write(r.read().decode('utf-8','replace'))\nexcept Exception as e:\n sys.stderr.write(type(e).__name__+': '+str(e))\n sys.exit(2)";
    let out = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(url)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err: String = String::from_utf8_lossy(&out.stderr).chars().take(300).collect();
        return Err(if err.trim().is_empty() {
            "下载失败".to_string()
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

// 取 YAML 中某个顶层键的整段（含键名行与缩进子行）
fn yaml_section(text: &str, key: &str) -> Option<String> {
    let head = format!("{}:", key);
    let mut started = false;
    let mut out = String::new();
    for line in text.lines() {
        if !started {
            if line.trim_start().starts_with(&head) && !line.starts_with(' ') && !line.starts_with('\t') {
                started = true;
                out.push_str(line);
                out.push('\n');
            }
            continue;
        }
        let is_top = !line.trim().is_empty() && !line.starts_with(' ') && !line.starts_with('\t') && !line.starts_with('-');
        if is_top {
            break;
        }
        out.push_str(line);
        out.push('\n');
    }
    if started {
        Some(out)
    } else {
        None
    }
}

// 用新段落替换（或追加）原 YAML 中的同名顶层键
fn yaml_replace_section(original: &str, key: &str, section: &str) -> String {
    let head = format!("{}:", key);
    let mut out = String::new();
    let mut skipping = false;
    let mut inserted = false;
    for line in original.lines() {
        let is_top = !line.trim().is_empty() && !line.starts_with(' ') && !line.starts_with('\t');
        if is_top {
            skipping = false;
            if line.trim_start().starts_with(&head) {
                if !inserted {
                    out.push_str(section);
                    if !section.ends_with('\n') {
                        out.push('\n');
                    }
                    inserted = true;
                }
                skipping = true;
                continue;
            }
        }
        if skipping {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if !inserted {
        out.push('\n');
        out.push_str(section);
        if !section.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

fn count_nodes(section: &str) -> usize {
    section
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("- name:") || t.starts_with("- {name:")
        })
        .count()
}

// ===== 设备识别：厂商 / 类型 / 系统 / 在用应用 =====

#[derive(Serialize, Clone)]
struct AppUse {
    name: String,
    hits: usize,
}

#[derive(Serialize, Clone)]
struct DeviceInfo {
    ip: String,
    mac: String,
    vendor: String,
    category: String,
    os: String,
    evidence: String,
    online: bool,
    ttl: Option<u8>,
    ports: Vec<u16>,
    apps: Vec<AppUse>,
    traffic_down: u64,
    traffic_up: u64,
}

// ===== 每设备流量累计：采样 mihomo /connections 的增量 =====

#[derive(Default)]
struct TrafficMeter {
    last: HashMap<String, (String, u64, u64)>,
    total: HashMap<String, (u64, u64)>,
}

fn traffic_meter() -> &'static Mutex<TrafficMeter> {
    static M: OnceLock<Mutex<TrafficMeter>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(TrafficMeter::default()))
}

const TRAFFIC_FILE: &str = "/etc/debian-router/device-traffic.json";

fn load_traffic_totals() {
    let Ok(text) = std::fs::read_to_string(TRAFFIC_FILE) else {
        return;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return;
    };
    let Ok(mut m) = traffic_meter().lock() else {
        return;
    };
    // 新格式：{ total: {ip:{down,up}}, last: {id:{ip,down,up}} }；旧格式顶层直接是 ip 映射
    let (total_obj, last_obj) = match v.get("total") {
        Some(t) => (t.as_object(), v.get("last").and_then(|l| l.as_object())),
        None => (v.as_object(), None),
    };
    if let Some(obj) = total_obj {
        for (ip, pair) in obj {
            let d = pair.get("down").and_then(|x| x.as_u64()).unwrap_or(0);
            let u = pair.get("up").and_then(|x| x.as_u64()).unwrap_or(0);
            m.total.insert(ip.clone(), (d, u));
        }
    }
    if let Some(obj) = last_obj {
        for (id, e) in obj {
            let ip = e.get("ip").and_then(|x| x.as_str()).unwrap_or("");
            if ip.is_empty() {
                continue;
            }
            let d = e.get("down").and_then(|x| x.as_u64()).unwrap_or(0);
            let u = e.get("up").and_then(|x| x.as_u64()).unwrap_or(0);
            m.last.insert(id.clone(), (ip.to_string(), d, u));
        }
    }
}

fn save_traffic_totals() {
    let Ok(m) = traffic_meter().lock() else {
        return;
    };
    let mut total = serde_json::Map::new();
    for (ip, (d, u)) in m.total.iter() {
        total.insert(ip.clone(), json!({"down": d, "up": u}));
    }
    let mut last = serde_json::Map::new();
    for (id, (ip, d, u)) in m.last.iter() {
        last.insert(id.clone(), json!({"ip": ip, "down": d, "up": u}));
    }
    let doc = json!({"total": total, "last": last});
    let tmp = format!("{}.tmp", TRAFFIC_FILE);
    if std::fs::write(&tmp, doc.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, TRAFFIC_FILE);
    }
}

async fn sample_traffic_once() {
    let auth = format!("Bearer {}", mihomo_secret());
    let Some((status, body)) = http_call(
        "127.0.0.1",
        9090,
        "GET",
        "/connections",
        &[("Authorization", auth.as_str())],
        None,
    )
    .await
    else {
        return;
    };
    if status != 200 {
        return;
    }
    let Ok(v) = serde_json::from_str::<Value>(&body) else {
        return;
    };
    let Some(conns) = v.get("connections").and_then(|c| c.as_array()) else {
        return;
    };
    let Ok(mut m) = traffic_meter().lock() else {
        return;
    };
    let mut next: HashMap<String, (String, u64, u64)> = HashMap::with_capacity(conns.len());
    for c in conns {
        let id = c.get("id").and_then(|x| x.as_str()).unwrap_or("");
        let src = c
            .pointer("/metadata/sourceIP")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        if id.is_empty() || src.is_empty() {
            continue;
        }
        let d = c.get("download").and_then(|x| x.as_u64()).unwrap_or(0);
        let u = c.get("upload").and_then(|x| x.as_u64()).unwrap_or(0);
        let (dd, du) = match m.last.get(id) {
            Some((_, pd, pu)) => (d.saturating_sub(*pd), u.saturating_sub(*pu)),
            None => (d, u),
        };
        if dd > 0 || du > 0 {
            let e = m.total.entry(src.to_string()).or_insert((0, 0));
            e.0 += dd;
            e.1 += du;
        }
        next.insert(id.to_string(), (src.to_string(), d, u));
    }
    m.last = next;
}

async fn device_traffic_loop() {
    load_traffic_totals();
    let mut tick: u32 = 0;
    loop {
        sample_traffic_once().await;
        tick += 1;
        if tick % 3 == 0 {
            save_traffic_totals();
        }
        sleep(Duration::from_secs(10)).await;
    }
}

fn apply_traffic(list: &mut [DeviceInfo]) {
    let totals = traffic_meter()
        .lock()
        .map(|m| m.total.clone())
        .unwrap_or_default();
    for d in list.iter_mut() {
        if let Some((a, b)) = totals.get(&d.ip) {
            d.traffic_down = *a;
            d.traffic_up = *b;
        }
    }
}

fn mac_random(mac: &str) -> bool {
    mac.split(':')
        .next()
        .and_then(|b| u8::from_str_radix(b, 16).ok())
        .map(|v| v & 0x02 != 0)
        .unwrap_or(false)
}

fn oui_lookup(mac: &str) -> (&'static str, &'static str) {
    let p: String = mac.to_ascii_lowercase().chars().take(8).collect();
    match p.as_str() {
        "bc:24:11" | "52:54:00" | "00:15:5d" | "00:50:56" => ("虚拟化平台", "虚拟机"),
        "ac:1f:6b" | "f0:18:98" | "3c:22:fb" | "8c:85:90" | "dc:a9:04" | "14:7d:da" | "90:b0:ed"
        | "04:d3:cf" | "6c:19:c0" | "a4:c3:f0" | "b8:78:2e" => ("Apple", "Apple"),
        "00:e0:fc" | "48:46:fb" | "70:72:3c" | "88:53:d4" | "20:f3:a3" => ("华为", "手机"),
        "64:cc:2e" | "78:11:dc" | "f8:a4:5f" | "50:8f:4c" | "8c:be:be" => ("小米", "手机"),
        "44:04:44" | "90:9c:4a" | "5c:5b:35" | "d8:9e:3f" => ("OPPO", "手机"),
        "3c:1e:04" | "84:38:38" => ("vivo", "手机"),
        "5c:0a:5b" | "78:1d:fa" | "84:25:db" | "e4:7c:f9" => ("三星", "手机"),
        "3c:6a:a7" | "84:9e:56" => ("荣耀", "手机"),
        "c0:ee:fb" | "94:65:2d" => ("一加", "手机"),
        "00:1b:21" | "3c:97:0e" | "8c:16:45" | "a4:bb:6d" => ("Intel", "电脑"),
        "00:e0:4c" | "00:1f:bc" => ("Realtek", "电脑"),
        "00:14:22" | "b8:2a:72" | "f8:b1:56" => ("Dell", "电脑"),
        "00:1f:29" | "3c:d9:2b" | "9c:b6:54" => ("HP", "电脑"),
        "00:12:fe" | "54:ee:75" | "e8:6a:64" => ("Lenovo", "电脑"),
        "00:1a:92" | "2c:56:dc" | "04:d4:c4" => ("ASUS", "电脑"),
        "00:16:17" | "4c:cc:6a" => ("微星", "电脑"),
        "1c:1b:0d" | "40:8d:5c" => ("技嘉", "电脑"),
        "70:85:c2" | "d0:50:99" => ("华擎", "电脑"),
        "0c:c4:7a" | "3c:ec:ef" => ("Supermicro", "服务器"),
        "00:e0:81" => ("TYAN", "服务器"),
        "b8:27:eb" | "dc:a6:32" | "e4:5f:01" => ("树莓派", "物联网"),
        "00:11:32" => ("群晖", "NAS"),
        "24:0a:c4" | "84:f3:eb" | "a4:cf:12" | "ec:fa:bc" => ("Espressif", "物联网"),
        "50:c7:bf" | "98:da:c4" | "60:32:b1" => ("TP-Link", "网络设备"),
        _ => ("", ""),
    }
}

fn dns_app(host: &str) -> Option<&'static str> {
    let h = host.to_ascii_lowercase();
    const RULES: &[(&str, &str)] = &[
        ("youtube", "YouTube"),
        ("ytimg", "YouTube"),
        ("googlevideo", "YouTube"),
        ("douyin", "抖音"),
        ("zijieapi", "抖音"),
        ("snssdk", "抖音"),
        ("ixigua", "西瓜视频"),
        ("toutiao", "今日头条"),
        ("weixin", "微信"),
        ("wechat", "微信"),
        ("wx.qq", "微信"),
        ("qq.com", "腾讯系"),
        ("tencent", "腾讯系"),
        ("qpic", "腾讯系"),
        ("gtimg", "腾讯系"),
        ("myapp", "腾讯系"),
        ("bilibili", "B站"),
        ("hdslb", "B站"),
        ("bilivideo", "B站"),
        ("taobao", "淘宝"),
        ("tmall", "淘宝"),
        ("alicdn", "阿里系"),
        ("alipay", "支付宝"),
        ("alibaba", "阿里系"),
        ("aliyun", "阿里云"),
        ("dingtalk", "钉钉"),
        ("jd.com", "京东"),
        ("360buyimg", "京东"),
        ("pinduoduo", "拼多多"),
        ("yangkeduo", "拼多多"),
        ("meituan", "美团"),
        ("dianping", "大众点评"),
        ("163.com", "网易"),
        ("netease", "网易"),
        ("126.net", "网易"),
        ("iqiyi", "爱奇艺"),
        ("youku", "优酷"),
        ("mgtv", "芒果TV"),
        ("kugou", "酷狗"),
        ("kuwo", "酷我"),
        ("gstatic", "Google"),
        ("googleapis", "Google"),
        ("google", "Google"),
        ("gmail", "Gmail"),
        ("windowsupdate", "Windows 更新"),
        ("msftconnecttest", "Windows 更新"),
        ("microsoft", "微软"),
        ("live.com", "微软"),
        ("icloud", "iCloud"),
        ("mzstatic", "Apple"),
        ("cdn-apple", "Apple"),
        ("apple", "Apple"),
        ("steampowered", "Steam"),
        ("steamcontent", "Steam"),
        ("steam", "Steam"),
        ("epicgames", "Epic"),
        ("telegram", "Telegram"),
        ("t.me", "Telegram"),
        ("whatsapp", "WhatsApp"),
        ("fbcdn", "Facebook"),
        ("facebook", "Facebook"),
        ("instagram", "Instagram"),
        ("tiktok", "TikTok"),
        ("byteoversea", "TikTok"),
        ("twimg", "X"),
        ("twitter", "X"),
        ("github", "GitHub"),
        ("openai", "OpenAI"),
        ("chatgpt", "ChatGPT"),
        ("oaistatic", "ChatGPT"),
        ("netflix", "Netflix"),
        ("nflxvideo", "Netflix"),
        ("spotify", "Spotify"),
    ];
    for (k, v) in RULES {
        if h.contains(k) {
            return Some(v);
        }
    }
    None
}

fn is_telemetry(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    [
        "telemetry",
        "events.data",
        "dig.bdurl",
        "-mon.",
        "mon.",
        "analytics",
        "tracker",
        "beacon",
        "sdklog",
        "log.",
        "report.",
    ]
    .iter()
    .any(|k| h.contains(k))
}

fn read_tail(path: &str, max_bytes: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(max_bytes);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut buf = Vec::new();
    let _ = f.take(max_bytes).read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).to_string()
}

fn json_field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{}\":\"", key);
    let i = line.find(&pat)? + pat.len();
    let rest = &line[i..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn dns_usage() -> HashMap<String, Vec<AppUse>> {
    let text = read_tail(
        "/mnt/data/services/adguard/work/data/querylog.json",
        6 * 1024 * 1024,
    );
    let mut per: HashMap<String, HashMap<&'static str, Vec<String>>> = HashMap::new();
    for line in text.lines().rev().take(15000) {
        let Some(host) = json_field(line, "QH") else {
            continue;
        };
        let Some(ip) = json_field(line, "IP") else {
            continue;
        };
        if !ip.starts_with("192.168.") && !ip.starts_with("10.") {
            continue;
        }
        if is_telemetry(host) {
            continue;
        }
        if let Some(app) = dns_app(host) {
            let entry = per.entry(ip.to_string()).or_default().entry(app).or_default();
            let h = host.to_ascii_lowercase();
            if !entry.contains(&h) {
                entry.push(h);
            }
        }
    }
    let mut out: HashMap<String, Vec<AppUse>> = HashMap::new();
    for (ip, apps) in per {
        let mut list: Vec<AppUse> = apps
            .into_iter()
            .map(|(name, doms)| AppUse {
                name: name.to_string(),
                hits: doms.len(),
            })
            .collect();
        list.sort_by(|a, b| b.hits.cmp(&a.hits));
        list.truncate(6);
        out.insert(ip, list);
    }
    out
}

async fn probe_ports(ip: &str) -> Vec<u16> {
    let mut out = Vec::new();
    for p in [22u16, 139, 445, 3389, 62078, 5555] {
        let addr = format!("{}:{}", ip, p);
        let ok = tokio::time::timeout(
            Duration::from_millis(600),
            tokio::net::TcpStream::connect(&addr),
        )
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false);
        if ok {
            out.push(p);
        }
    }
    out
}

async fn probe_ttl(ip: &str) -> Option<u8> {
    let out = tokio::time::timeout(
        Duration::from_millis(1600),
        tokio::process::Command::new("ping")
            .args(["-c", "1", "-W", "1", ip])
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let idx = text.find("ttl=")? + 4;
    text[idx..]
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse::<u8>()
        .ok()
}

fn classify(
    mac: &str,
    vendor: &str,
    kind: &str,
    ports: &[u16],
    ttl: Option<u8>,
) -> (&'static str, &'static str, String) {
    let has = |p: u16| ports.contains(&p);
    if has(62078) {
        return (
            "手机/平板",
            "iOS / iPadOS",
            "端口 62078（Apple 设备同步服务）".to_string(),
        );
    }
    if has(445) || has(139) || has(3389) {
        let list: Vec<String> = [139u16, 445, 3389]
            .iter()
            .filter(|p| has(**p))
            .map(|p| p.to_string())
            .collect();
        return (
            "电脑",
            "Windows",
            format!("开放共享/远程桌面端口 {}", list.join(",")),
        );
    }
    if has(5555) {
        return ("手机/平板", "Android", "端口 5555（ADB 调试）".to_string());
    }
    if has(22) && kind == "Apple" {
        return ("电脑", "macOS", "Apple 网卡 + SSH 22".to_string());
    }
    if has(22) {
        return ("电脑", "Linux", "开放 SSH 22".to_string());
    }
    if kind == "虚拟机" {
        return ("虚拟机", "--", "虚拟化平台 MAC 前缀".to_string());
    }
    if kind == "服务器" || kind == "NAS" || kind == "网络设备" || kind == "物联网" {
        let cat = match kind {
            "服务器" => "服务器",
            "NAS" => "NAS",
            "网络设备" => "网络设备",
            _ => "物联网",
        };
        return (cat, "--", format!("{} 厂商前缀", vendor));
    }
    if mac_random(mac) {
        let os = if ttl == Some(64) { "iOS / Android" } else { "移动设备" };
        return (
            "手机/平板",
            os,
            "隐私随机 MAC（手机默认开启）".to_string(),
        );
    }
    if kind == "手机" {
        return ("手机/平板", "iOS / Android", format!("{} 厂商前缀", vendor));
    }
    if kind == "Apple" {
        return ("电脑", "macOS", "Apple MAC 前缀".to_string());
    }
    match ttl {
        Some(128) => ("电脑", "Windows", "TTL 128".to_string()),
        Some(64) => ("电脑", "Linux / 类 Unix", "TTL 64".to_string()),
        Some(t) if t > 200 => ("网络设备", "--", format!("TTL {}", t)),
        Some(t) => ("未知", "--", format!("TTL {}", t)),
        None => ("未知", "--", "无响应，仅 ARP 可见".to_string()),
    }
}

fn devices_cache() -> &'static Mutex<Option<(u64, Vec<DeviceInfo>)>> {
    static CACHE: OnceLock<Mutex<Option<(u64, Vec<DeviceInfo>)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn ip_sort_key(ip: &str) -> (u32, u32, u32, u32) {
    let mut parts = ip.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[derive(Deserialize)]
struct DeviceQuery {
    fresh: Option<u8>,
}

async fn api_devices(Query(q): Query<DeviceQuery>) -> Json<Vec<DeviceInfo>> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let force = q.fresh.unwrap_or(0) == 1;
    if !force {
        let cached = devices_cache().lock().ok().and_then(|g| g.as_ref().cloned());
        if let Some((ts, list)) = cached {
            if now.saturating_sub(ts) < 120 {
                let mut out = list;
                apply_traffic(&mut out);
                return Json(out);
            }
        }
    }

    let text = Command::new("ip")
        .args(["neigh", "show"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let mut base: Vec<(String, String, bool)> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 3 || !line.contains("lladdr") {
            continue;
        }
        let ip = f[0].to_string();
        if !ip.starts_with("192.168.") && !ip.starts_with("10.") {
            continue;
        }
        let mac = f[f.iter().position(|x| *x == "lladdr").map(|i| i + 1).unwrap_or(2)]
            .to_ascii_lowercase();
        let online = !line.contains("FAILED") && !line.contains("INCOMPLETE");
        base.push((ip, mac, online));
    }
    base.sort_by(|a, b| ip_sort_key(&a.0).cmp(&ip_sort_key(&b.0)));
    let usage = dns_usage();

    let mut handles = Vec::new();
    for (ip, mac, online) in base {
        handles.push(tokio::spawn(async move {
            let ports = probe_ports(&ip).await;
            let ttl = probe_ttl(&ip).await;
            (ip, mac, online, ports, ttl)
        }));
    }

    let mut list = Vec::new();
    let gateway = Command::new("ip")
        .args(["route", "show", "default"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
        .lines()
        .find_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let i = f.iter().position(|x| *x == "via")?;
            f.get(i + 1).map(|s| s.to_string())
        })
        .unwrap_or_default();
    for h in handles {
        if let Ok((ip, mac, online, ports, ttl)) = h.await {
            let (vendor, kind) = oui_lookup(&mac);
            let (category, os, evidence) = if ip == gateway {
                ("路由器 / 网关", "--", "默认网关地址".to_string())
            } else {
                classify(&mac, vendor, kind, &ports, ttl)
            };
            let apps = usage.get(&ip).cloned().unwrap_or_default();
            let evidence = if category == "未知" && !apps.is_empty() {
                format!("{} · 有 DNS 查询，确认在线", evidence)
            } else {
                evidence
            };
            list.push(DeviceInfo {
                apps,
                ip,
                mac,
                vendor: vendor.to_string(),
                category: category.to_string(),
                os: os.to_string(),
                evidence,
                online,
                ttl,
                ports,
                traffic_down: 0,
                traffic_up: 0,
            });
        }
    }
    apply_traffic(&mut list);
    list.sort_by(|a, b| ip_sort_key(&a.ip).cmp(&ip_sort_key(&b.ip)));
    if let Ok(mut g) = devices_cache().lock() {
        *g = Some((now, list.clone()));
    }
    Json(list)
}

#[derive(Deserialize)]
struct MihomoImportReq {
    url: Option<String>,
    content: Option<String>,
    reload: Option<bool>,
}

#[derive(Serialize)]
struct ImportResult {
    ok: bool,
    message: String,
    nodes: usize,
    groups: usize,
    backup: String,
}

async fn api_mihomo_import(Json(req): Json<MihomoImportReq>) -> Json<ImportResult> {
    let fail = |msg: String| {
        Json(ImportResult {
            ok: false,
            message: msg,
            nodes: 0,
            groups: 0,
            backup: String::new(),
        })
    };
    if req.reload.unwrap_or(false) {
        let auth = format!("Bearer {}", mihomo_secret());
        let payload = "{\"path\":\"/etc/mihomo/config.yaml\"}";
        let reload = http_call(
            "127.0.0.1",
            9090,
            "PUT",
            "/configs?force=true",
            &[("Authorization", auth.as_str())],
            Some(payload),
        )
        .await;
        let ok = matches!(&reload, Some((s, _)) if *s == 204 || *s == 200 || *s == 0);
        return Json(ImportResult {
            ok,
            message: if ok {
                "配置已重载".to_string()
            } else {
                "重载失败，mihomo 控制接口无响应".to_string()
            },
            nodes: 0,
            groups: 0,
            backup: String::new(),
        });
    }
    let raw = if let Some(content) = req.content.filter(|c| !c.trim().is_empty()) {
        content
    } else if let Some(url) = req.url.filter(|u| !u.trim().is_empty()) {
        let url = url.trim().to_string();
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return fail("订阅链接必须以 http:// 或 https:// 开头".to_string());
        }
        match download_url(&url) {
            Ok(text) => text,
            Err(e) => {
                let last = e
                    .lines()
                    .map(|l| l.trim())
                    .filter(|l| !l.is_empty())
                    .last()
                    .unwrap_or("网络不可达");
                return fail(format!("下载订阅失败：{}", last));
            }
        }
    } else {
        return fail("请提供订阅链接或 YAML 内容".to_string());
    };
    let raw = raw.trim_start_matches('\u{feff}').to_string();
    if raw.trim().is_empty() {
        return fail("导入内容为空".to_string());
    }
    let Some(proxies) = yaml_section(&raw, "proxies") else {
        return fail("内容里没有 proxies 段，不是 Clash / Mihomo 格式。请用订阅转换得到 Clash 格式后再导入。".to_string());
    };
    let nodes = count_nodes(&proxies);
    if nodes == 0 {
        return fail("proxies 段里没有解析到节点".to_string());
    }
    let groups_section = yaml_section(&raw, "proxy-groups");

    let config_path = "/etc/mihomo/config.yaml";
    let Ok(original) = std::fs::read_to_string(config_path) else {
        return fail("读不到 /etc/mihomo/config.yaml".to_string());
    };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let backup = format!("{}.bak.{}", config_path, stamp);
    if std::fs::copy(config_path, &backup).is_err() {
        return fail("备份原配置失败".to_string());
    }
    let mut updated = yaml_replace_section(&original, "proxies", &proxies);
    if let Some(g) = groups_section.as_ref() {
        updated = yaml_replace_section(&updated, "proxy-groups", g);
    }
    let tmp = format!("{}.tmp", config_path);
    if std::fs::write(&tmp, &updated).is_err() || std::fs::rename(&tmp, config_path).is_err() {
        return fail("写入配置失败".to_string());
    }
    // 让 mihomo 重载；失败则回滚
    let secret = mihomo_secret();
    let auth = format!("Bearer {}", secret);
    let payload = format!("{{\"path\":\"{}\"}}", config_path);
    let reload = http_call(
        "127.0.0.1",
        9090,
        "PUT",
        "/configs?force=true",
        &[("Authorization", auth.as_str())],
        Some(&payload),
    )
    .await;
    let reloaded = matches!(&reload, Some((s, _)) if *s == 204 || *s == 200 || *s == 0);
    if !reloaded {
        let _ = std::fs::copy(&backup, config_path);
        let _ = http_call(
            "127.0.0.1",
            9090,
            "PUT",
            "/configs?force=true",
            &[("Authorization", auth.as_str())],
            Some(&payload),
        )
        .await;
        let detail = reload.map(|(s, b)| format!("HTTP {} {}", s, b.chars().take(200).collect::<String>())).unwrap_or_else(|| "无响应".to_string());
        return fail(format!("配置写入后 mihomo 重载失败，已回滚。{}", detail));
    }
    let group_count = groups_section
        .as_ref()
        .map(|g| g.lines().filter(|l| l.trim_start().starts_with("- name:")).count())
        .unwrap_or(0);
    Json(ImportResult {
        ok: true,
        message: format!(
            "已导入 {} 个节点{}，配置已重载",
            nodes,
            if group_count > 0 {
                format!("、{} 个策略组", group_count)
            } else {
                String::new()
            }
        ),
        nodes,
        groups: group_count,
        backup,
    })
}

async fn api_system() -> Json<SystemInfo> {
    let (cpu_temp, core_temps) = cpu_temps();
    let (total, used, available) = mem_detail();
    let mem_percent = if total == 0 {
        0
    } else {
        ((100 * used) / total) as u8
    };
    let load = read_file("/proc/loadavg").unwrap_or_default();
    let parts: Vec<f64> = load
        .split_whitespace()
        .take(3)
        .filter_map(|v| v.parse().ok())
        .collect();
    Json(SystemInfo {
        cpu_model: cpu_model(),
        cores: cpu_cores(),
        cpu_temp,
        core_temps,
        mem_total: human_bytes(total),
        mem_used: human_bytes(used),
        mem_available: human_bytes(available),
        mem_percent,
        load1: parts.first().copied().unwrap_or(0.0),
        load5: parts.get(1).copied().unwrap_or(0.0),
        load15: parts.get(2).copied().unwrap_or(0.0),
        uptime: read_uptime_human(),
        boot_time: boot_time(),
        disks: disk_usage(&["/", "/mnt/data", "/mnt/backup"]),
    })
}

fn load1() -> f64 {
    read_file("/proc/loadavg")
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse().ok()))
        .unwrap_or(0.0)
}

fn parse_kb(line: &str) -> u64 {
    line.split_whitespace()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

fn memory_usage() -> u8 {
    let Some(content) = read_file("/proc/meminfo") else {
        return 0;
    };
    let mut total = 0u64;
    let mut available = 0u64;
    for line in content.lines() {
        if line.starts_with("MemTotal:") {
            total = parse_kb(line);
        } else if line.starts_with("MemAvailable:") {
            available = parse_kb(line);
        }
    }
    if total == 0 {
        0
    } else {
        ((100 * total.saturating_sub(available)) / total) as u8
    }
}

fn read_net_dev() -> HashMap<String, (u64, u64)> {
    let mut result = HashMap::new();
    let Some(content) = read_file("/proc/net/dev") else {
        return result;
    };
    for line in content.lines().skip(2) {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else { continue };
        let name = name.trim_end_matches(':').to_string();
        let Some(rx) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        for _ in 0..7 {
            let _ = parts.next();
        }
        let Some(tx) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        result.insert(name, (rx, tx));
    }
    result
}

fn human_bytes(value: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = value as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    format!("{:.1} {}", v, UNITS[unit])
}

// /proc/net/tcp 里的地址是小端十六进制，例如 0100007F 表示 127.0.0.1。
fn hex_addr_to_ip(hex: &str) -> String {
    if hex.len() != 8 {
        return hex.to_string();
    }
    let Ok(value) = u32::from_str_radix(hex, 16) else {
        return hex.to_string();
    };
    let bytes = value.to_le_bytes();
    format!("{}.{}.{}.{}", bytes[0], bytes[1], bytes[2], bytes[3])
}

fn parse_proc_addr(raw: &str) -> String {
    let Some((ip, port_hex)) = raw.split_once(':') else {
        return raw.to_string();
    };
    let port = u16::from_str_radix(port_hex, 16)
        .map(|value| value.to_string())
        .unwrap_or_else(|_| port_hex.to_string());
    let ip_display = if ip.len() == 8 {
        hex_addr_to_ip(ip)
    } else if ip.len() == 32 {
        let groups: Vec<String> = ip
            .as_bytes()
            .chunks(8)
            .filter_map(|chunk| std::str::from_utf8(chunk).ok())
            .filter_map(|text| u16::from_str_radix(text, 16).ok())
            .map(|value| format!("{:x}", value))
            .collect();
        if groups.is_empty() {
            ip.to_string()
        } else {
            format!("[::{}]", groups.join(":"))
        }
    } else {
        ip.to_string()
    };
    format!("{}:{}", ip_display, port)
}

fn tcp_state_name(code: &str) -> &'static str {
    match code {
        "01" => "ESTABLISHED",
        "02" => "SYN_SENT",
        "03" => "SYN_RECV",
        "04" => "FIN_WAIT1",
        "05" => "FIN_WAIT2",
        "06" => "TIME_WAIT",
        "07" => "CLOSE",
        "08" => "CLOSE_WAIT",
        "09" => "LAST_ACK",
        "0A" => "LISTEN",
        "0B" => "CLOSING",
        _ => "UNKNOWN",
    }
}

fn tcp_state_note(state: &str) -> &'static str {
    match state {
        "ESTABLISHED" => "正常通信中的连接",
        "LISTEN" => "服务端监听端口",
        "TIME_WAIT" => "主动关闭后的等待，短时出现正常",
        "CLOSE_WAIT" => "对端已关闭，本端未释放，持续堆积需排查程序",
        "SYN_SENT" => "正在发起连接，持续不降可能连不上",
        "SYN_RECV" => "收到 SYN 待确认，突增可能是 SYN 攻击",
        "FIN_WAIT1" | "FIN_WAIT2" => "正在关闭连接",
        "LAST_ACK" | "CLOSING" | "CLOSE" => "关闭过程中的中间态",
        _ => "其他状态",
    }
}

// 从 /proc/sys/net/netfilter/ 读取 conntrack 当前值与上限，失败返回 (0, 0)。
fn read_conntrack() -> (u64, u64) {
    let count = read_file("/proc/sys/net/netfilter/nf_conntrack_count")
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let max = read_file("/proc/sys/net/netfilter/nf_conntrack_max")
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    (count, max)
}

fn parse_proc_connections(path: &str, proto: &str) -> Vec<Connection> {
    let Some(content) = read_file(path) else {
        return Vec::new();
    };
    content
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let _sl = fields.next()?;
            let local = fields.next()?;
            let remote = fields.next()?;
            let state = fields.next()?;
            // tx_queue:rx_queue, tr:tm->when, retrnsmt, uid, timeout, inode
            for _ in 0..5 {
                let _ = fields.next();
            }
            let inode = fields.next().unwrap_or("-");
            Some(Connection {
                proto: proto.to_string(),
                local: parse_proc_addr(local),
                remote: parse_proc_addr(remote),
                state: if proto == "TCP" {
                    tcp_state_name(state).to_string()
                } else {
                    "UDP".to_string()
                },
                inode: inode.to_string(),
            })
        })
        .collect()
}

// 解析 /proc/net/snmp：每两行为一组（表头 + 数值），按协议前缀归类。
fn parse_proc_snmp() -> Vec<ProtoGroup> {
    let Some(content) = read_file("/proc/net/snmp") else {
        return Vec::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let mut groups: Vec<ProtoGroup> = Vec::new();
    let mut i = 0;
    while i + 1 < lines.len() {
        let head = lines[i];
        let values = lines[i + 1];
        i += 2;
        let Some((proto, key_part)) = head.split_once(':') else {
            continue;
        };
        let Some((_, val_part)) = values.split_once(':') else {
            continue;
        };
        // 只保留常见的几类协议，避免 TcpExt / IcmpMsg 过长干扰展示
        if !matches!(proto, "Ip" | "Tcp" | "Udp" | "Icmp" | "IcmpMsg") {
            continue;
        }
        let keys: Vec<&str> = key_part.split_whitespace().collect();
        let vals: Vec<&str> = val_part.split_whitespace().collect();
        let counters: Vec<ProtoCounter> = keys
            .iter()
            .zip(vals.iter())
            .map(|(k, v)| ProtoCounter {
                name: k.to_string(),
                value: v.to_string(),
            })
            .collect();
        groups.push(ProtoGroup {
            proto: proto.to_string(),
            counters,
        });
    }
    groups
}

fn snmp_value(groups: &[ProtoGroup], proto: &str, name: &str) -> u64 {
    groups
        .iter()
        .find(|g| g.proto == proto)
        .and_then(|g| g.counters.iter().find(|c| c.name == name))
        .and_then(|c| c.value.parse::<u64>().ok())
        .unwrap_or(0)
}

fn fallback_proto_groups() -> Vec<ProtoGroup> {
    let make = |proto: &str, pairs: &[(&str, &str)]| ProtoGroup {
        proto: proto.to_string(),
        counters: pairs
            .iter()
            .map(|(k, v)| ProtoCounter { name: k.to_string(), value: v.to_string() })
            .collect(),
    };
    vec![
        make("Ip", &[
            ("Forwarding", "2"), ("DefaultTTL", "64"), ("InOctets", "584021338"),
            ("InUcastPkts", "4821309"), ("InDiscards", "0"), ("OutOctets", "112045920"),
            ("OutUcastPkts", "3981204"), ("OutDiscards", "0"),
        ]),
        make("Tcp", &[
            ("ActiveOpens", "18234"), ("PassiveOpens", "9821"), ("AttemptFails", "12"),
            ("EstabResets", "5"), ("CurrEstab", "23"), ("InSegs", "2840192"),
            ("OutSegs", "2731044"), ("RetransSegs", "312"), ("InErrs", "0"),
        ]),
        make("Udp", &[
            ("InDatagrams", "984220"), ("NoPorts", "18"), ("InErrors", "0"),
            ("OutDatagrams", "921043"), ("RcvbufErrors", "0"), ("SndbufErrors", "0"),
        ]),
        make("Icmp", &[
            ("InMsgs", "4820"), ("InErrors", "0"), ("InDestUnreachs", "412"),
            ("OutMsgs", "3910"), ("OutDestUnreachs", "88"), ("OutEchoreps", "12"),
        ]),
    ]
}

fn fallback_connections() -> Vec<Connection> {
    vec![
        Connection { proto: "TCP".into(), local: "0.0.0.0:80".into(), remote: "0.0.0.0:0".into(), state: "LISTEN".into(), inode: "18234".into() },
        Connection { proto: "TCP".into(), local: "0.0.0.0:8080".into(), remote: "0.0.0.0:0".into(), state: "LISTEN".into(), inode: "18251".into() },
        Connection { proto: "TCP".into(), local: "192.168.1.1:8080".into(), remote: "192.168.1.23:52314".into(), state: "ESTABLISHED".into(), inode: "20486".into() },
        Connection { proto: "TCP".into(), local: "223.104.8.12:51204".into(), remote: "183.60.83.19:443".into(), state: "ESTABLISHED".into(), inode: "20501".into() },
        Connection { proto: "UDP".into(), local: "0.0.0.0:53".into(), remote: "0.0.0.0:0".into(), state: "UDP".into(), inode: "15320".into() },
        Connection { proto: "UDP".into(), local: "192.168.1.1:123".into(), remote: "0.0.0.0:0".into(), state: "UDP".into(), inode: "15344".into() },
    ]
}

// 从 /proc/net/route 读取默认路由所在的网卡，作为 WAN 口判断依据
fn default_route_iface() -> Option<String> {
    let content = read_file("/proc/net/route")?;
    for line in content.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 8 {
            continue;
        }
        if fields[1] == "00000000" && fields[7] == "00000000" {
            return Some(fields[0].to_string());
        }
    }
    None
}

fn is_private_ipv4(ip: &str) -> bool {
    if ip.starts_with("192.168.") || ip.starts_with("10.") {
        return true;
    }
    if let Some(rest) = ip.strip_prefix("172.") {
        if let Some(second) = rest.split('.').next().and_then(|v| v.parse::<u8>().ok()) {
            return (16..=31).contains(&second);
        }
    }
    false
}

// 角色判定：默认路由网卡为 WAN，内网地址为 LAN，容器/隧道网卡为虚拟，其余未分配
fn interface_role(name: &str, wan: Option<&str>, ip: Option<&str>) -> &'static str {
    if Some(name) == wan {
        return "WAN";
    }
    let virtual_prefixes = [
        "docker", "br-", "veth", "virbr", "tun", "tap", "wg", "et0", "nlmon",
    ];
    if virtual_prefixes.iter().any(|p| name.starts_with(p)) {
        return "虚拟";
    }
    match ip {
        Some(addr) if addr != "-" && is_private_ipv4(addr) => "LAN",
        Some(addr) if addr != "-" => "WAN",
        _ => "未分配",
    }
}

// 协商速率：/sys/class/net/<网卡>/speed（虚拟网卡通常读不到）
fn link_speed(name: &str) -> String {
    let speed = read_file(&format!("/sys/class/net/{}/speed", name))
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(-1);
    if speed <= 0 {
        return "--".to_string();
    }
    let duplex = read_file(&format!("/sys/class/net/{}/duplex", name))
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    match duplex.as_str() {
        "full" => format!("{}M 全双工", speed),
        "half" => format!("{}M 半双工", speed),
        _ => format!("{}M", speed),
    }
}

// 连接状态：/sys/class/net/<网卡>/operstate
fn link_state(name: &str) -> String {
    match read_file(&format!("/sys/class/net/{}/operstate", name))
        .map(|s| s.trim().to_string())
        .as_deref()
    {
        Some("up") => "正常".to_string(),
        Some("down") => "未连接".to_string(),
        Some("unknown") => "正常".to_string(),
        Some(other) if !other.is_empty() => other.to_string(),
        _ => "未知".to_string(),
    }
}

fn interface_addresses() -> HashMap<String, String> {
    let mut result = HashMap::new();
    let Some(out) = run_output("ip", &["-j", "addr"]) else {
        return result;
    };
    let Ok(value) = serde_json::from_str::<Value>(&out) else {
        return result;
    };
    let Some(items) = value.as_array() else {
        return result;
    };
    for item in items {
        let name = item["ifname"].as_str().unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let ip = item["addr_info"]
            .as_array()
            .and_then(|list| list.first())
            .and_then(|entry| entry["local"].as_str())
            .unwrap_or("-")
            .to_string();
        result.insert(name, ip);
    }
    result
}

fn read_arp_table() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(content) = read_file("/proc/net/arp") else {
        return out;
    };
    for line in content.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 6 {
            continue;
        }
        if fields[2] != "0x2" {
            continue;
        }
        let mac = fields[3].to_string();
        if mac.is_empty() || mac == "00:00:00:00:00:00" {
            continue;
        }
        out.push((fields[0].to_string(), mac));
    }
    out.sort();
    out
}

fn count_clients() -> u32 {
    read_arp_table().len() as u32
}

fn parse_leases() -> Vec<Client> {
    read_arp_table()
        .into_iter()
        .map(|(ip, mac)| {
            let tail = ip.rsplit('.').next().unwrap_or("0").to_string();
            Client {
                name: format!("设备-{}", tail),
                ip,
                mac,
                down_mbps: 0.0,
                up_mbps: 0.0,
            }
        })
        .collect()
}

fn clock_label(minutes_ago: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 60;
    let local = now + 480;
    let target = local.saturating_sub(minutes_ago);
    format!("{:02}:{:02}", (target / 60) % 24, target % 60)
}

fn load_config(path: &PathBuf) -> NetworkConfig {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<NetworkConfig>(&s).ok())
        .unwrap_or_default()
}

fn save_config(path: &PathBuf, config: &NetworkConfig) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path.with_extension("json.tmp"), content)?;
    std::fs::rename(path.with_extension("json.tmp"), path)
}

fn load_ipv6_config(path: &PathBuf) -> Ipv6Config {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Ipv6Config>(&s).ok())
        .unwrap_or_default()
}

fn save_ipv6_config(path: &PathBuf, config: &Ipv6Config) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path.with_extension("json.tmp"), content)?;
    std::fs::rename(path.with_extension("json.tmp"), path)
}

// 读取内核 IPv6 禁用状态：1 表示禁用，0 表示启用。
fn kernel_ipv6_disabled() -> bool {
    read_file("/proc/sys/net/ipv6/conf/all/disable_ipv6")
        .and_then(|s| s.trim().parse::<u8>().ok())
        .map(|v| v == 1)
        .unwrap_or(false)
}

// 读取 br-lan / 首个网卡的全局 IPv6 地址，失败时回退到演示值。
fn read_ipv6_addr() -> String {
    if let Some(out) = run_output("ip", &["-j", "-6", "addr"]) {
        if let Ok(items) = serde_json::from_str::<Value>(&out) {
            if let Some(arr) = items.as_array() {
                for item in arr {
                    let name = item["ifname"].as_str().unwrap_or("");
                    if name == "lo" {
                        continue;
                    }
                    if let Some(addrs) = item["addr_info"].as_array() {
                        for addr in addrs {
                            if addr["scope"].as_str() == Some("global") {
                                if let Some(local) = addr["local"].as_str() {
                                    return local.to_string();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    "2409:8a55:1::1".into()
}

// 读取 WAN 侧 IPv6 前缀，失败时回退到演示值。
fn read_ipv6_prefix() -> String {
    if let Some(out) = run_output("ip", &["-j", "-6", "route"]) {
        if let Ok(items) = serde_json::from_str::<Value>(&out) {
            if let Some(arr) = items.as_array() {
                if let Some(dst) = arr.first().and_then(|v| v["dst"].as_str()) {
                    return dst.to_string();
                }
            }
        }
    }
    "2409:8a55::/56".into()
}

// 通过 sysctl 应用 IPv6 开关；返回是否成功，以及每个键的执行结果。
fn apply_ipv6_sysctl(enable: bool) -> (bool, Vec<(&'static str, bool)>) {
    let value = if enable { "0" } else { "1" };
    let keys = [
        "net.ipv6.conf.all.disable_ipv6",
        "net.ipv6.conf.default.disable_ipv6",
        "net.ipv6.conf.lo.disable_ipv6",
    ];
    let mut results = Vec::new();
    let mut ok = true;
    for key in keys {
        let arg = format!("{}={}", key, value);
        let succeeded = Command::new("sysctl")
            .args(["-w", arg.as_str()])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !succeeded {
            ok = false;
        }
        results.push((key, succeeded));
    }
    (ok, results)
}

// 通用 JSON 配置读写
fn load_json_config<T: serde::de::DeserializeOwned + Default>(path: &PathBuf) -> T {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<T>(&s).ok())
        .unwrap_or_default()
}

fn save_json_config<T: Serialize>(path: &PathBuf, config: &T) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path.with_extension("json.tmp"), content)?;
    std::fs::rename(path.with_extension("json.tmp"), path)
}

// 定时重启写入的 cron 文件；daily/weekly 用 cron，once/delay 用 shutdown -r。
const REBOOT_CRON_PATH: &str = "/etc/cron.d/debian-router-reboot";

fn parse_hhmm(s: &str) -> Option<(u32, u32)> {
    let mut parts = s.split(':');
    let hour: u32 = parts.next()?.parse().ok()?;
    let minute: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || hour > 23 || minute > 59 {
        return None;
    }
    Some((hour, minute))
}

fn read_uptime() -> String {
    let secs = read_file("/proc/uptime")
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
        .unwrap_or(0.0) as u64;
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let minutes = (secs % 3600) / 60;
    if days > 0 {
        format!("{} 天 {} 小时", days, hours)
    } else {
        format!("{} 小时 {} 分", hours, minutes)
    }
}

fn weekday_label(weekday: &str) -> String {
    let names = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
    weekday
        .parse::<usize>()
        .ok()
        .and_then(|i| names.get(i).map(|s| s.to_string()))
        .unwrap_or_else(|| "周日".into())
}

fn next_reboot_label(config: &RebootConfig) -> String {
    if !config.enabled {
        return "未设置".into();
    }
    match config.mode.as_str() {
        "daily" => format!("每天 {}", config.time),
        "weekly" => format!("每周{} {}", weekday_label(&config.weekday), config.time),
        "once" => format!("今天 {}", config.time),
        "delay" => format!("{} 分钟后", config.delay),
        _ => "未设置".into(),
    }
}

fn remove_reboot_cron() -> bool {
    let path = std::path::Path::new(REBOOT_CRON_PATH);
    if path.exists() {
        std::fs::remove_file(path).is_ok()
    } else {
        true
    }
}

fn apply_reboot_cron(config: &RebootConfig) -> bool {
    let schedule = if config.enabled {
        let (hour, minute) = match parse_hhmm(&config.time) {
            Some(value) => value,
            None => return false,
        };
        match config.mode.as_str() {
            "daily" => Some(format!("{} {} * * *", minute, hour)),
            "weekly" => {
                let weekday = match config.weekday.parse::<u32>() {
                    Ok(value) if value <= 7 => value,
                    _ => return false,
                };
                Some(format!("{} {} * * {}", minute, hour, weekday))
            }
            _ => None,
        }
    } else {
        None
    };

    match schedule {
        Some(expr) => {
            let content = format!("{} root /sbin/reboot\n", expr);
            std::fs::write(REBOOT_CRON_PATH, content).is_ok()
        }
        None => remove_reboot_cron(),
    }
}

fn schedule_shutdown(config: &RebootConfig) -> Option<String> {
    if !config.enabled {
        return None;
    }
    let when = match config.mode.as_str() {
        "once" => {
            let (hour, minute) = parse_hhmm(&config.time)?;
            format!("{:02}:{:02}", hour, minute)
        }
        "delay" => format!("+{}", config.delay.max(1)),
        _ => return None,
    };
    match Command::new("shutdown").args(["-r", &when]).spawn() {
        Ok(_) => Some(when),
        Err(_) => None,
    }
}

fn run_reboot_action(action: &str) -> std::io::Result<()> {
    match action {
        "service" => {
            Command::new("systemctl").args(["restart", "debian-router"]).spawn()?;
        }
        "soft" => {
            Command::new("systemctl").args(["reboot"]).spawn()?;
        }
        "hard" => {
            Command::new("reboot").arg("-f").spawn()?;
        }
        "poweroff" => {
            Command::new("systemctl").args(["poweroff"]).spawn()?;
        }
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "未知重启方式",
            ))
        }
    }
    Ok(())
}

// ---------- 出口公网 IP ----------
// 后台任务每 5 分钟刷新一次，接口只读缓存，避免请求时阻塞
fn public_ip_cache() -> &'static Mutex<Option<String>> {
    static CACHE: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn current_public_ip() -> String {
    public_ip_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| "-".to_string())
}

// 用明文 HTTP 查询出口 IP，不依赖 curl / 外部库
async fn http_get_plain(host: &str, path: &str) -> Option<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream =
        tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect((host, 80)))
            .await
            .ok()?
            .ok()?;
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: debian-router\r\nConnection: close\r\n\r\n",
        path, host
    );
    tokio::time::timeout(Duration::from_secs(3), stream.write_all(request.as_bytes()))
        .await
        .ok()?
        .ok()?;
    let mut buf = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(4), stream.read_to_end(&mut buf)).await;
    let text = String::from_utf8_lossy(&buf).to_string();
    let body = text.split("\r\n\r\n").nth(1)?;
    body.lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .map(|l| l.to_string())
}

async fn fetch_public_ip() -> Option<String> {
    for host in ["ip.3322.net", "ipv4.icanhazip.com"] {
        if let Some(text) = http_get_plain(host, "/").await {
            let ip = text.trim().to_string();
            if ip.parse::<std::net::Ipv4Addr>().is_ok() && !ip.starts_with("100.64.") {
                return Some(ip);
            }
        }
    }
    None
}

async fn refresh_public_ip_loop() {
    loop {
        let ip = fetch_public_ip().await;
        if let Some(value) = ip {
            let mut guard = public_ip_cache().lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(value);
        }
        sleep(Duration::from_secs(300)).await;
    }
}

// 持久化 IPv6 开关到 /etc/sysctl.d/99-ipv6.conf；需要写权限，失败时仅保留内存配置。
fn persist_ipv6_switch(enable: bool) -> bool {
    let path = PathBuf::from("/etc/sysctl.d/99-ipv6.conf");
    let result = if enable {
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    } else {
        std::fs::write(
            &path,
            "net.ipv6.conf.all.disable_ipv6 = 1\nnet.ipv6.conf.default.disable_ipv6 = 1\nnet.ipv6.conf.lo.disable_ipv6 = 1\n",
        )
    };
    result.is_ok()
}

// 运行时长：读 /proc/uptime，输出中文
fn read_uptime_human() -> String {
    let secs = read_file("/proc/uptime")
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
        .unwrap_or(0.0) as u64;
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let minutes = (secs % 3600) / 60;
    if days > 0 {
        format!("{} 天 {} 小时 {} 分钟", days, hours, minutes)
    } else if hours > 0 {
        format!("{} 小时 {} 分钟", hours, minutes)
    } else {
        format!("{} 分钟", minutes)
    }
}

async fn api_status(State(_state): State<AppState>) -> Json<Status> {
    let hostname = run_output("hostname", &[]).unwrap_or_else(|| "debian-router".into());
    let uptime = read_uptime_human();
    let lan_ip = run_output("hostname", &["-I"])
        .and_then(|s| s.split_whitespace().next().map(|v| v.to_string()))
        .unwrap_or_else(|| "192.168.10.1".into());

    Json(Status {
        hostname,
        uptime,
        cpu: cpu_usage().await,
        memory: memory_usage(),
        clients: count_clients(),
        wan_ip: current_public_ip(),
        lan_ip,
        cores: cpu_cores(),
        load1: load1(),
        source: "system".into(),
    })
}

async fn api_interfaces(State(_state): State<AppState>) -> Json<Vec<Interface>> {
    let fallback: Vec<Interface> = Vec::new();

    let Some(out) = run_output("ip", &["-j", "addr"]) else {
        return Json(fallback);
    };
    let Ok(value) = serde_json::from_str::<Value>(&out) else {
        return Json(fallback);
    };
    let Some(items) = value.as_array() else {
        return Json(fallback);
    };

    let counters = read_net_dev();
    let wan_iface = default_route_iface();
    let mut result = Vec::new();
    for item in items {
        let name = item["ifname"].as_str().unwrap_or("").to_string();
        if name.is_empty() || name == "lo" {
            continue;
        }
        let ip = item["addr_info"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|v| v["local"].as_str())
            .unwrap_or("-")
            .to_string();
        let role = interface_role(&name, wan_iface.as_deref(), Some(ip.as_str()));
        let (rx, tx) = counters.get(&name).copied().unwrap_or((0, 0));
        let status = if role == "虚拟" {
            "虚拟".to_string()
        } else {
            link_state(&name)
        };
        result.push(Interface {
            name: name.clone(),
            role: role.into(),
            ip,
            speed: link_speed(&name),
            rx: human_bytes(rx),
            tx: human_bytes(tx),
            status,
        });
    }

    if result.is_empty() {
        Json(fallback)
    } else {
        Json(result)
    }
}

async fn api_clients(State(_state): State<AppState>) -> Json<Vec<Client>> {
    Json(parse_leases())
}

async fn api_traffic(State(state): State<AppState>) -> Json<Vec<TrafficPoint>> {
    let current = read_net_dev();
    let (down, up) = {
        let mut guard = state.net.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed = guard.at.elapsed().as_secs_f64().max(0.2);
        let mut rx_delta = 0u64;
        let mut tx_delta = 0u64;
        for (name, (rx, tx)) in &current {
            if name == "lo" {
                continue;
            }
            if let Some((prev_rx, prev_tx)) = guard.last.get(name) {
                rx_delta += rx.saturating_sub(*prev_rx);
                tx_delta += tx.saturating_sub(*prev_tx);
            }
        }
        guard.last = current;
        guard.at = Instant::now();
        (
            rx_delta as f64 * 8.0 / elapsed / 1_000_000.0,
            tx_delta as f64 * 8.0 / elapsed / 1_000_000.0,
        )
    };

    // 真实采样：每次调用记一点，保留最近 60 点（前端每 2~3 秒拉一次）
    let mut history = state
        .history
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    history.push_back(TrafficPoint {
        time: clock_label(0),
        down,
        up,
    });
    while history.len() > 60 {
        history.pop_front();
    }
    Json(history.iter().cloned().collect())
}

async fn api_get_connections(State(_state): State<AppState>) -> Json<ConnectionStatus> {
    let mut items = Vec::new();
    for (path, proto) in [
        ("/proc/net/tcp", "TCP"),
        ("/proc/net/tcp6", "TCP"),
        ("/proc/net/udp", "UDP"),
        ("/proc/net/udp6", "UDP"),
    ] {
        items.extend(parse_proc_connections(path, proto));
    }
    if items.is_empty() {
        items = fallback_connections();
    }
    let total = items.len() as u32;
    let tcp = items.iter().filter(|item| item.proto == "TCP").count() as u32;
    let udp = items.iter().filter(|item| item.proto == "UDP").count() as u32;
    let listen = items.iter().filter(|item| item.state == "LISTEN").count() as u32;
    let established = items.iter().filter(|item| item.state == "ESTABLISHED").count() as u32;
    Json(ConnectionStatus {
        total,
        tcp,
        udp,
        listen,
        established,
        items,
        source: "system".into(),
    })
}

async fn api_get_flow(State(state): State<AppState>) -> Json<FlowStatus> {
    let current = read_net_dev();
    let addresses = interface_addresses();
    let wan_iface = default_route_iface();
    let mut stats: HashMap<String, (u64, u64, f64, f64)> = HashMap::new();
    let (mut wan_rx, mut wan_tx, mut lan_rx, mut lan_tx) = (0.0, 0.0, 0.0, 0.0);
    let mut wan_rx_bytes = 0u64;
    let mut wan_tx_bytes = 0u64;
    let mut lan_rx_bytes = 0u64;
    let mut lan_tx_bytes = 0u64;

    {
        let mut guard = state.flow.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed = guard.at.elapsed().as_secs_f64().max(0.2);
        for (name, (rx, tx)) in &current {
            let (delta_rx, delta_tx) = match guard.last.get(name) {
                Some((prev_rx, prev_tx)) => (
                    rx.saturating_sub(*prev_rx),
                    tx.saturating_sub(*prev_tx),
                ),
                None => (0, 0),
            };
            let rate_rx = delta_rx as f64 * 8.0 / elapsed / 1_000_000.0;
            let rate_tx = delta_tx as f64 * 8.0 / elapsed / 1_000_000.0;
            stats.insert(name.clone(), (delta_rx, delta_tx, rate_rx, rate_tx));
            let role = interface_role(
                name,
                wan_iface.as_deref(),
                addresses.get(name).map(|s| s.as_str()),
            );
            match role {
                "WAN" => {
                    wan_rx += rate_rx;
                    wan_tx += rate_tx;
                    wan_rx_bytes += *rx;
                    wan_tx_bytes += *tx;
                    // 单网卡旁路由：这张口同时承载内网，内网统计镜像同一份流量
                    if addresses
                        .get(name)
                        .map(|ip| is_private_ipv4(ip))
                        .unwrap_or(false)
                    {
                        lan_rx += rate_rx;
                        lan_tx += rate_tx;
                        lan_rx_bytes += *rx;
                        lan_tx_bytes += *tx;
                    }
                }
                "LAN" => {
                    lan_rx += rate_rx;
                    lan_tx += rate_tx;
                    lan_rx_bytes += *rx;
                    lan_tx_bytes += *tx;
                }
                _ => {}
            }
        }
        guard.last = current.clone();
        guard.at = Instant::now();
    }

    let (wan_total_rx, wan_total_tx, lan_total_rx, lan_total_tx) = (
        human_bytes(wan_rx_bytes),
        human_bytes(wan_tx_bytes),
        human_bytes(lan_rx_bytes),
        human_bytes(lan_tx_bytes),
    );

    let mut result = Vec::new();
    for (name, (rx, tx)) in &current {
        if name == "lo" {
            continue;
        }
        let (_, _, rate_rx, rate_tx) = stats.get(name).copied().unwrap_or((0, 0, 0.0, 0.0));
        let ip = addresses.get(name).cloned().unwrap_or_else(|| "-".into());
        result.push(FlowItem {
            name: name.clone(),
            role: interface_role(name, wan_iface.as_deref(), Some(ip.as_str())).to_string(),
            ip,
            rx_total: human_bytes(*rx),
            tx_total: human_bytes(*tx),
            rx_mbps: rate_rx,
            tx_mbps: rate_tx,
        });
    }

    Json(FlowStatus {
        wan_rx,
        wan_tx,
        lan_rx,
        lan_tx,
        wan_total_rx,
        wan_total_tx,
        lan_total_rx,
        lan_total_tx,
        items: result,
        source: "system".into(),
    })
}

async fn api_get_protocols(State(_state): State<AppState>) -> Json<ProtocolStatus> {
    let mut groups = parse_proc_snmp();
    let source = if groups.is_empty() {
        groups = fallback_proto_groups();
        "demo"
    } else {
        "system"
    };

    let ip_forwarding = snmp_value(&groups, "Ip", "Forwarding") == 1;
    let tcp_curr_estab = snmp_value(&groups, "Tcp", "CurrEstab") as u32;
    let tcp_active_opens = snmp_value(&groups, "Tcp", "ActiveOpens") as u32;
    let tcp_passive_opens = snmp_value(&groups, "Tcp", "PassiveOpens") as u32;
    let udp_in = snmp_value(&groups, "Udp", "InDatagrams");
    let udp_out = snmp_value(&groups, "Udp", "OutDatagrams");
    let icmp_in = snmp_value(&groups, "Icmp", "InMsgs");
    let icmp_out = snmp_value(&groups, "Icmp", "OutMsgs");

    // 协议分布：复用连接表统计 TCP / UDP 占比
    let mut items = Vec::new();
    for (path, proto) in [
        ("/proc/net/tcp", "TCP"),
        ("/proc/net/tcp6", "TCP"),
        ("/proc/net/udp", "UDP"),
        ("/proc/net/udp6", "UDP"),
    ] {
        items.extend(parse_proc_connections(path, proto));
    }
    if items.is_empty() {
        items = fallback_connections();
    }
    let tcp_count = items.iter().filter(|c| c.proto == "TCP").count() as u32;
    let udp_count = items.iter().filter(|c| c.proto == "UDP").count() as u32;
    let total = tcp_count + udp_count;
    let pct = |n: u32| if total == 0 { 0.0 } else { (n as f64 / total as f64 * 100.0).round() / 100.0 };
    let distribution = vec![
        ProtoDist { proto: "TCP".into(), count: tcp_count, percent: pct(tcp_count) },
        ProtoDist { proto: "UDP".into(), count: udp_count, percent: pct(udp_count) },
    ];

    Json(ProtocolStatus {
        ip_forwarding,
        tcp_curr_estab,
        tcp_active_opens,
        tcp_passive_opens,
        udp_in,
        udp_out,
        icmp_in,
        icmp_out,
        groups,
        distribution,
        source: source.into(),
    })
}

async fn api_get_connection_summary(State(_state): State<AppState>) -> Json<ConnectionSummary> {
    let mut items = Vec::new();
    for (path, proto) in [
        ("/proc/net/tcp", "TCP"),
        ("/proc/net/tcp6", "TCP"),
        ("/proc/net/udp", "UDP"),
        ("/proc/net/udp6", "UDP"),
    ] {
        items.extend(parse_proc_connections(path, proto));
    }
    let source = if items.is_empty() {
        items = fallback_connections();
        "demo"
    } else {
        "system"
    };

    let tcp_total = items.iter().filter(|c| c.proto == "TCP").count() as u32;
    let udp_total = items.iter().filter(|c| c.proto == "UDP").count() as u32;
    let total = items.len() as u32;

    // 按状态聚合 TCP 连接
    let order = [
        "ESTABLISHED", "LISTEN", "TIME_WAIT", "CLOSE_WAIT", "SYN_SENT",
        "SYN_RECV", "FIN_WAIT1", "FIN_WAIT2", "LAST_ACK", "CLOSING", "CLOSE",
    ];
    let mut states: Vec<StateCount> = Vec::new();
    for name in order {
        let count = items.iter().filter(|c| c.proto == "TCP" && c.state == name).count() as u32;
        if count > 0 {
            states.push(StateCount {
                state: name.to_string(),
                count,
                note: tcp_state_note(name).to_string(),
            });
        }
    }
    // 未知状态归拢
    let known: u32 = states.iter().map(|s| s.count).sum();
    if tcp_total > known {
        states.push(StateCount {
            state: "UNKNOWN".into(),
            count: tcp_total - known,
            note: "其他状态".into(),
        });
    }

    // 监听端口（TCP LISTEN + UDP），去重
    let mut listen_ports: Vec<ListenPort> = Vec::new();
    for c in &items {
        if c.state == "LISTEN" || c.proto == "UDP" {
            let port = c.local.rsplit(':').next().unwrap_or("0").to_string();
            if port == "0" {
                continue;
            }
            if listen_ports.iter().any(|p| p.proto == c.proto && p.port == port) {
                continue;
            }
            listen_ports.push(ListenPort {
                proto: c.proto.clone(),
                addr: c.local.clone(),
                port,
            });
        }
    }
    listen_ports.sort_by(|a, b| {
        a.proto.cmp(&b.proto)
            .then_with(|| a.port.parse::<u16>().unwrap_or(0).cmp(&b.port.parse::<u16>().unwrap_or(0)))
    });

    let (conntrack_count, conntrack_max) = read_conntrack();
    let conntrack_usage = if conntrack_max == 0 {
        0.0
    } else {
        (conntrack_count as f64 / conntrack_max as f64 * 10000.0).round() / 100.0
    };

    Json(ConnectionSummary {
        total,
        tcp_total,
        udp_total,
        states,
        listen_ports,
        conntrack_count,
        conntrack_max,
        conntrack_usage,
        source: source.into(),
    })
}

async fn api_get_config(State(state): State<AppState>) -> Json<NetworkConfig> {
    Json(load_config(&state.config_path))
}

async fn api_save_config(
    State(state): State<AppState>,
    Json(config): Json<NetworkConfig>,
) -> Json<Value> {
    match save_config(&state.config_path, &config) {
        Ok(()) => Json(json!({ "ok": true, "message": "配置已保存" })),
        Err(err) => Json(json!({ "ok": false, "message": err.to_string() })),
    }
}

async fn api_toggle_wan() -> Json<Value> {
    Json(json!({ "ok": true, "message": "WAN 接口状态已切换（演示）" }))
}

async fn api_get_ipv6(State(state): State<AppState>) -> Json<Ipv6Status> {
    let config = load_ipv6_config(&state.ipv6_config_path);
    let kernel_disabled = kernel_ipv6_disabled();
    Json(Ipv6Status {
        enabled: config.enabled && !kernel_disabled,
        kernel_disabled,
        wan_prefix: read_ipv6_prefix(),
        lan_addr: read_ipv6_addr(),
        clients: 12,
        config,
        source: "system".into(),
    })
}

async fn api_save_ipv6(
    State(state): State<AppState>,
    Json(config): Json<Ipv6Config>,
) -> Json<Value> {
    // 持久化配置文件
    let saved = save_ipv6_config(&state.ipv6_config_path, &config).is_ok();

    // 应用内核开关：优先执行 sysctl，尝试写入持久化文件
    let (sysctl_ok, results) = apply_ipv6_sysctl(config.enabled);
    let persisted = persist_ipv6_switch(config.enabled);

    let details: Vec<Value> = results
        .into_iter()
        .map(|(key, ok)| json!({ "key": key, "ok": ok }))
        .collect();

    let enabled_text = if config.enabled { "开启" } else { "关闭" };
    let message = if sysctl_ok {
        format!("IPv6 已{}并生效", enabled_text)
    } else {
        "配置已保存，但 sysctl 执行失败（需要 root 权限）".to_string()
    };

    Json(json!({
        "ok": saved,
        "message": message,
        "sysctl_applied": sysctl_ok,
        "persisted": persisted,
        "details": details
    }))
}

async fn api_get_ddns(State(state): State<AppState>) -> Json<DdnsStatus> {
    let config = load_json_config::<DdnsConfig>(&state.ddns_config_path);
    Json(DdnsStatus {
        public_ip: current_public_ip(),
        enabled: config.enabled,
        config,
        source: "system".into(),
    })
}

async fn api_save_ddns(
    State(state): State<AppState>,
    Json(config): Json<DdnsConfig>,
) -> Json<Value> {
    let saved = save_json_config(&state.ddns_config_path, &config).is_ok();
    Json(json!({
        "ok": saved,
        "message": if saved { "DDNS 配置已保存" } else { "DDNS 配置保存失败" }
    }))
}

async fn api_get_tunnel(State(state): State<AppState>) -> Json<TunnelConfig> {
    Json(load_json_config::<TunnelConfig>(&state.tunnel_config_path))
}

async fn api_save_tunnel(
    State(state): State<AppState>,
    Json(config): Json<TunnelConfig>,
) -> Json<Value> {
    let saved = save_json_config(&state.tunnel_config_path, &config).is_ok();
    Json(json!({
        "ok": saved,
        "message": if saved { "穿透配置已保存" } else { "穿透配置保存失败" }
    }))
}

async fn api_get_reboot(State(state): State<AppState>) -> Json<RebootStatus> {
    let config = load_json_config::<RebootConfig>(&state.reboot_config_path);
    Json(RebootStatus {
        uptime: read_uptime(),
        last_boot: run_output("uptime", &["-s"]).unwrap_or_else(|| "未知".into()),
        next_run: next_reboot_label(&config),
        today_count: 0,
        config,
        source: "system".into(),
    })
}

async fn api_post_reboot(
    State(state): State<AppState>,
    Json(req): Json<RebootRequest>,
) -> Json<Value> {
    let path = &state.reboot_config_path;
    match req.action.as_str() {
        "save" => {
            let config = req.config.unwrap_or_default();
            let saved = save_json_config(path, &config).is_ok();
            let cron_applied = apply_reboot_cron(&config);
            let shutdown_at = schedule_shutdown(&config);
            let message = if !saved {
                "定时计划保存失败".to_string()
            } else if !config.enabled {
                "定时重启已关闭".to_string()
            } else if let Some(at) = shutdown_at {
                format!("定时重启已设置为 {}", at)
            } else if cron_applied {
                "定时计划已保存并写入 cron".to_string()
            } else {
                "配置已保存，但写入 cron 失败（需要 root 权限）".to_string()
            };
            Json(json!({
                "ok": saved,
                "message": message,
                "cron_applied": cron_applied
            }))
        }
        "cancel" => {
            let mut config = load_json_config::<RebootConfig>(path);
            config.enabled = false;
            let saved = save_json_config(path, &config).is_ok();
            let removed = remove_reboot_cron();
            let _ = Command::new("shutdown").arg("-c").spawn();
            Json(json!({
                "ok": saved,
                "message": if saved { "定时重启已取消" } else { "取消失败" },
                "cron_removed": removed
            }))
        }
        "service" | "soft" | "hard" | "poweroff" => {
            if !req.confirm {
                return Json(json!({ "ok": false, "message": "需要二次确认才能执行" }));
            }
            match run_reboot_action(&req.action) {
                Ok(()) => Json(json!({ "ok": true, "message": "指令已下发" })),
                Err(err) => Json(json!({ "ok": false, "message": format!("执行失败：{}", err) })),
            }
        }
        _ => Json(json!({ "ok": false, "message": "未知操作" })),
    }
}

#[tokio::main]
async fn main() {
    let config_path = std::env::var("CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("config.json"));
    let ipv6_config_path = std::env::var("IPV6_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("ipv6.json"));
    let ddns_config_path = std::env::var("DDNS_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("ddns.json"));
    let tunnel_config_path = std::env::var("TUNNEL_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("tunnel.json"));
    let reboot_config_path = std::env::var("REBOOT_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("reboot.json"));
    let bind_addr = std::env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8080".into());
    let addr: SocketAddr = bind_addr
        .parse()
        .expect("BIND_ADDR 必须是合法的 IP:端口，例如 127.0.0.1:8080");

    let state = AppState {
        net: Arc::new(Mutex::new(NetState {
            last: read_net_dev(),
            at: Instant::now(),
        })),
        flow: Arc::new(Mutex::new(FlowState {
            last: read_net_dev(),
            at: Instant::now(),
        })),
        history: Arc::new(Mutex::new(VecDeque::new())),
        config_path,
        ipv6_config_path,
        ddns_config_path,
        tunnel_config_path,
        reboot_config_path,
    };

    let app = Router::new()
        .route("/api/status", get(api_status))
        .route("/api/system", get(api_system))
        .route("/api/logs", get(api_logs))
        .route("/api/tool", get(api_tool))
        .route("/api/backup", get(api_backup))
        .route("/api/arp", get(api_arp))
        .route("/api/arp/bind", post(api_arp_bind))
        .route("/api/mihomo", get(api_mihomo_info))
        .route("/api/mihomo/import", post(api_mihomo_import))
        .route("/api/devices", get(api_devices))
        .route("/api/interfaces", get(api_interfaces))
        .route("/api/clients", get(api_clients))
        .route("/api/traffic", get(api_traffic))
        .route("/api/connections", get(api_get_connections))
        .route("/api/flow", get(api_get_flow))
        .route("/api/protocols", get(api_get_protocols))
        .route("/api/connection-summary", get(api_get_connection_summary))
        .route("/api/config", get(api_get_config).post(api_save_config))
        .route("/api/ipv6", get(api_get_ipv6).post(api_save_ipv6))
        .route("/api/ddns", get(api_get_ddns).post(api_save_ddns))
        .route("/api/tunnel", get(api_get_tunnel).post(api_save_tunnel))
        .route("/api/reboot", get(api_get_reboot).post(api_post_reboot))
        .route("/api/wan/toggle", post(api_toggle_wan))
        .fallback(static_handler)
        .layer(middleware::from_fn(require_auth))
        .with_state(state);

    tokio::spawn(refresh_public_ip_loop());
    tokio::spawn(device_traffic_loop());

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("无法绑定监听地址");
    println!("DeRouter 控制服务已启动：http://{}", addr);
    axum::serve(listener, app)
        .await
        .expect("服务运行失败");
}
