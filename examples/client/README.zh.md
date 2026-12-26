# 示例接入端

[English](README.md) | 简体中文

用 `xshell-link` 写的最小 NSH 应用：用配对链接加入电脑，记住它们，显示哪些在线、走直连还是中继，给它们发消息，还能让它们在一条一直开着的流上数数。配合[示例宿主](../host/README.zh.md)可以试用 link，也可以从它开始，给自己的应用加上配对。

## 运行

需要 [NSH](https://nsh.dev) 0.11 和 Rust。在仓库根目录执行：

```sh
nsh run examples/client
```

在同一台或另一台电脑上启动示例宿主，把它显示的链接粘贴进来，按 **Join** 并确认，然后发一条消息：回答是同样的文本，后面加上宿主的名字。按 **Count**，宿主每秒发来一个数，直到你按停；这期间发消息照样马上得到回答。

在手机上运行：`nsh run examples/client --target ios` 或 `--target android`。要从别处连到宿主，给**宿主**配一个中继就行，应用从链接里得到它。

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
- `src/connection.ts`：唯一调用 `Link` 的文件，负责启动、加入前的确认和发消息
- `src/failures.ts`：link 的每个错误码对应给人看的话
- `src/presence.ts`：把宿主的在线状态写成文字
- `src/Home.tsx`、`src/HostCard.tsx`、`src/controls.tsx`：界面
- `App.test.tsx`：用 `nsh test` 单独测界面；仓库根目录的 `tests/sample_client.rs` 让应用和真正的宿主连着测

它只用 [`xshell-link` 提供给所有应用的接口（英文）](../../docs/reference/link.md)。
