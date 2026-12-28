<div align="center">

# Snipaste LongShot

### 给 Snipaste 补上长截图，快到像本来就有。

**一个不到 600 KiB 的 Rust 原生 Windows 长截图助手。**  
保留你熟悉的 Snipaste 工作流：快捷键唤起 → 框选 → 滚动 → 拼接 → 直接贴图。

[![Release](https://img.shields.io/badge/release-v0.2.2-189d88?style=flat-square)](https://github.com/cutares/snipaste-longshot/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-native-DEA584?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![Windows](https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square)](#下载与安装)
[![License](https://img.shields.io/badge/license-MIT-30a46c?style=flat-square)](LICENSE)
[![Portable](https://img.shields.io/badge/portable-597%20KiB-189d88?style=flat-square)](#小而快)

[**下载 Windows x64 便携版**](https://github.com/cutares/snipaste-longshot/releases/latest) · [快速配置](#三步接入-snipaste) · [English](README.en.md)

</div>

![Snipaste LongShot 真机实时预览：边滚动边拼接，随时复制或贴图](assets/longshot-live.png)

> **为什么做它？** 很多人已经习惯了 Snipaste 的截图、贴图和快捷键，但滚动截长图往往还要打开另一款工具。LongShot 不试图替代 Snipaste，而是把缺失的这一环补齐。你仍然使用原来的 F1、F3，只多一个专门的长截图快捷键。

## 小而快

| **597 KiB** | **25 ms** | **零额外常驻** | **MIT** |
| :---: | :---: | :---: | :---: |
| 主程序体积¹ | 目标采样间隔² | 截图结束即退出 | 自由查看、修改、构建 |

- **Rust + Win32 原生实现。** 没有 Electron、WebView、Node、Python 或额外 GUI 运行时；无需安装完整运行环境。
- **极简便携。** 单个 EXE 即可运行，无安装器、无管理员权限要求，不必给 Windows 再装一个常驻应用。
- **按需调用。** Snipaste Pro 负责已有全局快捷键，LongShot 不额外注册触发热键、不驻留托盘、不添加服务或开机启动项。
- **采集与拼接分离。** 持续屏幕采集、有界帧队列、独立拼接线程；预览只读取必要的采样行。目标采样间隔 25 ms（约 40 FPS），实际采集与拼接速度随机器、画面和选区而变化。
- **尽量少做无用功。** 静止画面不重复入队，队列最多 5 帧且按单帧大小控制容量；框选使用离屏缓冲，一次合成后绘制，减少拖动闪烁。
- **本地处理。** 无联网功能、不上传截图、不创建截图历史；需要复制或贴图时才写入系统剪贴板。

¹ v0.2.2 x64 GNU Release 主程序实测 **610,816 字节（596.5 KiB）**，不含分发包里的说明、许可及测试页。  
² 25 ms 是采集循环目标，不是实测恒定帧率；截图期间仍需 CPU 和内存保存画面与长图，暂未发布标准化峰值内存或速度对比数据。

## 你会获得什么？

| 功能 | 体验 |
| --- | --- |
| 自定义选区 | 只截网页、文档或列表里真正需要滚动的部分 |
| 实时拼接 | 滚动时实时更新长图尺寸和预览 |
| 全图 / 跟随末尾 | 一键切换总览和局部细节，也能查看已有内容 |
| 手动 / 自动滚动 | 自己掌控速度，或者让工具逐步滚动 |
| 缺帧保护 | 缺少重叠时提示回滚，不默默拼出错误的图 |
| 复制图片 | 直接写入 Windows 图像剪贴板 |
| 贴图到桌面 | 调用 Snipaste 官方命令，回到熟悉的贴图工作流 |

适合日常截取网页长文、聊天记录、长表格、产品/管理系统的长列表、文档和日志。无需另外学习一个复杂的截图套件。

## 下载与安装

1. 前往 [Releases](https://github.com/cutares/snipaste-longshot/releases/latest)，下载 `SnipasteLongShot-0.2.2-Windows-x64.zip`。
2. 解压到你希望长期保留的目录，例如 `D:\Software\SnipasteLongShot\`。
3. 双击 `SnipasteLongShot.exe` 即可单独运行；正式使用更推荐绑定到 Snipaste Pro 的快捷键。

> 这是独立的开源辅助工具，并非 Snipaste 官方发布的插件、修改版或替代品。使用快捷键集成需要 Snipaste **专业版 (Pro)**；不购买 LongShot，也不需要 LongShot 自己的账户。普通版亦可双击运行，通过剪贴板复制图片。

目前仅提供 Windows x64 便携版。发布的 EXE 未进行商业代码签名，Windows 可能显示来源提示。请从本仓库发布页下载，核对 SHA-256，或自行审查源码并构建。

## 三步接入 Snipaste

### 01 · 添加命令

在 Snipaste 托盘图标右键打开 **首选项 → 控制 → 全局快捷键 → 添加新命令**。

名称填 `长截图`，命令填：

```text
external "D:\Software\SnipasteLongShot\SnipasteLongShot.exe"
```

路径按实际解压位置修改。这里使用 Snipaste 已公开的 [命令行接口](https://github.com/Snipaste/feedback/wiki/Command-Line-Options)，不修改其程序或配置文件格式。

<div align="center">
  <img src="assets/command-editor.png" alt="Snipaste 编辑自定义长截图命令真机界面" width="720">
</div>

### 02 · 绑定独立快捷键

推荐 `Ctrl + Shift + F1`。只要快捷键未被其他软件占用即可，不需要改变默认的 F1 截图和 F3 贴图。

<div align="center">
  <img src="assets/hotkey.png" alt="Snipaste Pro 已成功注册长截图快捷键，原有截图和贴图快捷键保留" width="460">
</div>

### 03 · 开始使用

按下快捷键：

1. 拖动框选 **滚动内容区域**，尽量排除固定标题、侧边栏和滚动条，预留面板空间。
2. 鼠标移回选区滚动，或在面板点击「自动滚动」。观察实时预览和长图尺寸。
3. 点击「复制图片」或「贴图到桌面」结束。按 Esc 或「取消」退出，不覆盖剪贴板。
4. 贴图后继续使用 Snipaste 熟悉的标注、移动、缩放等功能。

如果贴图没有直接弹出，可按 Snipaste 默认的 F3（图像仍保存在剪贴板）。也可明确指定桌面版 Snipaste EXE：

```text
external "D:\Software\SnipasteLongShot\SnipasteLongShot.exe" --snipaste "D:\Software\Snipaste\Snipaste.exe"
```

请替换第二个路径为自己的 Snipaste 实际位置；Microsoft Store 版本默认优先尝试其执行别名。LongShot 通过官方 `paste --clipboard` 接口调用 Snipaste，既不注入进程也不绕过其专业版功能。

## 实用技巧与常见问题

- **滚得太快提示失去对齐？** 回到上一段已拼好的内容再继续滚动。拼接依赖相邻画面有可匹配区域，整个视口都跳过去时软件无法凭空恢复内容。
- **自动滚动为什么暂停？** 自动模式逐步滚动，等待画面变化和重新对齐。移出选区、焦点变化、无新内容、匹配丢失或达到上限时会暂停，避免无限滚动。
- **图很长时占多少内存？** 截图期间随视口尺寸、长图总像素和队列增长；限制为单图 4,000 万像素、30,000 行，单视口 1,600 万像素。结束后进程退出，无独立常驻开销。
- **能截动态视频、无限加载页面或独占全屏吗？** 对受保护内容、动画、视频、纹理过少或视觉变化过大的页面不保证对齐；优先截稳定的滚动内容。
- **是否支持其他系统或所有 DPI/多屏组合？** 当前发行目标为 Windows x64；不同显示器、混合 DPI 和不同 Windows 配置欢迎提供真实复现。界面目前为中文。
- **如何卸载？** 删除 Snipaste 中添加的快捷键，再删除便携目录。不会留下单独的服务或启动项。

## 架构

```mermaid
flowchart LR
  A["Snipaste Pro 自定义快捷键"] --> B["LongShot 原生框选"]
  B --> C["Win32 屏幕采集"]
  C --> D["有界帧队列"]
  D --> E["Rust 图像拼接"]
  E --> F["轻量实时预览"]
  E --> G["图像剪贴板"]
  G --> H["Snipaste paste --clipboard"]
```

核心使用 Rust 编写，Win32 GDI 负责屏幕抓取、框选和绘制；拼接核心基于 MIT 授权的 [Jietuba longstitch](https://github.com/1003129155/jietuba)，保留原匹配算法并增加低成本分段预览读取。交互状态、滚动控制、采集线程、剪贴板与 Snipaste 联动均独立实现。

## 从源码构建

使用 Windows x64 Rust 工具链（推荐 MSVC + Windows SDK / C++ Build Tools）：

```powershell
git clone https://github.com/cutares/snipaste-longshot.git
cd snipaste-longshot
cargo test --locked
cargo test --locked --manifest-path vendor/longstitch/Cargo.toml
cargo build --release --locked
```

生成 `target\release\snipaste-longshot.exe`。发行包使用 GNU Windows x64 目标交叉编译，Release 配置启用 LTO、单 codegen unit、strip；不同工具链的二进制大小和哈希可能不同。

手工验收：打开根目录的 [验收用例.html](验收用例.html)，选择可视列表并滚动，确认长图编号连续、回滚无重复拼接、取消不改变剪贴板、贴图后原 F1/F3 仍可使用。建议在不同 DPI 和显示器上重复测试。

## 版本历程

- **v0.2.2**：目标采样间隔 25 ms，维持稳定拼接保护；已在实际 Windows 主机上完成使用验收。
- **v0.2.1**：离屏双缓冲框选，减少拖动时的闪烁。
- **v0.2.0**：实时预览、全图/局部模式、手动/自动滚动、独立采集与拼接线程。
- **v0.1.0**：基本框选、滚动拼接、复制及 Snipaste 联动。

## 开源与致谢

本项目采用 [MIT License](LICENSE)。第三方许可证与上游固定提交见 [licenses](licenses/) 和 [vendored longstitch](vendor/longstitch/UPSTREAM.md)。分发包保留全部适用的许可声明。

感谢 Snipaste 提供优秀的原生截图体验与公开 CLI，也感谢 Jietuba / longstitch 作者 JYAARU 的开源拼接核心。Snipaste 名称和相关标识属于其各自权利人；本项目与官方无隶属关系。

如果它帮你少装了一个常驻软件、少切了一次应用，欢迎点亮 Star。遇到问题请打开 [Issues](https://github.com/cutares/snipaste-longshot/issues)，附上版本、Windows/DPI、滚动应用和可复现的非敏感截图。

<div align="center">

**原有工作流，不必重学。长截图，只需一个快捷键。**

</div>
