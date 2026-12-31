# 示例接入端

[English](README.md) | 简体中文

用 `xshell-link` 写的最小 NSH 应用：用配对链接或短码加入电脑，记住它们，显示哪些在线、走直连还是中继，给它们发消息，还能让它们在一个持续返回的应答里数数；也能列出电脑上的设备，邀请新的、移除旧的。在电脑上，它自己也能当宿主。配合[示例宿主](../host/README.zh.md)可以试用 link，也可以从它开始写自己的应用。link 不带界面，加入电脑和电脑列表的画面都写在这里，可以照着抄。

## 运行

需要 [NSH](https://nsh.dev) 0.12 和 Rust。在仓库根目录执行：

```sh
nsh run examples/client
```

在同一台或另一台电脑上启动示例宿主，把它显示的链接粘贴进来，按**加入**并确认，然后发一条消息：回答是同样的文本，后面加上宿主的名字。按**数数**，宿主每秒发来一个数，直到你按停；这期间发消息照样马上得到回答。

## 只用这个应用连接两台电脑

在一台上打开**让设备加入这台电脑**，按**邀请设备**，复制链接；在另一台上粘贴，按**加入**。之后两边都会显示对方在线，前一台像示例宿主一样回答消息和数数。只有开关打开、应用开着的时候它才是宿主。不填中继时，两台电脑要在同一网络里。想从别处连到它，就在打开开关之前，在下面的输入框里填中继的地址，例如[你自己部署的（英文）](../../deploy/README.md)；应用会记住它。换中继以后，在别处的设备要先在同一网络里连接一次；你的应用可以先传入 [`nextRelays`（英文）](../../docs/reference/link-host.md#hostoptions)，免去这一步。

## 在手机上运行

执行 `nsh run examples/client --target ios` 或 `--target android`。要从别处连到宿主，给**宿主**配一个中继就行，应用从链接里得到它。

## 用短码加入

输入框也接受 12 位数字的[短码（英文）](../../docs/design/short-code.md)。应用在 `src/connection.ts` 里 `DISCOVERY` 指定的发现服务上查找电脑，现在写的是 `https://dns.link.xshell.app`，**还没上线**：上线之前查不了短码，链接照常可用。想试短码，就自己运行一个发现服务，把地址改成它的，再用 `--code`、`--relay` 和同样的 `--discovery` 启动示例宿主。

## 点链接打开应用

`nsh.json` 认领了 `https://link.xshell.app/pair`，示例宿主的链接都指向这个页面。扫码或点开这样的链接时，只有网站声明了这个应用是它的，手机才会打开应用。你自己的应用要改成认领自己网站上的页面：

- 应用的 `nsh.json` 里写 `"links"`，宿主的 `pairing_page` 填同一个页面。
- 页面本身，给点了链接却没有打开应用的手机用。[示例的页面](pairing-page/index.html)教人把链接复制到应用里。页面读得到票据，所以上面不能有别的网站的东西。
- iOS 要 `/.well-known/apple-app-site-association`，写 Apple 的 Team ID 加应用的 `id`：

  ```json
  {
    "applinks": {
      "details": [{ "appIDs": ["<team>.app.xshell.link-sample"], "components": [{ "/": "/pair" }] }]
    }
  }
  ```

- Android 要 `/.well-known/assetlinks.json`，写包名和应用签名证书的 SHA-256 指纹。`id` 里的 `-` 会被 NSH 写成 `_`：

  ```json
  [
    {
      "relation": ["delegate_permission/common.handle_all_urls"],
      "target": {
        "namespace": "android_app",
        "package_name": "app.xshell.link_sample",
        "sha256_cert_fingerprints": ["<fingerprint>"]
      }
    }
  ]
  ```

页面和这两个文件还没有放到 link.xshell.app 上，在那之前请粘贴链接。

## 代码结构

- `App.tsx`：入口
- `theme.json`：ui.xshell 给应用用的主题，原样照搬；你的应用在里面填自己的颜色
- `src/Home.tsx`：整个画面
- `src/PairDevice.tsx`、`src/PairingLinks.tsx`：用输入的内容加入，以及用打开应用的链接加入
- `src/JoinQuestion.tsx`：两种方式加入前都要问的那句话，[你的应用也必须问（英文）](../../docs/reference/link.md#what-the-app-has-to-do)
- `src/HostList.tsx`、`src/LinkStatus.tsx`：已加入的电脑，以及能不能连上
- `src/Messages.tsx`：示例和一台宿主之间做的事：发消息和数数
- `src/ThisComputer.tsx`、`src/DeviceList.tsx`：这台电脑当宿主：开关、邀请，以及已加入的设备
- `src/HostDevices.tsx`：在这里管理已加入电脑的设备
- `src/Invitation.tsx`：邀请一台设备的链接，两处共用
- `src/hosting.ts`：作为宿主启动，以及它回答什么
- `src/connection.ts`：启动，以及示例宿主的协议
- `src/failures.ts`：出错时给人看的话
- `locales/app.yml`：它的文字，三种语言
- `App.test.tsx`：用 `nsh test` 单独测界面；仓库根目录的 `tests/sample_client.rs` 让应用和真正的宿主连着测

它只用 `xshell-link` 提供给所有应用的东西：[`Link`](../../docs/reference/link.md) 和 [`LinkHost`](../../docs/reference/link-host.md) 接口（英文）。
