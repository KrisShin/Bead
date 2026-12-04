# Bead — 全平台悬浮窗多向翻译桌面应用

- **Slug**: `bead`
- **Tier**: `L` — 跨平台桌面应用，涉及 GUI 悬浮窗、剪贴板/划词系统钩子、翻译后端、TTS、多平台打包与自启动，跨多个模块且单个会话做不完
- **Stage**: `tickets`
- **Started**: 2026-11-05
- **Base**: `6da4428850436f9a617e2e603d265e0637edde9c` — diff range `6da4428..HEAD`
- **Repo**: `C:/Users/HP/WorkSpace/Bead`

## Goal

交付一款**免安装、点开即用、体积小巧**的全平台桌面翻译工具：平时只在桌面边缘显示一条小胶囊，鼠标主动悬停时读取剪贴板并展开悬浮板翻译，展开可锁定；语言池最多 5 种、一次展示全部语言结果卡，选 2 种即双向，任意卡片可编辑且其余语言自动同步；支持朗读发音、复制、划词取词（按平台降级）、开机自启可配置，覆盖 Windows / macOS / Linux / Arch Linux。验收标准是四类平台都有可直接运行的便携产物 + GitHub Actions 自动打包发布，且核心行为有自动化测试覆盖。

## Baseline

<!-- 记录于 Stage 0，任何代码改动之前。这是事后唯一无法用命令重建的事实。 -->

- **Command**: `python -m pytest -q` （仓库尚无测试命令，此为拟采用的命令）
- **Result**: `C:\Users\HP\.workbuddy\binaries\python\versions\3.13.12\python.exe: No module named pytest` — 0 tests, 0 passed, 0 failed；测试运行器未安装、测试目录为空、无既有失败用例
- **Also checked**: 无 `package.json` / `pyproject.toml` / `Makefile` / `Cargo.toml`；Python 3.13.14、Node 22.22.2、Rust 1.96.0 可用；PySide6/PyQt/tkinter/pyperclip/pytest/PyInstaller 均未安装
- **Recorded**: 2026-11-05 16:42

**推论（已作废，因 D1 排除 Qt/Electron、技术栈改为 Rust 系）**：~~第一张工单是 `pyproject.toml` + pytest 脚手架~~ → 现改为 `cargo test`（Rust 核心逻辑）+ 前端单元测试脚手架。基线本身仍是有效事实：改动前仓库没有任何测试命令、0 tests、0 failed。

## Decisions

<!-- Settled decisions only, one line each, newest last. A decision that changes later gets struck through, not deleted. This is intent, and intent is not in the code. -->

