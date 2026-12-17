# DebianRouter 管理面板原型

这是一个 **Debian 底层 + Rust 控制面 + 中文 Web 管理面板** 的原型。界面布局参考高恪类路由器后台的信息架构，但所有界面、图标与文案均为原创实现，不包含任何专有素材。

## 当前能力

- **前端**：原生 HTML / CSS / JavaScript，无第三方前端依赖，可直接打开 `index.html` 预览。
- **页面**：共 37 个，覆盖 8 大类。系统状态（概览、物理接口、虚拟接口、主机监控、系统日志、连接与流量、协议统计、连接分析）、网络设置（接口设置、网卡绑定、DHCP/DNS、静态路由、IPv6 设置）、流控多线（多线策略、智能流控、应用分流、线路侦测）、安全防护（防火墙、访问控制、长PING）、无线设置（SSID 管理、射频设置）、系统管理（系统维护、管理员、定时任务、重启与定时）、VPN 服务（总览、WireGuard、EasyTier、NPS/NPC、Mihomo、OpenVPN）、内网穿透与 DDNS（穿透总览、FRP、Cloudflare Tunnel、DDNS 设置、更新记录）。
- **数据接入**：页面启动时自动请求控制服务；连接成功时顶部显示“实时数据”，否则自动保留演示数据。
- **真实指标**：CPU 取自 `/proc/stat`，内存取自 `/proc/meminfo`，网卡收发字节取自 `/proc/net/dev`，在线主机取自 dnsmasq/dhcpd 租约文件。
- **配置保存**：接口设置与 DHCP/DNS 页面的“保存配置”会写入 JSON 配置文件；离线演示模式下退回浏览器本地存储。
- **交互**：侧栏分组展开、顶部时钟、实时流量图、状态刷新、主机搜索与筛选排序、日志级别过滤与自动刷新、TCP/UDP 连接筛选与 WAN/LAN 角色筛选、协议计数器标签切换、连接状态分布与监听端口渲染、标签页切换、WAN 上网方式联动表单、静态路由/侦测目标/定时任务/重启计划增删、长PING 模拟探测、重启二次确认、开关与按钮提示。
- **部署**：提供 systemd 服务单元。

## VPN 与代理工具定位

面板中把这几种工具按用途区分，而不是笼统归为“VPN”：

| 工具 | 定位 | 典型用途 | 是否需要公网 IP |
| --- | --- | --- | --- |
| WireGuard | 高性能内核态加密 VPN | 站点互联、远程接入 | 服务端需要 |
| EasyTier | Rust 实现的去中心化异地组网 | 多设备虚拟局域网、NAT 穿透、子网代理 | 可不依赖 |
| NPS / NPC | 内网穿透与端口映射 | 远程访问 NAS、Web、RDP、SSH | 服务端需要 |
| Mihomo（Clash.Meta） | 规则代理内核 | 按域名/IP 分流、多协议节点、TUN 网关 | 不需要 |
| OpenVPN | 成熟通用 SSL VPN | 兼容性要求高的场景 | 服务端需要 |

EasyTier 本身用 Rust + Tokio 实现，和本项目的 Rust 控制面技术栈一致，后续最适合做深度集成。

## TCP / UDP 与 WAN / LAN 流量

「系统状态 / 连接与流量」页直接读取内核数据，不依赖额外工具。

### 查看 TCP / UDP 连接

```bash
# 现代首选（iproute2 自带）
ss -tunap          # TCP+UDP，数字地址，显示进程
ss -tlnp           # 仅监听中的 TCP 端口
ss -ulnp           # 仅 UDP 监听
ss -s              # 按协议汇总

# 老工具（需 net-tools）
netstat -tunap
lsof -iTCP -iUDP -nP

# 内核原始表 —— 本面板的数据来源
cat /proc/net/tcp
cat /proc/net/udp
```

`/proc/net/tcp` 里的地址是**小端十六进制**，例如 `0100007F:1F90` 表示 `127.0.0.1:8080`；状态列 `0A` 是 LISTEN、`01` 是 ESTABLISHED。面板已做转换和状态映射。

### 查看 WAN / LAN 流量

```bash
# 累计收发字节
ip -s link show eth4
cat /proc/net/dev

# 实时速率
sar -n DEV 1        # sysstat
nload eth4          # 单网卡带宽
iftop -i eth4       # 按连接/主机排行

# 路由器特有的 NAT 会话
conntrack -C
conntrack -L | head

# 抓包与长期统计
tcpdump -i eth4 -nn port 80
vnstat -i eth4 -d   # 按天统计
nft list counters
```

