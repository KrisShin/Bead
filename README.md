<p align="center">
  <a href="https://toputils.top">
    <img src="docs/assets/toputils-mark.png" width="20" height="20" alt="TopUtils">
    <b>TopUtils · 顶尖工具</b>
  </a>
</p>

# Bead

**一次输入、多语言并排：改任意一张语言卡，其余语言自动同步——桌面悬浮窗上的多向翻译工具。**

平时只在屏幕右上角挂着一条小胶囊（横置、紧贴可用区顶缘），鼠标悬停 400ms 展开即读剪贴板翻译；
展开后任意卡片可直接编辑（含中文输入法），改一处，其余语言实时联动。选 2 种语言即天然双向，
最多支持 5 种并排。这是普通翻译工具做不到、目前只有项目级本地化平台才有的能力。

## 功能

- **多语言并排联动**：2–5 种语言，任意卡编辑、其余自动同步；最后编辑的卡为权威源，永不被覆盖
- **悬停即译**：悬停胶囊读一次剪贴板（默认被动——不注册任何剪贴板监听器、不后台轮询）
- **划词翻译**（默认关闭）：快捷键 Ctrl+Alt+Shift+B 取前台选中文本，取词后恢复用户剪贴板；
  开启划词即同时显示划词翻译图标（鼠标划词后弹出），关闭则不注册任何全局监听
- **界面语言**：设置里可切换「跟随系统 / 简体中文 / English」，默认跟随系统
- **引擎可换**：默认免费引擎（MyMemory）开箱能翻；可配智谱 GLM / 硅基流动 / 自定义 OpenAI 兼容 /
  DeepL / 腾讯云 / 火山引擎 / 阿里云 / 百度 / 有道（填 key 即用，模型清单运行时探测）
- **引擎回退链**：失败自动回退、重试有上限、连续失败熔断冷却
- **朗读**：只使用本机已安装的语音包（Windows SAPI，1 倍速、音量交给系统音量、可停止）；
  没有对应语言语音包的卡片不显示朗读按钮，也不联网朗读；需要更多语言时在系统设置安装语音包
- **OCR 多语言**（推荐内置）：运行时与共享模型只下载一次，语言包按需勾选——
  中日英繁、韩、拉丁（德/法/西/葡/意/印尼/荷/土/越）、斯拉夫、阿拉伯、泰；
  逐文件 SHA256 校验。卡片按语言选择识别包，没有对应包时在 Windows 上回退系统 OCR
  （macOS / Linux 暂未接入系统 OCR）；运行时按平台单独发布，
  默认 `cjk` 包连同运行时约 41 MB（Windows）到 67 MB（Apple Silicon），
  其余语言包 8–16 MB 单独下载
- **隐私**：敏感内容（密钥/口令/卡号/超长文本）不进任何翻译引擎；日志不落原文；key 不明文回显
- **更新检查**：启动时固定检查（只比较版本号并提示），**绝不自动下载或安装**（源码可审计这条路径）

## 下载与首次运行

所有产物**不做代码签名**——这是刻意的：信任来自开源可审计 + 每个版本附校验和。
首次运行请按平台放行：

发布页：[GitHub Releases](https://github.com/KrisShin/Bead/releases) 与
[Gitee Releases](https://gitee.com/KrisShin/Bead/releases)。正式版两边同步发布同一批文件
（文件名与字节一致）；**预览版（prerelease）只在 GitHub 发布，Gitee 只保留最新正式版**。
国内网络走 Gitee 更快。**Gitee 只保留最新版的安装包**，旧版本页面只留更新说明
（历史安装包在 GitHub 上，但我们只支持最新版——旧版的 bug 请先升级复现）。

校验和文件名：Windows 为 `SHA256SUMS`；macOS 按架构分为
`SHA256SUMS-macos-arm64` / `SHA256SUMS-macos-x64`。

- **Windows**：SmartScreen 可能提示「已保护你的电脑」——点「更多信息」→「仍要运行」。
  zip 目录形态可直接使用，无需安装。换机、拔副屏或改缩放后胶囊若跑丢，托盘菜单「显示」
  会把它拉回可见区；启动失败或窗口异常会写 `%LOCALAPPDATA%\Bead\startup.log`
  （只含版本、显示器几何与失败阶段，不含选中文本或密钥）。
- **macOS**：0.4.0 起提供未签名 `.dmg`（Apple Silicon 与 Intel 各一份）与 `.app.zip`。
  打开 dmg 把 Bead 拖进「应用程序」；首次运行若被拦截，右键 →「打开」，或到
  「系统设置 → 隐私与安全性」点「仍要打开」。快捷键取词需要在
  「隐私与安全性 → 辅助功能」勾选 Bead 并重启应用。**未实机验证**；自动选区图标与系统 OCR 未接入。
  安装包未签名，升级后系统可能要求在辅助功能列表中重新勾选 Bead。
- **Linux**：预览适配中（CI 构建，未实机验证），暂无安装包，需从源码构建。
  已接入内置 OCR 与剪贴板取图；全局热键/划词与本地朗读未接入，设置页会如实置灰。

## 从源码构建

依赖：Rust 1.85+、Node 22+，Linux 另需 `libwebkit2gtk-4.1-dev libgtk-3-dev`。

```bash
cargo test --manifest-path bead-core/Cargo.toml   # 核心行为测试
npm test                                          # 前端渲染测试
cargo build -p bead                               # 调试构建（debug）
```

一键打包（Windows，含全量测试 + NSIS 安装器产出）：

```powershell
powershell -File build.ps1            # 完整流程
powershell -File build.ps1 -SkipTests # 跳过测试快速出包
```

脚本会在缺少 `node_modules` 时自动执行 `npm ci`（干净 clone 无需先手动装依赖）。

产物：`target/release/bead.exe`（裸 exe，目录形态便携可用）与
`target/release/bundle/`（NSIS 安装器）。macOS/Linux 版适配中。

## 许可

MIT。见 [LICENSE](LICENSE)。

Copyright (c) 2026 TopUtils

## 关于 TopUtils

Bead 是 [TopUtils · 顶尖工具](https://toputils.top) 工具集的一员。

TopUtils 是 Kris 做产品时坚持的一套标准：简洁、高效、直击需求，让工具回归工具。目前有四个产品：

| 工具 | 是什么 | 平台 | 价格 |
|---|---|---|---|
| **Bead** | 悬停即译、五语同步的桌面翻译工具 | Windows（macOS / Linux 适配中） | 免费 · MIT |
| [StatViewer](https://statviewer.toputils.top) | 轻量实时的 Windows 硬件与性能监视器 | Windows | 免费版 + Pro |
| [接图 / Stitch](https://screenshot.toputils.top/intro/) | iPhone 截图拼成一张长图，纯本地 | 浏览器 | 免费 · MIT |
| [闪聚魔盒 / PulseRoom](https://pulseroom.toputils.top/) | 聚会、多人互动的微信小程序工具箱 | 微信小程序 | 免费 |

TopUtils 的取舍是：**工具应该小、快、说清楚自己在做什么**。
不做账号体系，不做云端同步，不把用户数据当作资产。

- 作者：Kris（https://github.com/KrisShin）
- 主站：https://toputils.top
- 反馈：https://github.com/KrisShin/Bead/issues
