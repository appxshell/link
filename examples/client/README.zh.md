# 示例接入端

[English](README.md) | 简体中文

用 `xshell-link-nsh` 写的最小 NSH 应用：扫描或粘贴配对码，和电脑配对，记住它们，显示哪些在线、走直连还是中继，给它们发消息，还能让它们在一个持续返回的应答里数数；也能列出电脑上的设备，改名和移除。在电脑上，它自己也能当宿主。配合[示例宿主](../host/README.zh.md)可以试用 link，也可以从它开始写自己的应用。link 不带界面，也不碰相机，配对和电脑列表的画面都写在这里，可以照着抄。

## 运行

需要 [NSH](https://nsh.dev) 0.12 和 Rust。在仓库根目录执行：

```sh
nsh run examples/client
```

在同一台或另一台电脑上启动示例宿主，扫它显示的二维码，或者粘贴下面的文字，两边马上就配对好了，并打开这台电脑的页面。在那里发一条消息：回答是同样的文本，后面加上宿主的名字。按**数数**，宿主每秒发来一个数，直到你按停；这期间发消息照样马上得到回答。

## 只用这个应用连接两台电脑

在一台上打开允许设备配对的开关，显示配对码；在另一台上扫描，或者复制文字再粘贴。之后两边都会显示对方在线，前一台像示例宿主一样回答消息和数数。只有开关打开、应用开着的时候它才是宿主。不填中继时，两台电脑要在同一网络里。想从别处连到它，就在打开开关之前，在**中继**里填它的地址，例如[你自己部署的（英文）](../../deploy/README.md)；应用会记住它。换中继以后，在别处的设备要先在同一网络里连接一次；你的应用可以先传入 [`nextRelays`（英文）](../../docs/reference/link-host.md#hostoptions)，免去这一步。

## 在手机上运行

执行 `nsh run examples/client --target ios` 或 `--target android`。要从别处连到宿主，给**宿主**配一个中继就行，应用从配对码里得到它。

## 扫码

link 只接收文字形式的配对码，相机由应用自己管。这个示例用了两个第三方包：[`nsh-camera`](https://crates.io/crates/nsh-camera) 取画面，[`nsh-qr-code`](https://crates.io/crates/nsh-qr-code) 识别二维码，也生成要显示的二维码。

- 两个包都还很新，扫码**还没有在手机上、也没有用真实相机试过**。粘贴不依赖它们。
- `nsh.json` 里写了为什么要用相机，系统询问时会显示。`nsh-camera` 还会声明麦克风权限，`nsh.json` 没有办法去掉；应用从不使用麦克风。
- 在 Linux 上构建需要 GStreamer，Debian 和 Ubuntu 上是 `libgstreamer1.0-dev` 和 `libgstreamer-plugins-base1.0-dev`。

## 代码结构

- `App.tsx`：入口
- `theme.json`：ui.xshell 给应用用的主题，原样照搬；你的应用在里面填自己的颜色
- `src/Home.tsx`、`src/HostPage.tsx`、`src/navigation.ts`：首页、一台电脑的页面，以及两者之间的跳转；手机上的标题栏和返回由系统提供
- `src/MyComputers.tsx`：还没有电脑时教人配对第一台，之后显示列表，再加一台要点按钮
- `src/PairDevice.tsx`：用扫到或粘贴的配对码配对
- `src/CodeScanner.tsx`、`src/scanning.ts`：相机画面，以及在画面里找配对码
- `src/PairingCode.tsx`、`src/QrCode.tsx`：显示配对码，二维码加文字
- `src/HostList.tsx`、`src/LinkStatus.tsx`：已配对的电脑，以及能不能连上
- `src/device.ts`：这是什么设备，以及别的设备怎么称呼它
- `src/Messages.tsx`：示例和一台宿主之间做的事：发消息和数数
- `src/ThisComputer.tsx`、`src/DeviceList.tsx`：这台电脑当宿主，以及和它配对的设备
- `src/HostDevices.tsx`：在这里管理已配对电脑的设备
- `src/hosting.ts`：作为宿主启动，以及它回答什么
- `src/connection.ts`：启动，以及示例宿主的协议
- `src/failures.ts`：出错时给人看的话
- `locales/app.yml`：它的文字，三种语言
- `App.test.tsx`：用 `nsh test` 单独测界面；仓库根目录的 `tests/sample_client.rs` 让应用和真正的宿主连着测

它只用 `xshell-link-nsh` 提供给所有应用的东西：[`Link`](../../docs/reference/link.md) 和 [`LinkHost`](../../docs/reference/link-host.md) 接口（英文）。