面板按接口名判定角色：`eth4`/`eth5`/`wan1`/`wan2`/`ppp0` 视为 WAN，`eth0`/`eth1`/`lan1`/`lan2`/`br0` 视为 LAN，其余显示「未绑定」。实际设备请按网卡规划调整 `backend/src/main.rs` 中的 `interface_role()`。

后端新增 `GET /api/connections`（连接明细与 TCP/UDP/LISTEN/ESTABLISHED 统计）和 `GET /api/flow`（按角色汇总的累计字节与实时速率）；两者各自维护采样快照，不与概览流量图互相干扰。

## 协议情况怎么看

「系统状态 / 协议统计」页展示 IP / TCP / UDP / ICMP 的内核计数器与连接协议分布。常用命令：

```bash
# 内核协议计数器（面板数据来源）
cat /proc/net/snmp       # IP / TCP / UDP / ICMP 累计计数
cat /proc/net/netstat    # TCPExt 扩展统计
nstat -az               # 人类可读的协议统计
nstat -az TcpExt         # 仅看 TCP 扩展项
netstat -s              # 按协议汇总（需 net-tools）

# 按协议汇总当前连接
ss -s                   # TCP/UDP/RAW 套接字数
ss -tan state established
ss -tlnp                # TCP 监听端口
ss -ulnp                # UDP 监听端口

# NAT / 连接跟踪（路由器核心）
conntrack -C            # 当前跟踪连接数
conntrack -L            # 列出全部跟踪连接
conntrack -L -p tcp
sysctl net.netfilter.nf_conntrack_count
```

关键计数器含义：

- **Tcp / ActiveOpens、PassiveOpens**：主动、被动建立的连接数；CurrEstab 是当前连接数；RetransSegs 是重传段，持续上涨通常意味着链路质量差。
- **Udp / InDatagrams、OutDatagrams**：收发数据报数；NoPorts 是因无监听端口被丢弃的包。
- **Icmp / InMsgs、OutMsgs**：收发 ICMP 消息；InDestUnreachs 高说明有大量不可达目标。
- **Ip / Forwarding**：是否为 1（开启 IP 转发，路由器的必要条件）。

后端 `GET /api/protocols` 解析 `/proc/net/snmp`，按协议分组返回计数器，并结合连接表给出 TCP/UDP 占比；读取失败时回退演示数据。所有计数器均为**自系统启动以来的累计值**，不是实时速率。

## 连接情况怎么看

「系统状态 / 连接分析」页聚焦连接的**状态分布与健康判断**，与「连接与流量」的逐条明细、「协议统计」的协议计数器互补。

```bash
# 按状态查看 TCP 连接
ss -tan                        # 全部 TCP 连接及状态
ss -tan state established
ss -tan state time-wait
ss -tan state close-wait
ss -tan | awk 'NR>1 {print $1}' | sort | uniq -c   # 各状态计数

# 监听端口
ss -tlnp                       # TCP 监听 + 进程
ss -ulnp                       # UDP 监听 + 进程
lsof -iTCP -sTCP:LISTEN -nP

# NAT 会话（路由器核心）
conntrack -C
sysctl net.netfilter.nf_conntrack_count
sysctl net.netfilter.nf_conntrack_max
```

TCP 状态健康判断：

- **ESTABLISHED**：正常通信中的连接，越多说明业务越活跃。
- **TIME_WAIT**：主动关闭方等待 2MSL，短时出现正常；持续大量增长说明频繁短连接，可看 `tcp_tw_reuse` / `tcp_fin_timeout`。
- **CLOSE_WAIT**：对端已关闭但本端未释放，**持续堆积通常是程序连接泄漏**，需要排查对应进程。
- **SYN_RECV**：收到 SYN 待确认，突增可能是 SYN 攻击。
- **SYN_SENT**：正在发起连接，长期不降说明对端不可达。

其它要点：`ss -tn` 按远端 IP 聚合可找出刷连接来源；conntrack 使用率接近 100% 会导致 `nf_conntrack: table full`、新连接被丢弃，需调高 `nf_conntrack_max` 或清理异常会话。

后端 `GET /api/connection-summary` 解析连接表按状态聚合、提取监听端口，并读取 `nf_conntrack_count` / `nf_conntrack_max` 计算会话使用率；读取失败时回退演示数据。

## WAN 上网方式

「网络设置 / 接口设置」页支持 7 种 WAN 模式，切换时只显示该模式需要的配置项：