- 仓库落在 `C:/Users/HP/WorkSpace/Bead`（原 `FloatTrans`，2026-11-05 改名）而非 WorkBuddy 会话工作区 — 用户选择「换目录再做」，代码与状态文件都进新仓库
- 采用 `git init` 新建空仓库并做基线提交 — 用户明确授权；`gh auth` 已登录 KrisShin，SSH key 可用，后续如需远端由用户决定
- 规模定为 L — 用户确认按完整流程（盘问 → spec → 工单 → TDD → 三轴评审 → 收尾）
- **D1** 不做安装器，交付点开即用的独立 app，定位轻量小工具、体积尽量小巧精致；**明确排除 Qt/PySide6 与 Electron**（原 Q1 推荐作废，需重选型）
- **D2** 翻译源优先适配国内；用户希望整理各家免费 key/额度，并接受引入免费开源轻量大模型（点名 GLM-4.7-Flash）与 DeepL
- **D3** 采用 Q3-(a)：语言池最多 5 种，一次展示全部语言结果卡；只选 2 种语言即自然构成双向，不另设「双向模式」。**新增核心语义：任意一张语言卡的内容都可编辑，改任意语言后其余语言自动同步翻译**
- **D4** 支持锁定展开；**未开启划词翻译时不主动读取剪贴板，仅鼠标主动悬停胶囊才展开并读取**
- **D5** 划词采用 Q5-(d)：三种取词方式全做，按平台能力降级
- **D6** TTS 采用 Q6-(c)：默认联网、失败自动降级离线，**不向用户提供手动指定引擎的开关**。**2026-11-07 按 `docs/tts-design.md` 修订**：改为**本地优先、在线仅在缺该语言音色时兜底**（`tts_online_fallback` 默认开启）；「在线文本会离开本机」已在设置页与 README 明示；「不提供引擎开关」仍有效。
- **D7** 需要 GitHub 仓库 + 多平台自动打包发布 GitHub Actions
- **D8** 隐私与设置按推荐全做：敏感内容过滤、自动读剪贴板总开关、日志不落原文、开机自启开关
- **D9** Q11 编辑联动按推荐定案：400ms 防抖 + Enter/失焦立即提交；最后编辑的卡为权威源且不被覆盖；其余卡「同步中」保留旧值；`generation += 1` 丢弃过期响应；初始剪贴板语言检测落卡、失败落主语言
- **D10** Q12 划词/hover 按推荐定案：未开划词完全被动（仅 hover 读一次）；开启划词后划词完成自动展开并送入文本；锁定或编辑状态下 hover 不覆盖当前内容，仅显式点「读取剪贴板」或解锁后刷新；剪贴板内容哈希去重
- **D11** Q10 修正：GLM-4.7-Flash 不能免 key 直调，用户提出可走硅基流动 key。定案为 `OpenAICompatible` provider（base_url + model + key 全部可配），预设智谱 / 硅基流动 / 自定义；运行时探测 `/v1/models`，默认零 key 源仍为 MyMemory
- **OPEN — 待用户决定**：Q9 技术栈（Tauri v2 vs 纯 Rust 自绘）、Q13 是否做安装器。已给出对比与推荐，等用户拍板。→ **已定，见 D12/D13**
- **D12** Q9 定案：**Tauri v2（Rust + 前端 WebView）**。决定性理由是 Q3 的「中文可编辑多语言卡」需要完善 IME，WebView 与 egui/Slint 自绘是代差；且官方插件生态覆盖托盘/全局快捷键/剪贴板/单实例。Wayland 窗口定位限制两方案都存在，不构成改选 b 的理由。
- **D13** Q13 定案：**方案 C 双轨**，且用户补充「**不做单文件启动（易被判毒）**，改为安装器 + zip 便携目录」。
- **D14** 授权选 MIT/Apache 系，避免 Slint 的 GPLv3/商业双授权。
- **D15** 签名策略（**用户拍板，产品决定**）：**任何平台都不做代码签名**，不申请/购买证书、不接 macOS 公证、CI 不留签名钩子。理由：开源软件，觉得不安全自己看源码。信任来自源码可审计 + SHA256SUMS + 可复现 CI；README 如实写明首次运行放行方式。
- **D16** 自动更新从 Out of Scope 移入范围，但**只做版本比较提示**：启动时请求 GitHub Releases latest tag 与当前版本比较，不匹配显示可关闭轻提示 + 跳转 Release 页；一致/离线/超时静默；设置页有手动检查入口与开关。**绝不自动下载或安装、绝不替换自身文件**。
- **D17** SPEC.md 已获用户批准（附带 D15/D16 两处修改，已应用）。Stage 2 门通过。
- **D18** 项目定名 **Bead**（中文可作「齐译」，不作为交付标识）。用户拍板。标识统一：仓库 `KrisShin/Bead`、本地 `C:/Users/HP/WorkSpace/Bead`、会话工作区 `C:/Users/HP/WorkSpace/WorkBuddy/Bead`、`.scratch/bead/`、二进制 `bead`、PKGBUILD `bead`、crate `bead-core`。原名 FloatTrans 与 `krisir/floattrans`（40★ 同品类 macOS 工具）撞车故弃用。因 Windows 目录句柄占用导致 rename 被拒，改用 `cp -a` 完整拷贝迁移，7 条 git 提交与证据链原样保留。
- **D19** 仓库沿用 Stage 0 的 `git init`，**不重复初始化**，避免抹掉 ship 证据链；用户本次要求的「git init」按「确认仓库可用 + 补齐远端」理解执行。
- **D20** 远端仓库 `KrisShin/Bead` 已创建为 **PUBLIC**，默认分支 `main`，本地全部提交已推送，本地与远端 HEAD 一致（以 `git rev-parse HEAD` 与 `git ls-remote origin` 实时核对，不在此写死 SHA）。描述为「悬停即译、五语同步的轻量桌面多向翻译工具 (Tauri v2 + Rust)」。HTTPS 代理 `127.0.0.1:2154` 对 git 的 CONNECT 隧道返回 502，改用 SSH 远端 `git@github.com:KrisShin/Bead.git` 推送成功（`Hi KrisShin!` 认证通过）。本次推送由用户单次授权（改名 + Agents.md + 建仓推送为同一条指令）。
- **D21** 立项期全部调研结论已归档到 `docs/`（索引 `docs/README.md`）：竞品定位、命名排查、翻译源实测与免费额度、平台约束（Wayland / 签名 / 判毒 / 安装器对比 / CI）。定位为**调研留档、非执行依据**；执行依据仍是 `SPEC.md` 与 `TICKETS.md`，代码存在后以代码与测试为准。所有数据标注 2026-11-05 时间性。
- **D22** 用户确认 Stage 3 门与工单 01 的切片/阻塞边（按 L3 执行），并确认：CI 首刀只加测试 job、不触发发版/打包/签名；需要 `demo/` 探针；依赖清单确认后引入。工单 01 实现据此开工。
- **D23** 本机 crates.io index 经 cargo 拉取不可用（curl 直连 200，cargo 卡住超过 6 分钟并占住 package cache 锁）。定案改用项目级 `.cargo/config.toml` 的 rsproxy sparse 镜像 + 关闭 HTTP multiplexing，不改全局 cargo 配置。
- **D24** 工单 01 依赖定案：`tauri` 2.12.5、`tauri-build` 2.7.4、`tauri-plugin-clipboard-manager` 2.5.0、`serde`/`serde_json`；`bead-core` 保持零第三方依赖。前端**不引入** Vite/TypeScript/`@tauri-apps/api` 构建链，改由 Tauri 直接托管 `web/` 静态目录、用 `withGlobalTauri` 注入的全局 invoke —— 减少依赖，单向数据流与视觉快照复用不变。
- **D25** `demo/` 探针结论：Windows 上 Tauri v2 的窗口定位（读回与请求一致）、置顶、剪贴板读/写/读回/恢复、hover 200ms 防抖均可行，且未注册任何监听器。剪贴板为空或非文本时 `read_text` 报错属预期空态，不是权限配置缺陷。
- **D26** 远端无 dev 分支，定案从 `main` 新建**本地** `dev` 并切换，不推送。实施进度与验证输出另记 `.scratch/bead/STATUS.md`，本文件仍只记决策、假设与基线。
- **D27** 用户于 2026-11-06 授予全权：T04–T10 无须逐步确认，按我建议执行；所有决策与原因记入 STATE/STATUS 文档；MVP 完成后整理文档、提交并**推送 dev 分支**。**不打 tag**（tag 触发发版 CI，发布时机仍归用户）；不可动清单（不签名/不做单文件/更新只比较/默认被动/池上限 5/范围不扩张）继续有效。
- **D28** T04 依赖评估（规范第 6 条）：HTTP 客户端选 **`ureq` 2.x（rustls 特性）**——阻塞式、体积约 0.3MB、MIT/Apache-2.0，不需要为同步命令引入 tokio 运行时；替代方案 `reqwest`（重、拉 tokio 全家桶）与 `attohttpc/minreq`（生态弱）被否。签名用 RustCrypto 的 `sha2`/`hmac`/`md-5`/`hex`（MIT/Apache-2.0，各 <0.2MB）。provider 实现放**新 crate `bead-providers`**（依赖 bead-core 的 trait），`bead-core` 保持零依赖；HTTP 调用经 `Transport` trait 注入，测试用 fake 不触网。
- **D29** 规则 10 的解释定案：「一次请求返回全部译文」约束的是上层契约——provider 内部对按语言对设计的 REST API（MyMemory/DeepL）逐对调用属实现细节，对上层仍是一次 `translate()` 返回全部；OpenAI 兼容系则真单次调用携带全部目标。写入模块文档。
- **D30** T06 TTS 选型（2026-11-07 按 `docs/tts-design.md` 定案）：本地 **SAPI5**（PowerShell `System.Speech` 子进程，零新增依赖）+ 在线 Google `translate_tts` **缺音色兜底**。音色按 culture 精确/同主语言匹配；长文本写临时 UTF-8 文件再读；在线超长文本按 200 字符切块后拼接，`GoogleTts::fetch` 对 >200 字符**直接报错而非静默截断**；缓存键含 backend / voice_id / rate / lang / text。OneCore 探针实测本机只枚举到 3 个 zh-CN 音色、无 en/ja、无 Natural，故不接入主程序。
- **D31** 许可定为 MIT 单许可（LICENSE 文件已入库）：全部依赖 MIT/Apache-2.0 兼容，未来需要时可加 Apache-2.0 双许可。
- **D32** MVP 完成后推送 dev 分支到 origin；**不打 tag**——tag 触发发版 CI（release.yml），发布时机归用户。release.yml 的三平台 tauri-action + Arch 容器构建 + SHA256SUMS job 需 tag 首跑验证，可能需小幅调整（已如实标注）。
- **D33** 敏感过滤与复制链路的运行时端到端验证被环境阻塞（本机剪贴板被外部进程整体锁死，PowerShell Get/Set-Clipboard 同报错误），逻辑由单元测试覆盖（47+ 项），运行时复验留待剪贴板恢复后执行。
- **D34** 会话收尾（2026-11-06 凌晨）：用户确认全权并指示「保存状态→提交推送→推送完成后关机」。终态核验：工作区干净、本地 HEAD 与 origin/dev 一致（ef1e1d3）、四套件 107 项测试全绿复跑确认、bead 进程与探针端口清零、无自启动残留、剪贴板无未恢复项（外部锁死与本会话无关）。按授权执行定时关机。
- **D35** 胶囊与面板形态定案（用户实测反馈驱动，`c804b99` / `cbf0ba5`）：窗口尺寸跟随状态——胶囊 68×28 贴屏幕上缘，展开 613×300（3 语池，宽度按 `board_width(n)` 计算）；胶囊 / HoverPending / Collapsing 期窗口收缩为胶囊条，原先 613×300 全透明区拦截下层点击的问题因此消失。拖拽改走系统级 `start_dragging`，边界由 `Moved` 事件实时 clamp。位置以 `capsule_anchor`（胶囊左上角逻辑坐标）为单一锚点，形态切换只向左/下生长，上缘与右缘不变，并配合一次 `SetWindowPos` 提交新位置+新尺寸，避免中间帧。开合动画严格对称（进入态=收起终态），窗口 resize 只在内容不可见帧执行。卡片增删不再由 Rust 侧直接改宽，改由前端先淡出内容 → 调用新命令 `sync_panel_width` resize → 淡入，消除面板左右滑移。`shadow=false`，图标集补齐多分辨率与托盘图标。设置结构新增 `capsule_anchor`（`window_position` 保留写入，仅兼容旧配置文件）。默认悬停延迟 200→400ms；设置页移除语言选项，语言改由面板内「语言」开关选择（2–5 边界仍在渲染层锁定）。
- **D36** 语言检测与初始落卡策略修订（`4bebb0b`）：拉丁字母过半 → `en`（池内无 en 则不粘贴）；识别到池外语言 → 不粘贴（不再回落主语言卡，避免把韩文塞进中文卡）；完全识别不出（西里尔字母、数字/符号等）→ 仍回落主语言卡。已知边界：日语纯汉字句判 `zh`，拉丁系非英文文本落 `en`。
- **D37** 竞态与槽位语义修订（`4bebb0b`）：`clear()` 递增 `generation`，清空前已发出的翻译回来按过期整包丢弃，不会把刚清空的卡填回去；`replace_pool` 只替换同槽位内容并保持池顺序，卡片位置不因改语言而交换。provider 层：腾讯 / 火山 / 阿里 / 百度 / 有道的第二密钥改读 `secret` 字段（此前误读 `model`）；在线朗读超时 8s→2.5s，网络不可达时更快回落离线 SAPI。
- **D38** 分发形态落地（`c804b99` / `8e5ce7e`）：`bundle.active=true`，targets `nsis / dmg / app / deb / appimage`；Tauri v2 无 zip bundle 类型，目录形态便携包即裸 exe（与 D13「不做单文件」一致）。`build.ps1` 一键打包（前端测试 + 三个 Rust 套件 → `npx tauri build` → 产物清单），缺 `node_modules` 自动 `npm ci`，清单尊重 `CARGO_TARGET_DIR`，任一步非零退出给出可读错误。npm devDependency 新增 `@tauri-apps/cli ^2`（仅打包用，不进运行时产物）。Windows 首跑产出 `Bead_0.1.0_x64-setup.exe` 2.89 MiB。
- **D39** 面板几何 clamp 与只读 `panel_frame()`：展开宽度仍按 `board_width(n)`（2–5 卡 = 414 / 613 / 812 / 1011，高 300）；窗口左缘 = `clamp(anchor.x - 272, 可用区左, 可用区右 - 宽)`，纵向同样夹进当前显示器可用区，因此胶囊贴近屏幕边缘时面板整体平移进屏幕，收起仍按锚点还原（面板态胶囊不可见，平移不影响观感）。新增只读命令 `panel_frame()`：复用同一套 `place_panel` 与 `board_width`，只返回 `{left, top, width, height}`，**不移动窗口、不改任何状态**；`resize_window` 契约与返回类型不变，`capsule_anchor` / `Moved` / 收起锚点逻辑不变。胶囊拖拽的锚点改由 `Moved` 实时维护（`start_dragging` 是 `PostMessage` 立即返回，不等松开）：胶囊态横向夹进多显示器可用区并集、纵向贴显示器上缘；面板态只做纵向夹取，**禁止用 `left + 272` 反推锚点**（贴边 clamp 后不再成立）。
- **D40** 面板增删的扩展 / 收缩时序契约：一帧只提交一次窗口几何（`resize_window` / `sync_panel_width` 内部各自一次 `SetWindowPos`）；**加卡先窗口后内容**——内容钉在旧宽 → 提交新窗口 → board 补间到新宽，新卡随宽度露出；**删卡先内容后窗口**——先量剩余卡（FLIP First）→ 重排并反向位移 → 位移与收宽同拍播放 → 最后缩窗；**收起与删卡同构、与展开镜像**；**只有贴边（窗口左缘因 clamp 平移 Δ≠0）才在该次 resize 帧遮一帧内容**（方案 A），非贴边全程可见；不做整板 `opacity: 0`、不逐帧改窗口尺寸。动画期间到达的状态快照只存 `pendingView`，收尾补一次 `draw`；`lastPanelFrame` 缓存 `panel_frame` 结果，卡片数基线由 `panelWidthTracker` 维护（展开那一帧 `prime`、收起 `clear`）。补间 160ms，低性能设备掉帧时的落窗时机未量化。
- **D41** 卡片拖拽换序：只用 HTML5 拖放，**只有卡片顶部 grip（`[::::]` 抓握纹）能起拖**，正文 textarea / 按钮 / 下拉不再接受拖拽，避免与选中文字、输入框打架；把手用 `role="button"` + `aria-roledescription="拖拽手柄"` + `aria-label` 供读屏识别。拖动中每次跨越目标卡只重排 DOM + FLIP，**松手且顺序真变了才调已有的 `reorder_cards`**，拖回原位不发 IPC；拖到面板外松手 = 取消，剩余卡 FLIP 回原序；编辑态（textarea 聚焦或组字中）全局禁拖，防止 DOM 位移丢焦点 / 丢组字并触发提交；`prefers-reduced-motion` 下重排时长 0、瞬时落位。卡片拖拽不走 `start_drag` 链路，不产生 `Moved`，不影响窗口拖动与收起锚点。
- **D42** Windows HTML5 拖放的硬开关与关闭按钮「一个点」：Tauri v2 `WindowConfig.dragDropEnabled` 默认 `true`，Windows 上它会用 WebView2 的原生拖放处理器替换页面事件，`dragstart` 根本不触发——这是「卡片拖不动」的实际根因。该窗口显式设 `"dragDropEnabled": false`；代价是不再接收系统「文件拖入窗口」事件，本项目无此功能，无损失。配置编译期嵌入前端产物，改后必须重新 `tauri build` 才生效。同轮修复关闭按钮显示成「点」：`<button>` 的 UA 默认左右内边距把 14px SVG 压成 6px 宽，解法是 `padding: 0` + `.card__close-svg { flex: none }`，同时把 close path 改成撑满 viewBox 的粗叉。教训：图标看起来变小 / 变形时先量 `getBoundingClientRect` 与 computed 宽，不要只改 path。
- **D43** 朗读状态与停止契约（M4，2026-11-07，工作区未提交）：`StateView` 移除 `speak`，新增独立 `speech` 事件、`SpeakResult` 返回值与 `speech_capabilities`；`speak_card` / `speak_text` 不再回整板视图，点朗读不触发重渲染、不打断编辑。全局单实例 + ticket latest-wins，晚到的在线结果按 ticket 丢弃；同卡再点=停止；面板收起 / ESC / 点外部 / 清空 / 删卡 / 改语言 / 改文本（编辑后先 flush）均停；锁定、拖卡、编辑其它卡不打断。划词入口复用 `speak_text`，不另建引擎/队列/缓存。逐句高亮按设计不做。
- **D44** 设置页精简（2026-11-13，0.3.0）：撤掉「启动时检查更新」「朗读语速」「朗读音量」「缺音色时使用在线朗读」「键盘选区兜底」五个开关，行为改为常量——启动检查更新固定开启（仍只比较提示）、朗读固定 1 倍速 / 100% 音量（交给系统音量）、缺音色固定在线兜底、键盘兜底固定开启。`settings.json` 里的旧键直接删字段，靠 serde「未知字段忽略」静默丢弃；**风险与代价**：老用户曾关掉的在线兜底 / 启动更新会被重新打开。`selection_anchor_enabled` 保留字段但不生效。同轮按 **方案 C** 合并划词开关：开启划词即显示翻译图标，监听线程（含键盘兜底）随划词开关启停，删掉独立的 `wm_refresh_inputs` 刷新链路；能力不可用（非 Windows / 图标窗口或监听线程建不起来 / 键盘钩子注册失败）改为在设置页写明原因，不保留假开启状态。
- **D45** 胶囊位置自愈与启动诊断（2026-11-13，0.3.0）：胶囊吸附线从 `monitor.position()` 改为**显示器可用区上缘**——顶部任务栏 / 顶部 AppBar 会占掉一条 band，钉在 `y=0` 会被压住（topmost 之间按激活先后决定，隐藏窗口永远输），表现为「托盘在、胶囊看不见」。启动、托盘「显示」、二次启动三处共用 `place_capsule_visible`：先按保存锚点算，再**复核窗口实际矩形**，仍不可见就落主屏可用区右上角；只有矩形不在任何显示器可用区内才移动，正常拖动的位置不被改写。形态判定改**宽高双条件**（`is_capsule_shape`），因为 `current_monitor()` 取不到时 scale 回退 1.0，只看宽度会把 68×28 的胶囊误判成面板态。首次启动默认位用可用区计算，修掉「忽略显示器原点落进多屏缝隙」与「贴 y=0 被压住」两个坑。新增 `%LOCALAPPDATA%\Bead\startup.log`（覆盖写 + panic 钩子 + 构建失败系统弹窗 + `webview_no_frontend` 标记）：release 无控制台，这是「托盘在但拿不到窗口」唯一的外部证据；**只记版本、显示器几何、窗口矩形与失败阶段，不记选中文本 / 剪贴板内容 / 密钥**。
- **D46** 历史回填门闩（2026-11-13，0.3.0）：`snapshot` 用 `history_previewed` 保证**每个展开会话只回填一次历史**，离开展开态（收起 / 胶囊 / 待展开）即复位。根因：清空只清文档、不清历史，同一会话里随后任何快照（聚焦卡片、改设置、退出编辑）都会用历史把刚清掉的文字填回来，看起来「只清掉了缩略图」。清空是显式动作，必须优先于空态回填。
- **D47** 缩略图归属（2026-11-13，0.3.0）：粘贴缩略图只在前端内存里，归属「粘贴当时那张卡的那段文本」；`web/paste-media.js` 的 `stalePasteLangs` 是纯函数守卫——卡片不存在（清空 / 移出语言池）或文本已变即过期，识别中（`pending`）保留，避免被同期翻译刷新误删。每次 `draw()`（含非展开态）先回收再渲染；清空时文字与缩略图一起清；回收必须显式 `revokeObjectURL`。OCR 完成后把归属文本改成识别结果，下一次快照文本不同即自然回收，不额外维护生命周期。
- **D48** OCR 方案提示（2026-11-13，0.3.0）：设置页不再把两个引擎摆成对等单选项——内置 PP-OCRv4 置顶并标「推荐」（自带插件、离线、更稳），系统 OCR 标红「体验不佳」并建议改用内置方案。状态区分不依赖颜色：推荐/警告用不同徽标文字、选中用实边框 + 底色 + 「✓ 已选」文字，radio 仅视觉隐藏但保留可聚焦与方向键切换。默认选择仍由用户设置决定，**不替用户改选**。

