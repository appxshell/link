# 自己部署中继

[English](README.md) | 简体中文

两台设备直连不通时，中继先让它们碰头，再替它们转发加密后的数据。用自己的中继，你的哪些设备在什么时候连接，就不会经过别人的服务器。需要一台小型 Linux 服务器、一个域名，以及这个文件夹里的两个文件：`compose.yaml` 和 `relay.toml`。运行的程序是上游的 [`iroh-relay`](https://github.com/n0-computer/iroh/tree/main/iroh-relay)，没有我们自己的中继代码。我们将要运行的公共中继 Link Relay 也用这两个文件。第三个文件 `discovery.toml` 用来加一个[发现服务](#加一个发现服务)，给用短码配对的应用用。

link 不发推送通知。自己部署中继，换掉的只是连接用的中继，不影响应用自己的推送通知。

> [!NOTE]
> 这些步骤在一台 Linux 机器上走通过，当时用测试用的证书机构代替了 Let's Encrypt。中继的步骤后来在公网服务器上也走通了，证书来自 Let's Encrypt；[443 端口被占用时](#443-端口被占用时)的做法同样走通过，用的是 Caddy 的证书。发现服务当时用的是现成的证书文件：它只认 Let's Encrypt，自动申请证书这一步没法试。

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

只需要告诉宿主：在应用常开的那个程序里，找到它的中继设置，填上 `https://relay.example.com`。设备配对时会从宿主那里得知这个中继。

想单独试一下，可以用 `--relay https://relay.example.com` 启动[示例宿主](../examples/host/README.zh.md)，再配对一台在别的网络里的设备，比如用流量上网的手机。然后在服务器上查看中继的计数：

```sh
curl -s http://127.0.0.1:9090/metrics | grep -E '^relayserver_(accepts|qad_connections|bytes_sent)_total'
```

`accepts` 是连上来的设备数，`bytes_sent` 是转发的字节数。如果 `qad_connections` 一直是 0，说明 UDP 7842 在某个地方被拦住了。

**已经配对的设备**只知道旧的中继。为了不用重新配对，换之前先让宿主把新中继告诉它们：示例宿主用 `--next-relay`，自己写的程序看[换用另一个中继](../docs/reference/host.md#moving-to-another-relay)（英文）。

## 加一个发现服务

只有应用用[短码](../docs/design/short-code.md)（英文）配对时才需要它。短码是 12 位数字，在配对链接扫不了、也粘贴不了的时候手动输入。宿主在发现服务上留下怎么找到自己，另一台设备去那里查。用链接配对不需要它。程序是上游的 [`iroh-dns-server`](https://github.com/n0-computer/iroh/tree/main/iroh-dns-server)，和中继一样小。

它和中继都要用 TCP 443 端口。所以放在同一台服务器上时，需要**第二个公网 IPv4 地址**（很多服务商可以加租），以及第二个域名，比如 `dns.example.com`。

1. **把新域名指向第二个地址**：只加 A 记录，并在这个地址上开放 TCP 443。

2. **让中继只用第一个地址**：去掉 `relay.toml` 里 `http_bind_addr` 前面的 `#`，把 `0.0.0.0` 换成第一个地址，中继的其他端口也会跟着用它。这样中继就不再有 IPv6，它的域名如果有 AAAA 记录，要删掉。

   有的服务商会转换地址，`ip -4 address` 显示的就和公网地址不同。这时这一步和下一步都填它显示的地址。

3. **下载第三个文件**，放在同一个文件夹，填好开头那部分：`domains`、`letsencrypt_contact`，`bind_addr` 填第二个地址。

   ```sh
   curl -fsSLO https://raw.githubusercontent.com/appxshell/link/main/deploy/discovery.toml
   ```

4. **启动**：第一行让这个文件夹里的 `docker compose` 以后也管它。中继要先重启，让出第二个地址。和中继一样，启动就表示你接受 Let's Encrypt 的条款。

   ```sh
   echo COMPOSE_PROFILES=discovery >> .env
   docker compose restart relay
   docker compose up -d
   ```

5. **检查**：和检查中继一样，在另一台电脑上运行 `curl https://dns.example.com/healthz`。

然后在应用的**两边**都填上 `https://dns.example.com`，也就是常开的那个程序和每台设备，位置是应用的发现服务设置：两边用同一个服务，才能凭短码找到。示例宿主用 `--discovery`。宿主还要有中继，而且是对所有人开放的，因为输入短码的设备还不在任何名单里。

**放在单独的服务器上**就不需要第二个地址：只下载 `compose.yaml` 和 `discovery.toml`，`bind_addr` 填 `0.0.0.0`，同样在 `.env` 里写上那一行，再用 `docker compose up -d discovery` 启动。

## 谁能用

中继默认对所有知道地址的人开放。他们读不到内容，也进不了你的设备，只会占用你的流量，而且每个连接每秒最多发 2 MiB。要调整，就改 `[limits.client.rx]`。

如果只让自己的设备用，把宿主和每台设备的身份都列出来，写在 `[tls]` 上面：

```toml
access.allowlist = ["8a88e3dd…", "ca93ac17…"]
```

前提是应用会显示这些身份，这里的示例还不会。新设备要先加进名单，才能经中继配对。`iroh-relay` 还支持共享口令，但 link 现在没有办法把宿主那个中继的口令交给设备，所以先不要用。

发现服务没法限制谁能用。每个地址每 4 秒能写一次，谁都能读。

## 它们看得到什么，留下什么

中继看得到两台设备的 IP 地址和身份、什么时候连接、发了多少数据，看不到内容。硬盘上只存证书和申请证书的账户。日志里只有错误，9090 端口上的统计数字只有在服务器上才读得到。

发现服务看得到生成或输入短码的人的 IP 地址和时间。宿主留下的东西它保存一周：只为这个短码生成的临时身份，以及宿主的中继地址。宿主自己的身份、名字和短码里保密的数字都不会到它那里。它存的东西谁都能读。日志里只有错误，9117 端口上的统计数字只有在服务器上才读得到。如果你运行它给别人用，应用的隐私说明里要写上这些。

## 日常维护

| 要做什么                              | 怎么做                                                                                                           |
| ------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| 修改 `relay.toml` 或 `discovery.toml` | 改好后运行 `docker compose restart`，设备会自己重新连上                                                          |
| 更新                                  | 应用换用更新的 link 时，重新下载 `compose.yaml`，再运行 `docker compose up -d`。文件里写着 link 所用的 iroh 版本 |
| 查问题                                | `docker compose logs`                                                                                            |
| 停用并删除                            | `docker compose down`，加上 `--volumes` 会连证书一起删掉                                                         |

### 出问题时

| 看到什么                                            | 原因和做法                                                                                                                                                             |
| --------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 日志里有 `Address family not supported by protocol` | 服务器没有 IPv6。把 `relay.toml` 里 `http_bind_addr` 前面的 `#` 去掉                                                                                                   |
| 日志里有 `Address in use`                           | 80 或 443 端口被别的程序占用，看下一节。如果是中继和发现服务互相占用，让它们[各用一个地址](#加一个发现服务)                                                            |
| 日志里有 `Address not available`                    | 服务器上没有 `http_bind_addr` 或 `bind_addr` 填的地址。用 `ip -4 address` 查看它有哪些                                                                                 |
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