| 模式 | 工作原理 | 需要的信息 | 典型场景 |
| --- | --- | --- | --- |
| PPPoE 拨号 | 账号密码拨号，运营商分配动态公网 IP | 账号、密码 | 家庭宽带，最常见 |
| DHCP 自动获取 | 作为 DHCP 客户端从上级自动获取地址 | 一般无需填写 | 光猫已拨号、上级路由 |
| 静态 IP | 手动配置固定 IP / 掩码 / 网关 / DNS | IP、掩码、网关、DNS | 企业专线、固定 IP 宽带 |
| PPTP 拨号 | 作为 PPTP VPN 客户端连接远端上网 | 服务器、账号、密码 | VPN 专线 |
| L2TP 拨号 | L2TP + IPSec 加密隧道 | 服务器、账号、密码、PSK | 安全性要求较高的专线 |
| 802.1X 认证 | 端口级身份认证，认证通过才放行 | 用户名、密码、EAP 方式 | 校园网、企业内网 |
| Web 认证 | 浏览器强制门户登录后放行 | 认证入口、可选账号密码 | 酒店、访客网络 |

选择要点：光猫已经拨号就用 DHCP；运营商给了账号密码用 PPPoE；给了固定 IP 段用静态 IP；其余三种属于专用网络环境。选错方式通常表现为一直获取不到地址或认证失败。

各模式的配置项会随 `POST /api/config` 一起保存到 `config.json`；离线演示时保存在浏览器本地。实际下发到 `systemd-networkd` / `ppp` / `wpa_supplicant` 留作后续接入。

## IPv6 开启与关闭

面板「网络设置 / IPv6 设置」页提供全局开关，并通过后端真正调用 `sysctl`。在 Debian 上原理如下：

**运行时立即关闭**（重启后失效）：
```bash
sudo sysctl -w net.ipv6.conf.all.disable_ipv6=1
sudo sysctl -w net.ipv6.conf.default.disable_ipv6=1
sudo sysctl -w net.ipv6.conf.lo.disable_ipv6=1
```

**运行时立即开启**：把上面三个值改为 `0`，再执行 `sysctl -w`；NetworkManager 管理的连接还需 `nmcli con modify "连接名" ipv6.method auto && nmcli con up "连接名"`。

**持久化**（重启后仍生效）：写入 `/etc/sysctl.d/99-ipv6.conf`，执行 `sudo sysctl --system` 加载；开启时删除该文件即可。内核级彻底禁用可在 `/etc/default/grub` 的 `GRUB_CMDLINE_LINUX_DEFAULT` 加入 `ipv6.disable=1` 后 `sudo update-grub`，但会同时关闭 IPv6 模块，一般不推荐。

面板后端 `POST /api/ipv6` 会执行上面的 `sysctl -w` 并写入/删除 `/etc/sysctl.d/99-ipv6.conf`。**执行 sysctl 需要 root 权限**，因此控制服务需以 root 运行；否则会返回 "配置已保存，但 sysctl 执行失败"，此时页面仍会更新显示，但内核状态不变。前端离线演示时，配置只保存在浏览器本地。

## 内网穿透与 DDNS

这两者解决不同问题，面板分成独立分类：

| 能力 | 解决什么 | 代表工具 | 公网 IP |
| --- | --- | --- | --- |
| 内网穿透 | 把内网服务**映射**到公网访问 | FRP、NPS/NPC、Cloudflare Tunnel、ngrok | 自建服务端需要；Cloudflare 不需要 |
| DDNS | 把**变化的公网 IP** 绑定到固定域名 | 阿里云 DNS、DNSPod、Cloudflare、花生壳、DuckDNS | 需要真实公网 IP |

**关系**：如果运营商分配的是大内网地址（100.64.x.x、10.x.x.x），公网 IP 不可直连，DDNS 无法生效，此时要用 FRP / Cloudflare Tunnel / EasyTier 这类穿透方案。如果有真实公网 IP 且只是 IP 会变，用 DDNS 即可。两者也常组合：DDNS 指向穿透服务端的公网地址。

面板页面：

- **穿透总览**：隧道列表（按工具筛选）、工具定位对照表、流量汇总。
- **FRP**：frps 服务端 / frpc 客户端配置、映射规则表、可增删规则、`frpc.toml` 配置预览。
- **Cloudflare Tunnel**：隧道接入、Ingress 路由规则、零信任策略、`cloudflared` 安装与 `config.yml` 命令。
- **DDNS 设置**：全局开关、服务商 / 域名 / 记录类型 / TTL / 更新周期、认证信息、公网 IP 检测、解析记录表，以及检测公网 IP / 阿里云 API / systemd timer 三段命令说明。
- **更新记录**：更新历史（按成功 / 未变化 / 失败筛选）、服务商对照表。