- **D49** GitHub / Gitee 同步发布（2026-11-21）：GitHub Release 是唯一产物真源——`release-windows.yml` 构建并上传后，新增 `sync-gitee` job 调 `scripts/sync-gitee-release.ps1`，把同一批附件（文件名与字节都不动，故 SHA256SUMS 在两个平台同时成立）镜像到 `gitee.com/KrisShin/Bead` 的同名 release。**Gitee 侧不重复构建**：重跑一次构建可能因依赖漂移产出不同字节，校验值立刻对不上。脚本四条硬约束：① **只留最新版**——`-PruneOld`（CI 默认开）同步完成后清掉所有旧 `v*` release 的附件，release 页与更新说明保留作变更记录；动机是把用户摁在最新版上，用户拿旧版报的 bug 属于纯损耗。清理有三道闸：保留版本必须已存在且有附件才动手（否则会出现「旧的全删、新的没传」）、本次有任一同版本失败就跳过清理、`ocr-v*` 这类资源发布永不参与清理（它是已装用户下载模型的备源）。② **幂等**，Gitee 已有该 tag 的 release 时整条跳过，只有本次发布才补缺失附件并更新标题正文。③ 上传后按「文件名 + 字节数」复核，不一致删掉重传，避免用户下到半包。④ tag 在 Gitee 缺失时，用 GitHub 上该 tag 解析出的 commit SHA 作 `target_commitish`，让 Gitee 建在同一个提交上，而不是拿 `main` 头凑一个。保留版本取「Gitee 上最高的 `v*`」而不是「本次发布的 tag」——给老分支发补丁版时，后者会把主线最新版误清。补跑走独立工作流 `sync-gitee.yml`；**不得**在 `release-windows.yml` 上 `workflow_dispatch` 回填——那会重跑 `tauri build` 并 `--clobber` 覆盖旧 tag 的安装包。⑤ **先同步 refs，再建 release**：0.3.3 首次实跑时 `POST /releases` 返回 400「创建标签失败」——当时只推了 tag、Gitee 的 `main` 停在上一版，建 release 会隐式建 tag 而 tag 无处可指。现在脚本第一件事是把**全部分支 + 本次 tag** 用私人令牌走 HTTPS `git push` 到 Gitee（幂等），建 release 只是随后的动作；分支一起推，Gitee 仓库的源码与 README 也随之追平，不会出现「tag 是新的、main 是旧的」。Gitee 上有本地没见过的提交时 git 会拒推，脚本明确报错并提示 `-ForceRefs`，不静默覆盖。镜像 job 因此必须 `fetch-depth: 0`（浅克隆缺历史对象推不动），且 checkout 默认分支而非 tag——脚本不是产物，锁在 tag 上会出现「脚本有 bug 就得再打一个版本」的死结。

