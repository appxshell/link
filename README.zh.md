# link.xshell

[English](README.md) | 简体中文

![link.xshell](docs/social-preview.png)

App X Shell 应用之间的设备直连，基于 [iroh](https://github.com/n0-computer/iroh)：直连优先，中继兜底，中继可以自己部署。link 不是一个应用，而是嵌进应用里的包。站点 link.xshell.app。

代码刚起步：设备已经能用一次性配对码和宿主配对，再直连或经中继发送请求。Rust 程序和 NSH 应用都可以当宿主，也可以当接入端（[接口参考，英文](docs/reference/README.md)）。有一个在终端里运行的[示例宿主](examples/host/README.zh.md)和一个[示例接入端](examples/client/README.zh.md)；在电脑上试过，也经公网服务器上的中继试过，还没有在手机上测过。设计已经定下，写在[设计文档](#设计文档)里。

## 工作方式

- **宿主和接入端**：同一个包有两种角色。宿主是电脑上的应用，或者它的一个无界面程序（比如在服务器上），它保存可信设备名单，接受配对和连接；接入端是另一台设备上的应用，手机或电脑都可以。没有需要单独安装的 link 程序，让宿主保持运行是应用自己的事。
- **不需要账号**：每个嵌了 link 的应用有自己的密钥，存在系统钥匙串里；没有钥匙串的服务器上，存成只有本用户能读的文件。公钥就是它的身份，所以同一台电脑上的两个应用是两个身份。
- **配对**：宿主显示二维码，另一台设备在应用里扫一下就配对好了；没有屏幕的宿主把二维码打印在终端里。旁边附上同一个配对码的文字，没有相机的设备可以粘贴。配对码只能用一次，几分钟后失效。配对按应用来：一台电脑上同时有 DSH 和别的壳，手机要分别配对。
- **管理设备**：已配对的设备可以查看设备、改名和撤销设备。撤销后，那台设备的连接立即断开。
- **跑应用自己的协议**：应用之间收发 HTTP 请求，请求体和响应体都可以是流；也可以在双向流上跑自己的协议。每个请求、每条流都带着对端设备的身份，由宿主决定这台设备能做什么。link 不做代理，由应用自己应答。
- **直连优先，中继兜底**：设备先经中继连上，再由 iroh 尝试打洞直连；直连成功后流量不再经过中继。
- **端到端加密**：连接是两台设备之间的 QUIC + TLS 1.3。中继只转发密文，能看到 IP 地址、设备身份、连接时间和流量大小，看不到内容。
- **可以自建**：我们会在新加坡运行公共中继 Link Relay（目前只有一台供开发用的），因为用户主要在新加坡和东南亚。任何 iroh 中继都能用，改一项配置就能换成[你自己的](deploy/README.zh.md)。不带遥测，也不依赖我们的中继。
- **不负责推送**：link 不发推送通知，推送由各应用自己做。自己部署 Link Relay 不影响应用自己的推送。

## 包含什么

每一部分给谁用、做到哪一步，见[架构（英文）](docs/ARCHITECTURE.md#what-link-delivers)。

- `xshell-link-rust`（`crates/xshell-link-rust`）：给 Rust 程序用的 crate，包含身份、可信设备名单、配对、在线状态，以及宿主和接入端两种角色。不依赖 NSH，Rust 服务端可以直接用，在无界面 Linux 和 Docker 里也能跑。
- `xshell-link-nsh`（仓库根目录）：Rust nshm，给 NSH 应用提供 TSX 接口（`nsh add github:appxshell/link`）。不带界面，界面由应用自己写。
- `xshell-link-core`（`crates/xshell-link-core`）：上面两个包共用的内部实现，程序不直接使用。
- `examples/`：一个无界面的示例宿主和一个自带界面的最小接入端应用，用来验证第一阶段，也给各个壳做参考。
- `deploy/`：我们将要运行的中继 Link Relay 的配置，以及[自己部署的指南](deploy/README.zh.md)。

## 设计文档

写给贡献者和 agent，只有英文：

- [设计总览](docs/design/README.md)：目标、原则和整个系统；分页有[身份与配对](docs/design/identity-and-pairing.md)、[连接](docs/design/connections.md)、[接口](docs/design/interfaces.md)、[安全](docs/design/security.md)和[中继](docs/design/relay.md)
- [架构](docs/ARCHITECTURE.md)：有哪些 crate 和目录、各自负责什么，以及分阶段路线
- [决策](docs/decisions/README.md)：为什么这样设计
- [依据](docs/design/evidence.md)：哪些已经核实，哪些还要实测

## 位置

ui.xshell 和 link.xshell 是 App X Shell 的平台层：各个壳建在它们上面，它们自己都不是应用。DSH Shell 是第一个使用者：在它工作的那台电脑上，桌面应用把 link 嵌进来当宿主，没有屏幕的电脑上由它的无界面程序来当；手机和其他电脑上的应用把它嵌进来当接入端。DSH Shell 基于 DeepSeek Harness 构建，不是 DeepSeek 官方产品。

## 平台

优先支持 iOS、Android、macOS、Windows 和 Linux。浏览器端放到后面尽力支持，只能经中继连接。

## 第一阶段目标

手机在蜂窝网络下，经新加坡中继或在同一网络下直连，连上电脑上一个嵌了 link 的示例宿主，跑通请求和响应以及双向流，并显示当前走的是哪条路。

## 许可

Apache-2.0。“App X Shell” 名称和标志不在 Apache-2.0 授权范围内（见 [NOTICE](NOTICE)）。