后端 `GET/POST /api/ddns` 会读取配置文件并用 `curl` 探测出口公网 IP；`GET/POST /api/tunnel` 保存 FRP / Cloudflare 配置。DDNS 的实际 API 更新脚本需按服务商单独实现，当前页面提供命令示例与配置持久化，不会自动调用第三方 API。离线演示时配置保存在浏览器本地。

## 重启方式与定时

「系统管理 / 重启与定时」页把重启按影响范围分成几类：

| 方式 | 命令 | 特点 | 适用场景 |
| --- | --- | --- | --- |
| 服务重启 | `systemctl restart debian-router` | 只重启控制服务，网络不中断 | 配置热更新、服务卡死 |
| 软重启 | `systemctl reboot` / `reboot` | 正常结束进程后重启，推荐 | 日常维护、升级后 |
| 定时重启 | `shutdown -r 03:00` | 到点自动执行软重启 | 维护窗口 |
| 硬重启 | `reboot -f` | 不落盘直接重启，可能丢数据 | 系统完全无响应时的救援 |
| 关机 | `systemctl poweroff` | 完全断电，需手动开机 | 长期停机 |
| 恢复出厂并重启 | 清空配置 + `reboot` | 回到默认配置 | 设备转交、配置错乱 |

**可以定时**，常见三种做法：

```bash
# 1) shutdown：一次性，指定时刻或相对时间
sudo shutdown -r 03:00
sudo shutdown -r +30
sudo shutdown -c          # 取消

# 2) cron：每天 / 每周，重启后仍生效
echo '0 3 * * * root /sbin/reboot'   | sudo tee /etc/cron.d/router-reboot
echo '0 3 * * 0 root /sbin/reboot'   | sudo tee /etc/cron.d/router-reboot-weekly
sudo rm -f /etc/cron.d/router-reboot   # 取消

# 3) systemd timer：更规范，可查下次执行时间
# /etc/systemd/system/router-reboot.timer 里设置 OnCalendar=*-*-* 03:00:00
sudo systemctl enable --now router-reboot.timer
systemctl list-timers | grep reboot
```

面板后端 `GET /api/reboot` 从 `/proc/uptime` 与 `uptime -s` 读取运行时长和上次启动时间；`POST /api/reboot` 支持 `save`（保存计划，daily/weekly 写 `/etc/cron.d/debian-router-reboot`，once/delay 调 `shutdown -r`）、`cancel`（删 cron 并执行 `shutdown -c`），以及 `service` / `soft` / `hard` / `poweroff` 四种立即操作。**立即操作必须带 `confirm: true`，前端会先弹二次确认框。** 这些命令均需 root 权限，控制服务以 root 运行才能生效；离线演示模式只弹提示，不会真正重启。

> 安全提示：重启/关机属于高危操作，生产环境务必放在登录认证之后，并记录操作审计日志；不要把该 API 暴露到公网。

## 目录结构

```
debian-router-ui/
├── index.html                  # 管理面板入口
├── styles.css                  # 蓝白主题样式
├── app.js                      # 页面交互、API 调用与离线回退
├── backend/
│   ├── Cargo.toml
│   ├── src/main.rs             # Axum API、系统指标采集与静态资源服务
│   ├── config.example.json     # 配置文件示例
│   ├── ipv6.example.json       # IPv6 配置示例
│   ├── ddns.example.json       # DDNS 配置示例
│   ├── tunnel.example.json     # 内网穿透配置示例
│   ├── reboot.example.json     # 重启与定时配置示例
│   └── debian-router.service
└── README.md
```

## 在 Debian 上构建

当前预览用的前端不需要编译。要运行 Rust 控制服务，先安装工具链：

```bash
sudo apt update
sudo apt install -y curl build-essential pkg-config libssl-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

然后编译并启动：

```bash
cd backend
cargo build --release
cp config.example.json config.json
cp ipv6.example.json ipv6.json
cp ddns.example.json ddns.json
cp tunnel.example.json tunnel.json
cp reboot.example.json reboot.json
STATIC_DIR=.. CONFIG_PATH=./config.json IPV6_CONFIG_PATH=./ipv6.json \
  DDNS_CONFIG_PATH=./ddns.json TUNNEL_CONFIG_PATH=./tunnel.json \
  REBOOT_CONFIG_PATH=./reboot.json \
  BIND_ADDR=127.0.0.1:8080 ./target/release/debian-router