- **D50** 在线朗读源链（2026-12-04，P0）：Google `translate_tts` 在本机网络已连接超时，在线兜底改为**百度 `gettts` 优先、Google 兜底**。路由：zh/en/ja/ko → 百度，其余池内语言 → Google；单块上限百度 400 / Google 200，回退时链内再切；每源失败重试 1 次（4xx / 超长 / 语言不支持不重试）；超时百度 8s、Google 2.5s、整次朗读总预算 20s；HTTP 解析 IPv4 优先（百度域名先返回的 IPv6 在本机 TCP 不可达，默认顺序会先卡满超时）。拼接时第 2 块起剥 ID3；缓存 50MB 上限、按 mtime 淘汰；在线音频缓存键不含 rate。**Google 不重试，传输层失败后冷却 10 分钟；错误文本不含 URL 与卡片原文**。两个源均为非官方、无授权端点，失败必须给可操作提示。**探针证据**：百度单语联网测试 0.45s；默认链 zh/en/ja/ko 四语合计 1.19s 全部返回非空 MP3；540 字符长音频 ffprobe 52.99s、ffmpeg 解码退出码 0、ffplay 2s 播放退出码 0；Google 仍不可达。文档同步 `docs/tts-design.md` §1.2.1。

- **D51** 界面语言（2026-12-04，0.3.5）：设置新增 `ui_language`（`auto` / `zh` / `en`，默认 `auto`）。前端 `web/i18n.js` 负责解析系统语言与翻译 chrome；`auto` 读 `navigator.language`，非中文回落英文。Rust 只持久化白名单值，诊断文案（OCR/划词/朗读错误）暂不翻译。面板标题固定为 `Bead · TopUtils`，不随语言变化。
- **D52** identifier 与数据目录（2026-12-04，0.3.5）：`dev.bead.app` 以 `.app` 结尾会触发 Tauri 打包警告，改为 `top.toputils.bead`。旧目录存在 `settings.json` / `history.json` / `ocr` 时继续沿用旧目录，避免升级后设置、历史与 OCR 资产“消失”；新用户使用新目录。`legacy_data_dir` 有单测。

