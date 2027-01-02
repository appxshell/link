# 自己部署中继

[English](README.md) | 简体中文

两台设备直连不通时，中继先让它们碰头，再替它们转发加密后的数据。用自己的中继，你的哪些设备在什么时候连接，就不会经过别人的服务器。需要一台小型 Linux 服务器、一个域名，以及这个文件夹里的两个文件：`compose.yaml` 和 `relay.toml`。运行的程序是上游的 [`iroh-relay`](https://github.com/n0-computer/iroh/tree/main/iroh-relay)，没有我们自己的中继代码。我们将要运行的公共中继 Link Relay 也用这两个文件。

link 不发推送通知。自己部署中继，换掉的只是连接用的中继，不影响应用自己的推送通知。

> [!NOTE]
> 这些步骤在一台 Linux 机器上走通过，当时用测试用的证书机构代替了 Let's Encrypt。中继的步骤后来在公网服务器上也走通了，证书来自 Let's Encrypt；[443 端口被占用时](#443-端口被占用时)的做法同样走通过，用的是 Caddy 的证书。

## 需要什么

- **一台 Linux 服务器**：有公网 IPv4 地址，装好 [Docker](https://docs.docker.com/engine/install/) 和它的 Compose 插件，x86-64 或 ARM64 都行。最小的配置就够：设备不多时，中继只占几 MB 内存。要留意的是流量，而且只有没能直连的部分才算。
- **一个域名**：给中继用，比如 `relay.example.com`，你要能修改它的 DNS。
- **三个对外开放的端口**：服务器自己的防火墙要放行，服务商如果另有防火墙，也要放行。

| 端口     | 用途                                                                       |
| -------- | -------------------------------------------------------------------------- |
| TCP 443  | 中继本身，也用来申请证书                                                   |
| UDP 7842 | 告诉设备它的公网地址。不开放也能连上，但会有更多流量一直走中继             |
| TCP 80   | 让设备发现当前网络要先登录才能上网，比如酒店的 Wi-Fi。不开放不影响设备连接 |

如果 443 端口已经被别的程序占用，看[下面](#443-端口被占用时)。

## 部署

1. **把域名指向服务器**：加一条 A 记录，填服务器的 IPv4 地址；服务器有 IPv6 时才加 AAAA 记录。不要套 CDN 或代理，因为要由中继自己在这个域名上应答。先做好这一步并开放端口：连续失败五次后，Let's Encrypt 会让你等一阵。

2. **下载两个文件**：在服务器上单独建一个文件夹来放。

   ```sh
   mkdir link-relay && cd link-relay
   curl -fsSLO https://raw.githubusercontent.com/appxshell/link/main/deploy/compose.yaml
   curl -fsSLO https://raw.githubusercontent.com/appxshell/link/main/deploy/relay.toml
   ```

3. **填写 `relay.toml`**：`hostname` 填你的域名，`contact` 填你的邮箱，申请证书时会一起发给 Let's Encrypt。服务器没有 IPv6 的话，再把 `http_bind_addr` 前面的 `#` 去掉。

4. **启动**：中继会马上申请证书，以后自动续期。启动它就表示你接受 [Let's Encrypt 的条款](https://letsencrypt.org/repository/)。

   ```sh
   docker compose up -d
   ```

5. **检查**：过半分钟，在另一台电脑上运行：

   ```sh
   curl https://relay.example.com/healthz
   ```

   ```json
   { "status": "ok", "version": "1.7.0", "git_hash": "unknown" }
   ```

## 使用

只需要告诉宿主：在当宿主的那个应用或程序里，找到它的中继设置，填上 `https://relay.example.com`。设备配对时会从宿主那里得知这个中继。

想单独试一下，可以用 `--relay https://relay.example.com` 启动[示例宿主](../examples/host/README.zh.md)，再配对一台在别的网络里的设备，比如用流量上网的手机。然后在服务器上查看中继的计数：

```sh
curl -s http://127.0.0.1:9090/metrics | grep -E '^relayserver_(accepts|qad_connections|bytes_sent)_total'
```

`accepts` 是连上来的设备数，`bytes_sent` 是转发的字节数。如果 `qad_connections` 一直是 0，说明 UDP 7842 在某个地方被拦住了。

**已经配对的设备**只知道旧的中继。为了不用重新配对，换之前先让宿主把新中继告诉它们：示例宿主用 `--next-relay`，自己写的程序看[换用另一个中继](../docs/reference/host.md#moving-to-another-relay)（英文）。

## 谁能用

中继默认对所有知道地址的人开放。他们读不到内容，也进不了你的设备，只会占用你的流量，而且每个连接每秒最多发 256 KiB。要调整，就改 `[limits.client.rx]`。

**为了防止有人多开连接绕过限速**，让服务器的防火墙来限制连接数，中继自己目前还做不到。`firewall.nft` 让每个地址最多同时有 64 个连接，每分钟最多新建 60 个，多出来的直接丢弃。它用的是 nftables，现在的 Linux 发行版都有，也不会动你的其他规则：

```sh
curl -fsSLO https://raw.githubusercontent.com/appxshell/link/main/deploy/firewall.nft
sudo nft -f firewall.nft
```

这样加载的规则在服务器重启后就没有了。要一直生效，如果你的服务器由 `nftables` 服务加载 `/etc/nftables.conf`，就在这个文件末尾加一行 `include "/path/to/firewall.nft"`。中继不用 443 端口时，`firewall.nft` 里的端口也要改。它挡得住少量地址反复连接；如果是来自大量地址的攻击，只能靠服务商。

如果只让自己的设备用，把宿主和每台设备的身份都列出来，写在 `[tls]` 上面：

```toml
access.allowlist = ["8a88e3dd…", "ca93ac17…"]
```

前提是应用会显示这些身份，这里的示例还不会。新设备要先加进名单，才能经中继配对。`iroh-relay` 还支持共享口令，但 link 现在没有办法把宿主那个中继的口令交给设备，所以先不要用。

## 它看得到什么，留下什么

中继看得到两台设备的 IP 地址和身份、什么时候连接、发了多少数据，看不到内容。这些它都不记录。硬盘上只有证书和申请证书的账户。日志里只有错误，连接失败也算，会记时间和原因，但不含地址和身份；这由 `compose.yaml` 里的 `RUST_LOG` 保证，不要改它。9090 端口上的统计数字是所有设备的总数，中继重启就清零，只有在服务器上才读得到。

防火墙的限制会把连接方的地址放在内存里，连接期间一直在，或者保留到最后一次新建连接后两分钟，不会写到任何地方。

如果你运行它给别人用，应用的隐私说明里要写上这些。

## 日常维护

| 要做什么          | 怎么做                                                                                                           |
| ----------------- | ---------------------------------------------------------------------------------------------------------------- |
| 修改 `relay.toml` | 改好后运行 `docker compose restart`，设备会自己重新连上                                                          |
| 更新              | 应用换用更新的 link 时，重新下载 `compose.yaml`，再运行 `docker compose up -d`。文件里写着 link 所用的 iroh 版本 |
| 查问题            | `docker compose logs`                                                                                            |
| 停用并删除        | `docker compose down`，加上 `--volumes` 会连证书一起删掉                                                         |

### 出问题时

| 看到什么                                            | 原因和做法                                                                                                                                                             |
| --------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 日志里有 `Address family not supported by protocol` | 服务器没有 IPv6。把 `relay.toml` 里 `http_bind_addr` 前面的 `#` 去掉                                                                                                   |
| 日志里有 `Address in use`                           | 80 或 443 端口被别的程序占用，看下一节                                                                                                                                 |
| 日志里有 `Address not available`                    | 服务器上没有 `http_bind_addr` 填的地址。用 `ip -4 address` 查看它有哪些                                                                                                |
| 日志里有 `Order(BadAuth(…`，`curl` 建立不了安全连接 | Let's Encrypt 用这个域名找不到中继。先查 DNS 记录，再查外面能不能访问 443 端口。中继会自己重试；一小时内失败五次后，Let's Encrypt 会拒绝申请，之后每 12 分钟才放行一次 |
| `healthz` 正常，但设备一直走中继                    | UDP 7842 没有开放，或者设备所在的网络不允许直连，有些办公网和移动网络就是这样                                                                                          |

### 443 端口被占用时

给中继换一个端口，再用服务器上别的程序申请并续期的证书，比如 Certbot 的。把 `relay.toml` 从开头到 `cert_dir` 这一段换成：

```toml
enable_quic_addr_discovery = true
metrics_bind_addr = "127.0.0.1:9090"
http_bind_addr = "[::]:8080"

[tls]
hostname = "relay.example.com"
https_bind_addr = "[::]:8443"
cert_mode = "Reloading"
manual_cert_path = "/letsencrypt/live/relay.example.com/fullchain.pem"
manual_key_path = "/letsencrypt/live/relay.example.com/privkey.pem"
```

这里写的是 Certbot 的路径。要让中继读得到，在 `compose.yaml` 旁边新建一个自己的 `compose.override.yaml`，更新时不会动到它：

```yaml
services:
  relay:
    volumes:
      - /etc/letsencrypt:/letsencrypt:ro
```

如果占用 443 端口的是 Caddy，它已经为配置里的每个域名申请了证书。这些证书只有 Caddy 自己的用户能读，所以中继要用这个用户运行：把 `987:989` 换成 `id caddy` 显示的数字。

```yaml
services:
  relay:
    user: "987:989"
    volumes:
      - /var/lib/caddy/.local/share/caddy/certificates/acme-v02.api.letsencrypt.org-directory/relay.example.com:/caddy:ro
```

这时 `relay.toml` 里的路径是 `/caddy/relay.example.com.crt` 和 `/caddy/relay.example.com.key`。

证书必须由公共证书机构签发，link 不接受别的。中继每天重新读一次证书。端口改为开放 TCP 8443，不用开 443；应用里填 `https://relay.example.com:8443`。有些办公网只放行常用端口，会拦住它，所以最好还是找一台 443 空着的服务器。

## 为什么这样配置

理由写在[中继的设计文档](../docs/design/relay.md)里（英文）。