```

浏览器打开 `http://127.0.0.1:8080`。此时页面顶部应显示 **实时数据**。

> 默认只监听本机。生产环境请放在 Nginx 后面并启用 HTTPS 与登录认证，不要直接把 8080 暴露到公网。

## 部署为系统服务

```bash
sudo mkdir -p /opt/debian-router /etc/debian-router
sudo cp -r ./* /opt/debian-router/
sudo cp /opt/debian-router/backend/config.example.json /etc/debian-router/config.json
sudo cp /opt/debian-router/backend/ipv6.example.json /etc/debian-router/ipv6.json
sudo cp /opt/debian-router/backend/ddns.example.json /etc/debian-router/ddns.json
sudo cp /opt/debian-router/backend/tunnel.example.json /etc/debian-router/tunnel.json
sudo cp /opt/debian-router/backend/reboot.example.json /etc/debian-router/reboot.json
sudo cp /opt/debian-router/backend/debian-router.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now debian-router
```

服务中已设置：

- `STATIC_DIR=/opt/debian-router`
- `CONFIG_PATH=/etc/debian-router/config.json`
- `IPV6_CONFIG_PATH=/etc/debian-router/ipv6.json`
- `DDNS_CONFIG_PATH=/etc/debian-router/ddns.json`
- `TUNNEL_CONFIG_PATH=/etc/debian-router/tunnel.json`
- `REBOOT_CONFIG_PATH=/etc/debian-router/reboot.json`
- `BIND_ADDR=127.0.0.1:8080`

## API 一览

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/api/status` | 主机名、运行时间、CPU、内存、在线终端数 |
| GET | `/api/interfaces` | `ip -j addr` 读取网卡与地址，`/proc/net/dev` 读取累计收发字节 |
| GET | `/api/clients` | 从 dnsmasq/dhcpd 租约文件读取在线主机，失败时返回演示数据 |
| GET | `/api/traffic` | 根据 `/proc/net/dev` 相邻两次采样差值计算实时上下行速率 |
| GET | `/api/connections` | 从 `/proc/net/tcp`、`tcp6`、`udp`、`udp6` 读取连接明细与统计 |
| GET | `/api/flow` | 按 WAN/LAN 角色返回累计字节与实时速率 |
| GET | `/api/protocols` | 解析 `/proc/net/snmp` 返回 IP/TCP/UDP/ICMP 计数器与 TCP/UDP 连接占比 |
| GET | `/api/connection-summary` | TCP 各状态分布、监听端口与 conntrack 会话使用率 |
| GET | `/api/config` | 读取当前网络与 DNS 配置 |
| POST | `/api/config` | 保存网络与 DNS 配置到 `CONFIG_PATH` |
| GET | `/api/ipv6` | 读取 IPv6 开关、内核状态、前缀与地址 |
| POST | `/api/ipv6` | 保存 IPv6 配置并通过 sysctl 启停、写入 sysctl.d |
| GET | `/api/ddns` | 读取 DDNS 配置并探测当前出口公网 IP |
| POST | `/api/ddns` | 保存 DDNS 配置到 `DDNS_CONFIG_PATH` |
| GET | `/api/tunnel` | 读取 FRP / Cloudflare 穿透配置 |
| POST | `/api/tunnel` | 保存穿透配置到 `TUNNEL_CONFIG_PATH` |
| GET | `/api/reboot` | 运行时长、上次启动、下次计划与重启配置 |
| POST | `/api/reboot` | `save` 保存定时计划、`cancel` 取消，或执行需 `confirm` 的立即重启 |
| POST | `/api/wan/toggle` | WAN 接口切换示例接口 |

## 后续可扩展方向

1. 将 `systemd-networkd` 或 `network-manager` 接入配置保存流程，使修改真正生效。
2. 调用 `nftables` 生成防火墙、NAT 与流控规则。
3. 对接 FRR 实现 OSPF/BGP。
4. 用 XDP/eBPF 替换数据面，Rust 继续负责控制面。
5. 增加登录、权限、操作审计与配置回滚。
6. 把多线策略、智能流控、防火墙等页面的按钮接到对应 API。
7. 接入 WireGuard / EasyTier / NPS / Mihomo 的命令行或控制接口，使 VPN 页面可真实启停与读写配置。
8. 实现 DDNS 更新脚本（阿里云 / DNSPod / Cloudflare API），由 systemd timer 定时调用并记录更新历史。
9. 接入 frpc / cloudflared 的进程管理与配置下发，使穿透隧道可真实启停。