- **D53** 朗读改为纯本地（2026-12-04，业主指令）：只使用系统已安装的语音包；没有对应音色的卡片**不显示朗读按钮**，`speak_card` / `speak_text` 对该语言直接返回 `unavailable`，不再回退到百度/Google。`SpeechService` 移除在线 manager；`bead-providers` 的在线 TTS 代码保留并有测试，但主程序不再装配。设置页隐私文案改为“朗读只使用本机语音包，不联网”。
- **D54** OCR 清单 v2 与多语言包（2026-12-04，0.4.0）：资产分三层——`runtime`（onnxruntime）、`shared`（det + cls）、`packs`（每种/组语言一个 rec）。语言包：`cjk`（中英日繁）、`zh_en`（旧 v4 兼容）、`ko`、`latin`（德法西葡意印尼荷土越）、`eslav`（俄乌）、`arabic`、`thai`。下载器只拉“运行时 + 共享 + 勾选包”；已安装目录直接补装，不重复下载。引擎按卡语言选包，未装则回退系统 OCR。v5 rec 模型已镜像到 ModelScope `KrisShin/Bead-OCR`（master `24a00ca`，LFS），清单首源为自有仓库，RapidOCR `v3.10.0` 保留兜底；SHA256 固定，模型内嵌 `character` 字典。实测：v5 cjk 识别截图中的中/英/日文本；latin 包识别 `Benutzerhandbuch` / `Guten Morgen` 正确；cjk 从自有仓库下载 41MB、8.18s 通过。

