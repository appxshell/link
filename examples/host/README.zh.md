# 示例宿主

[English](README.md) | 简体中文

用 `xshell-link-rust` 做宿主的最小程序：没有界面，也不依赖 NSH。它在终端里用二维码显示配对码，记住配对过的设备，并回答设备发来的消息。可以拿它试用 link，也可以从它开始写自己的宿主。

另一台设备上用[示例接入端](../client/README.zh.md)。在应用里扫码，或者粘贴二维码下面的文字。

## 运行

需要 Rust。在仓库根目录执行：

```sh
cargo run -p sample-host -- --state-folder ~/.local/state/sample-host --name "Home computer"
```

```
Home computer is running. Press Ctrl-C to stop it.

To pair a device, scan this in the app on it, or paste the text below there.
It lets one device in, within 5 minutes.

（二维码）

link1…

Aning's phone has paired
Aning's phone is connected
Aning's phone: "hello"
```

它会回答 `hello, from Home computer`。对 `/count` 的请求，它每秒发一个数，直到设备不再要。第一个配对码会自动显示；要再加一台设备，就按回车，或者启动时加上 `--pair`。谁先看到配对码谁就能用，所以等它用过或过期之后，再把终端里的内容发给别人。

| 选项                 | 作用                                                                                                              |
| -------------------- | ----------------------------------------------------------------------------------------------------------------- |
| `--state-folder`     | 存放密钥和已配对设备的文件夹，必填。丢了这个文件夹，所有设备都要重新配对                                          |
| `--name`             | 设备上显示的名字，不填就是 “Sample host”                                                                          |
| `--relay <URL>`      | 别处的设备经哪个中继连过来，可以写多个。不填的话，只有能直接连到这台电脑的设备才连得上                            |
| `--next-relay <URL>` | 以后要换用的中继。这期间连上来的设备会记住它，换过去之后不用重新配对：等设备都连过一次，再把它作为 `--relay` 启动 |
| `--unannounced`      | 不在局域网里报出自己的位置。不加这个选项就会报出，这样同一网络里已配对的设备不靠中继也能找到它，地址变了也行      |
| `--pair`             | 已经有设备配对过，启动时也显示一个新配对码                                                                        |

Link Relay 上线之前，开发时可以用 iroh 的公共中继，亚洲的是 `--relay https://aps1-1.relay.n0.iroh.link`。中继看得到哪些设备在什么时候连接，看不到内容。

## 在 Docker 里运行

```sh
docker build -f examples/host/Dockerfile -t sample-host .
docker run -d --name sample-host --restart unless-stopped -v sample-host:/var/lib/sample-host \
  sample-host --name "Home server" --relay https://aps1-1.relay.n0.iroh.link
docker logs sample-host
```

配对码在日志里。密钥和已配对的设备存在这个命名卷里，所以容器可以删掉重建，换成新镜像也行，谁都不用重新配对。记得给它一个中继：Docker 有自己的网络，外面的设备很少能直接连到容器。在 Linux 上，加 `--network host` 也能直连，同一网络里的设备还能自动找到它。

要再加一台设备，先停掉容器，再带上 `--pair` 运行一次；或者用 `-it` 运行，然后按回车。

## 代码结构

- `src/main.rs`：选项，对请求的应答，以及停止
- `src/pairing_code.rs`：配对码，以及它的结果

它只用 [`xshell-link-rust` 提供给所有程序的接口](../../docs/reference/README.md)。它用 axum 应答 HTTP：`POST /messages` 返回同样的文本，后面加上 `, from` 和宿主的名字；`GET /count` 每秒返回一行数字。