- **D55** macOS M1 预览（2026-12-04）：OCR 运行时改为平台数组（windows-x64 dll / macos-arm64 dylib），模型与清单已上传 ModelScope（master 5ca5f94）；mac 剪贴板图片走 Tauri clipboard-manager（arboard RGBA→BGRA），本地朗读用 `say -v ?` / `say -f`，系统 OCR 在 M1 返回 None 并在 UI 置灰，划词与快捷键继续明确不可用；Accessory 策略隐藏 Dock、托盘用模板图标、启动日志落 `~/Library/Logs/Bead`。CI 增加 macos-14 `cargo check -p bead --all-targets`。**本机无 mac，运行时未验证。**
- **D56** macOS Intel 运行时（2026-12-04，M2）：ONNX Runtime 从 1.24 起不再发布 macOS x86_64，Intel Mac 最后一个版本是 1.23.2（PyPI wheel `macosx_13_0_x86_64`，dylib 30,819,512 B，SHA256 `41e7960e…`）。因此清单新增 `macos-x86_64` 层，资产名 `libonnxruntime-x86_64.dylib`（与 arm64 的 `libonnxruntime.dylib` 分名，避免互相覆盖）；`ort` 的 api 特性从 `api-31` 降到 `api-23` 以通过运行时版本检查。**验证**：Windows 上用 1.23 编译的代码加载 1.31.1 dll，`latin` 包识别 `Benutzerhandbuch` / `Guten Morgen` 正确（api 向下兼容成立）。macOS x64 本机无法运行验证。
- **D57** macOS 快捷键取词（2026-12-04，M2）：Carbon `RegisterEventHotKey` 注册全局热键（无需输入监控权限），回调在主线程事件循环里执行、立即转后台线程；选区优先读 AX `AXSelectedText`（不碰剪贴板），目标控件不暴露 AX 文本时回退模拟 Cmd+C 并恢复原剪贴板。未授予辅助功能权限时 `AXIsProcessTrusted` 为假，`capture_and_translate` 直接放弃（不产生半个按键），设置页显示权限提示，用户主动开启划词时打开「隐私与安全性 → 辅助功能」。自动选区图标（鼠标抬起触发的小按钮）不在本阶段，设置页把图标能力标为不可用。Linux 不注册全局热键，开关整体禁用。
- **D58** Linux M1 预览（2026-12-04）：清单新增 `linux-x64` 层 `libonnxruntime.so`（PyPI manylinux_2_28 wheel，29,352,200 B，SHA256 `fc44112f…`）；剪贴板图片读图与内置 OCR 接入（arboard），系统 OCR 未接入；本地朗读、全局热键/划词未接入，设置页置灰；托盘初始化失败改为记日志继续运行（Linux 缺 appindicator 时不再整机启动失败）；启动日志落 `$XDG_STATE_HOME/Bead`。CI 增加 ubuntu-24.04 job（webkit2gtk-4.1 / gtk3 / appindicator）。**本机无 Linux，运行时未验证。**
- **D59** 0.4.0 预览发布（2026-12-04）：GitHub Release `v0.4.0` 标记为 prerelease，Windows 用 `release-windows.yml` 产 NSIS，macOS 用新增的 `release-macos.yml` 在 `macos-15` / `macos-15-intel` 上各产一份未签名 dmg 与 app.zip；校验和按平台命名（Windows `SHA256SUMS`，macOS `SHA256SUMS-macos-<arch>`），不互相覆盖。**预览版不镜像 Gitee**：`sync-gitee` job 对 `prerelease` 跳过，Gitee 只保留最新正式版。CI 基线（run 47293285315）：bead-core / vitest / Linux `cargo check --all-targets` / macOS `cargo check` + `cargo build`（链接）全绿；macOS/Linux 运行时手感仍未实机验证。

## Facts (Stage 1 实测 / 查证)

- 2026-11-05 本机网络实测：`translate.googleapis.com/translate_a/single` **超时不可达**；`libretranslate.com/translate` 返回 Cloudflare HTML 挑战页不可用；`api.mymemory.translated.net/get` **零密钥可用**（`你好世界` → `Hello world`）；`cn.bing.com/translator` / `ttranslatev3` / `fanyi.youdao.com` / `fanyi.baidu.com` 均 200；`open.bigmodel.cn/api/paas/v4/chat/completions` 返回 401（可达、需 key）；`api-free.deepl.com` 返回 403（需 key）。**结论：国内网络下「零配置且稳定」的翻译源不成立，免 key 源只能作为尽力而为的默认，稳定源必须用户自备免费 key。**
- 2026-12-04 在线朗读端点复测：`translate.googleapis.com/translate_tts` 连接超时 21s、`translate.google.com` 6s 超时；`fanyi.baidu.com/gettts` HTTP 200 / `audio/mpeg` / en 0.3–1s，仅 zh/en/jp/kor，1000 字符可用、2000 字符空 body；`dict.youdao.com/dictvoice` 只适合单词/短词组，`Benutzerhandbuch` 返回 500；Sogou 端点 302 失效；Edge TTS voices 列表 200，但 WSS 带 Sec-MS-GEC 仍 403；StreamElements 仅英语白名单音色可用；腾讯旧 TTS 域名 DNS 失败；SiliconFlow/腾讯云/阿里/火山 TTS 端点可达但需 key；OpenAI TTS 超时。**结论：当前网络可用且零密钥的在线朗读源只有百度四语；其余语言保留 Google 冷却兜底与系统语音包引导，全语种需用户自带 key 的云 TTS。**
- 本机 SAPI 实测（2026-12-04）：仅 `Microsoft Huihui Desktop` zh-CN 与 `Microsoft Zira Desktop` en-US，无 de/ja/ko；德语卡片在未装德语语音包时只能走在线源。
- 免费额度公开口径（2026，非厂商承诺）：腾讯翻译君 500 万字符/月、火山翻译 200 万/月、阿里翻译 100 万/月、百度标准版 5 万/月（高级版 100 万/月）、有道新用户 50 元体验金、DeepL Free 50 万字符/月、智谱 GLM-4.7-Flash **输入输出全免费 / 200K 上下文 / 仅 1 并发 / 需中国手机号注册 / OpenAI 兼容**。
- Tauri v2 用系统 WebView（Win WebView2 / macOS WKWebView / Linux WebKitGTK 4.1），产物 8–15MB、空闲内存 30–40MB；Linux 需 `libwebkit2gtk-4.1-dev`，发行版间 4.0/4.1 ABI 不兼容是已知坑。
- **Tauri v2 Wayland 硬限制（tauri-apps/tauri#14913，2026-02 提出、仍未关闭）**：`Window::set_position` 与 `always_on_top` 在 Wayland 下**静默 no-op**，连窗口初始位置都不生效。这是 xdg-shell 协议的设计而非框架 bug；GNOME 下可借合成器自己的窗口菜单让用户手动置顶（`tauri-plugin-window-manager` 有此能力），但位置仍无解。纯 Rust 自绘（winit/xdg-shell）同样受限，只有 `wlr-layer-shell` 能在 wlroots 系合成器（Sway/Hyprland）实现边缘吸附，GNOME 不支持。**结论：Linux Wayland 上「胶囊吸附边缘」两方案都要降级，与 UI 框架无关。**
- 硅基流动 `https://api.siliconflow.cn/v1` OpenAI 兼容，免费层 1000 RPM / 50K TPM、9B 以下模型永久免费、新用户 2000 万 token；智谱 `https://open.bigmodel.cn/api/paas/v4`。实测两家 `/v1/models` 与 completions **无 key 均返回 401**，故模型清单与免费模型 ID 需用户填入 key 后由 app 运行时探测，不能写死。
- Slint 为 GPLv3 / 商业双授权，体积约 5–9MB；egui 更小但中文 IME、圆角/模糊/富文本编辑支持弱。
- **签名与开源正交（2026）**：开源不豁免 Windows SmartScreen，也不豁免 macOS Gatekeeper。Windows 有 SignPath Foundation 免费 OSS 证书但需审核、发布者名显示基金会；macOS **无免费路线**（Apple Developer $99/年 + 公证）；Linux 无强制签名。zip 便携不绕过 SmartScreen（Mark-of-the-Web 会传递）。
- **误报判毒**：主要触发点是 onefile 运行时自解压到 `%TEMP%`、UPX 加壳、以及 PyInstaller 预编译 bootloader 的已知指纹（onefile 误报率实测约为 onedir 的 3–5 倍）。Tauri 产出的是普通原生 PE，无自解压、无加壳；「不做单文件 + 目录形态」进一步降低误报，方向正确。
- **竞品定位（2026-11-05 查证）**：Pot `pot-app/pot-desktop` **19,340★**、GPL-3.0、**Tauri + Rust**、同赛道且已于 2026-07 归档停更；Easydict **15,207★**、Swift、仅 macOS；Crow Translate 1,963★；krisir/floattrans 40★。这些工具的「并排」是**多引擎**（同一目标语言比服务商），不是**多语言**；「改一处其余语言同步」只存在于 Crowdin / Phrase / LexiSync / Framer 等**项目级本地化平台**。「桌面悬浮 + 多语言并排可编辑联动」是空位，D3 是唯一站得住的产品定位，README 首句须围绕它写。
- **命名排查**：`FloatTrans` / 中文「浮译」撞 krisir/floattrans；`Lilt` 撞 lilt.com 翻译公司与 LiLT 模型；`Perch` 撞 Perch AI、ConnectWise SIEM 与 pioneering.app 同气质桌面小工具；`Capsa` 撞 Colasoft Capsa 商业网络分析仪；`Verse` 撞 Epic Games 注册商标（USPTO 2023）；`Weft` / `Unison` / `Accord` / `Echo` / `Relay` 均有高星同名项目；`Wisp` 有 USPTO 注册商标。crates.io 上短单词几乎全被占，crate 名统一用 `bead-core` 规避。
- 本机：Windows，Python 3.13.14 / Node 22.22.2 / Rust 1.96.0 可用；`gh auth` 已登录 KrisShin（repo/workflow scope 齐全）。
- **OneCore 探针（2026-11-07，`demo/tts-probe`，`windows 0.62.2` WinRT 实测）**：`SpeechSynthesizer::AllVoices()` 仅枚举到 3 个音色且全是 zh-CN（Huihui / Yaoyao / Kangkang），`natural_count=0`；zh 28 字 `stream_ready_ms=80`、`audio/wav`、179,406 字节、读取与落盘成功；en / ja 均 `no_voice_for_language`。**结论：本机 OneCore 语种覆盖不如 SAPI，不接入主程序。**
- **SAPI 音色实测（2026-11-07，与 `speech_local.rs` 同一脚本）**：`Microsoft Huihui Desktop`(zh-CN)、`Microsoft Zira Desktop`(en-US)、`Microsoft Huihui` / `Kangkang` / `Yaoyao`(zh-CN)；**无 ja**。
- **在线朗读端点（2026-11-07 本机复测）**：`translate.googleapis.com/translate_tts` HTTP 200、`audio/mpeg`、9,216 字节、1,957ms。2026-11-05 的「不可达」结论已过期（仅指 `translate_a/single` 翻译端点，且当时为超时）。

## Assumptions

- **假设（未实机验证）**：`capsule_anchor` 越界回落、多显示器 / 混合 DPI 缩放下的锚点与面板 clamp 仅由单元测试覆盖（`geometry_tests`）；真实桌面若出现胶囊漂移或面板越出可用区，按缺陷处理。
- **假设（真机验证口径）**：2026-11-07 用户真机复验确认本轮效果良好——卡片拖拽换序、把手、关闭按钮、面板增删补间的观感均已通过；macOS / Linux 运行时仍只有 CI 保证可构建。
- **假设（授权与记录口径）**：MVP 后的提交由项目所有者直接落库，未逐条走事前确认；本文件按「既成事实 + 决策记录」归档，交互形态若需回退以用户判断为准。
- 其余暂无待确认项（Stage 1 盘问事项均已在 Decisions 定案）。

## Next action

本轮 0.3.0（D44–D48）已按功能点分批提交到 `dev`：设置页精简与划词图标合并、胶囊位置自愈与启动日志、历史回填门闩、粘贴缩略图归属、OCR 方案提示、版本号统一。发布流程按仓库现状执行：`dev` 合并 `main` → 打 `v0.3.0` → 建 Release 触发 `release-windows.yml`（**Windows-only**，产出 NSIS 安装器 + SHA256SUMS；工作流由 Release published 事件触发，不是 tag push，且文件必须在默认分支 `main` 上）。真机未验证项见 `.scratch/bead/STATUS.md` 十四。

Gitee 同步（D49）落地状态：① `GITEE_TOKEN` 已加入仓库 Secrets；② **端到端已跑通**——0.3.3 首跑在 Gitee 侧 400「创建标签失败」（顺序错），修复后 0.3.4 的 `release` 事件全绿（构建 10m17s + 镜像 40s，run 44873020104），两平台 SHA256SUMS 一致、旧版附件被清、`ocr-v1.0.0` 未动；③ 回填 v0.1.0–v0.3.2 走 `sync-gitee.yml`（prune 默认开）或本地 `.\scripts\sync-gitee-release.ps1 -All -PruneOld -GiteeToken <token>`——回填只为保留变更记录，附件随即被清理，Gitee 上始终只有最新版可下载。

## 文档地图

- `Agents.md` — 绝对规范、改动分级、不可动清单（每次动手前读）
- `docs/README.md` — 调研文档索引与「非执行依据」声明
- `docs/competitive-landscape.md` / `naming.md` / `translation-providers.md` / `platform-constraints.md` — 立项期查证
- `.scratch/bead/SPEC.md` — 已批准规格（78 条用户故事）
- `.scratch/bead/TICKETS.md` — 工单与 Frontier
- `.scratch/bead/STATE.md` — 本文件，只记决策/假设/基线
- `.scratch/bead/STATUS.md` — 实施现状快照（当前阶段、测试基线、已验证/未验证项，非执行依据）

## Later

- ~~GitHub 远端仓库创建与推送~~ → 已完成，见 D20（`KrisShin/Bead`，public，main）
- 后续可考虑：翻译历史、术语表、OCR 截图翻译、离线模型
- 旧目录 `C:/Users/HP/WorkSpace/FloatTrans` 与 `C:/Users/HP/WorkSpace/WorkBuddy/FloatTrans` 因 Windows 句柄占用未能删除，待关闭 WorkBuddy 与预览面板后手动清理（内容已完整拷贝到 Bead）
- README.md 已在收尾阶段创建（`fa4ea18`），首句围绕「一次输入多语言并排、改任一语言其余自动同步」，并说明未签名与各平台首次运行放行方式；MVP 后补充了一键打包（`build.ps1`）说明

## Close

- **Shipped**: —
- **Left out**: —
- **Next session needs**: —
- **Verify**: —
