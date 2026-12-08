# Bead 0.4 实施计划与清单

> 状态：**草案，待业主确认后执行**。本文件是执行清单，不是已批准规格；冲突时以 `SPEC.md`、`TICKETS.md` 与代码测试为准。
>
> 基线：`0.3.4` / `main` / Windows-only 发布；本机 Windows x64，无 macOS 真机。
>
> 所有改动按 `AGENTS.md` 分级：未指定一律 **L3**，执行前需确认。每轮只做一件事，提交只用本地 git 账号（`Kris <KrisShin5014@outlook.com>`），**不加任何 AI 协作者 trailer**。

---

## 0. 范围与原则

### 0.1 本计划覆盖

| 编号 | 工作流 | 优先级 | 依赖 |
|---|---|---|---|
| P0 | 在线朗读接口修复与增强 | P0（当前实网已失效） | 无 |
| P1 | OCR 多语言 + 运行时/语言包分开下载 | P1 | 无（与 P0 独立） |
| P2 | macOS 适配，先发布预览版再按反馈迭代 | P2 | P1 的运行时分包设计（mac 需要 dylib 资产） |

### 0.2 明确不做

- 不做代码签名、不接 macOS 公证、CI 不加签名 secrets（D15）。
- 不做单文件 exe、不用 UPX、不做自解压。
- 不做截图/截屏 OCR，只保留“用户已复制到剪贴板的图片”这一条入口。
- 不注册任何剪贴板监听器；划词仍由用户显式开启。
- 不自动下载/安装更新；更新检查只比较与提示。
- 不为 TTS 增加用户可见的“引擎选择”开关。
- 不在本轮做逐句高亮、朗读队列、账号/云同步。

### 0.3 门禁

1. **P0/P1/P2 各自开工前**：给出改动点、影响面、风险、验证方式，等确认。
2. **涉及未知 API 或平台能力**：先在 `demo/` 做独立探针，探针产物不进检索范围。
3. **不提交红灯**：`cargo test` + `npm test` 全绿才提交。
4. **提交粒度**：一条提交只做一件事；正文写决策/假设，附 `Verified: <命令> — <真实输出>`。
5. **发布**：完整 `tauri build`、四平台发版、安装/卸载测试必须单独获得授权；日常只用 `cargo check` / `cargo test`。

### 0.4 验证基线（开工前先跑一次并记录）

```bash
cargo test --manifest-path bead-core/Cargo.toml
cargo test --manifest-path bead-providers/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npm test
```

记录真实通过数，作为后续每张工单的对比基线。

---

## 1. 总览与执行顺序

```
P0 在线朗读（1 轮）
      │
      ├── P1-A 模型探针（1 轮，demo/）
      │        │
      │        └── P1-B manifest v2 + 下载器 + 引擎（2–3 轮）
      │                     │
      │                     └── P1-C 语言路由 + 设置页 UI（1 轮）
      │                                  │
      └──────────────────────────────────┴── P2-A macOS CI + M1（2 轮）
                                                     │
                                                     └── P2-B macOS 预览发布 + 反馈模板（1 轮）
                                                                │
                                                                └── P2-C 划词（等反馈后再排期）
```

**建议先做 P0**：它是当前网络下已经坏掉的功能，改动最小、用户可感知最强。P1 与 P2 都需要先改 manifest/运行时资产，适合连做。

---

## 2. P0 — 在线朗读接口

> **状态（2026-12-04）**：P0 已实现、默认测试与联网机械校验通过，并已本地提交 `325ead5`（未推送）。
> 百度/默认链 zh/en/ja/ko 联网通过（1.19s）；540 字符长文本经切块后 ffprobe 可解码（52.99s，ffmpeg 退出码 0），ffplay 实际播放 2s 退出码 0。
> **P0 完成定义**：代码、自动测试、联网机械校验、本地提交。剩余两项——人耳听感、快速连点观感——
> 依赖业主本机操作，代理无法代验；Google 源在可访问网络下另行验证。
> **2026-12-04 补丁**：Google 不可达时错误不再回显原文/URL，传输层失败后冷却 10 分钟且不重试；
> 非中英日韩语言在冷却期内立即返回可操作提示，不再重复等超时。

### 2.1 目标

- 本机网络下，英语/日语/韩语卡片点朗读能真正出声，而不是等 2.5s 后报错。
- 在线源失败时有明确、可操作的提示，不再“看起来能点、点了就失败”。
- 长文本不截断、不拼接出爆音；缓存不无限增长。
- 不新增用户可见的引擎开关。

### 2.2 现状与实测

| 事实 | 位置/数据 |
|---|---|
| 唯一在线源是 Google `translate_tts` | [google_tts.rs](../../bead-providers/src/google_tts.rs:45) |
| 本机实测 `translate.googleapis.com` 连接超时 21s | 2026-12-04 探针 |
| 本机 SAPI 只有 3 个 zh-CN 音色，无 en/ja | `docs/tts-design.md` §7.1 |
| 超时 2.5s，长块容易失败 | [google_tts.rs](../../bead-providers/src/google_tts.rs:24) |
| 分块串行请求，失败即整次失败 | [speech.rs](../../bead-core/src/speech.rs:91) |
| 百度 `gettts` 实测可用：zh/en/jp/kor，1000 字符内正常 | 2026-12-04 探针 |

### 2.3 设计

#### 2.3.1 在线源链

新增 `OnlineTtsChain`（放在 `src-tauri/src/main.rs` 或 `bead-providers`，推荐后者便于测试）：

1. 语言支持判断：
   - 百度：`zh` / `en` / `ja` / `ko`。
   - Google：其余语言兜底（即使当前网络不可达，保留给可访问网络）。
2. 同一语言块：先试百度；失败再试 Google；都失败返回 `SpeechError::OnlineFailed`。
3. 每个源内部重试 1 次（网络错误 / 5xx / 空 body），4xx 不重试。
4. 每个源返回的音频块做校验：非空、长度合理、Content-Type 不是 HTML（防止拿到错误页）。

#### 2.3.2 分块

- `OnlineTts` trait 增加默认方法：
  ```rust
  fn max_chunk_chars(&self, language: &Lang) -> usize { 200 }
  ```
- 百度源返回 400；Google 源返回 200。
- `SpeechManager` 用该值切块；链在回退到 Google 时，把 400 字符块再切成 ≤200 的子块，保证 Google 不拒收。
- 禁止静默截断；超长单句按现有 `hard_split` 硬切。

#### 2.3.3 超时与重试

- 单块超时 8s（百度 200 字符实测 0.3–1s，留尾抖动余量）。
- 单次朗读总预算 20s；超预算返回明确错误，不再无限等。
- 连接超时 3s（复用 `transport.rs` 的 `CONNECT_TIMEOUT` 思路）。

#### 2.3.4 音频拼接

- 多块 MP3 直接拼接前，剥掉第 2 块起的 ID3 头（`ID3` + 10 字节头 + tag size）。
- 纯函数 `strip_id3(bytes) -> &[u8]` 放 `bead-core`，单测覆盖。
- 首块保留 ID3；若首块无 ID3 不影响。

#### 2.3.5 缓存

- 缓存目录仍是 `%TEMP%/bead-tts`（mac 上为系统临时目录）。
- 增加 50MB 上限：写入后按 mtime 从旧到新删除，直到总量 ≤ 上限。
- 缓存键保留 `backend` / `lang` / `text`；在线音频与 `rate` 无关，`SpeechProfile::online` 不再把 SAPI rate 放进键（避免改速后重复下载同一段音频）。
- 清理逻辑写成纯函数 `eviction_plan(entries, cap)`，便于单测。

#### 2.3.6 能力展示

- `speech_capabilities`：
  - 有本地音色 → `local`。
  - 无本地音色且语言在在线源支持列表 → `online`，reason 写“将使用在线朗读（文本会发送到在线服务）”。
  - 无本地音色且在线源也不支持 → `enabled: false`，reason 写“当前无可用朗读源；可在系统设置安装该语言语音包”。
- 在线失败时前端提示改为可操作文案：`在线朗读不可用（当前网络无法访问该服务）。可在系统设置安装该语言语音包后重试。`

### 2.4 步骤清单

- [x] **P0-1** 在 `bead-providers/src/baidu_tts.rs` 新增 `BaiduTts`：
  - [x] URL 构造：`https://fanyi.baidu.com/gettts?lan={code}&text={q}&spd=3&source=web`
  - [x] 语言映射：`zh→zh`、`en→en`、`ja→jp`、`ko→kor`
  - [x] 200 但 body 为空 → `OnlineFailed("在线朗读返回空音频")`
  - [x] 非 200 → 带状态码的错误
  - [x] 单次 >400 字符直接报错（调用方应先切块）
- [x] **P0-2** `bead-providers/src/lib.rs` 导出 `BaiduTts` 与链类型。
- [x] **P0-3** 新增 `OnlineTtsChain`：
  - [x] 按语言选择源顺序
  - [x] 源内重试 1 次
  - [x] 回退时按目标源上限再切块
  - [x] 记录最后一次错误，合并成可展示文案
- [x] **P0-4** `bead-core/src/speech.rs`：
  - [x] `OnlineTts` 增加 `max_chunk_chars`
  - [x] `SpeechManager` 使用该值切块
  - [x] 拼接时剥后续块 ID3
  - [x] `SpeechProfile::online` 缓存键去掉 rate
  - [x] 缓存 50MB 上限与 `eviction_plan`
- [x] **P0-5** `src-tauri/src/main.rs`：
  - [x] `GoogleTtsOnline` 换成 `OnlineTtsChain`
  - [x] `speech_capabilities` 按在线源支持列表返回 `enabled/backend/reason`
  - [x] 在线失败文案改为可操作提示
- [x] **P0-6** `web/app.js`：
  - [x] 朗读按钮 disable 逻辑跟随新的 `enabled`
  - [x] 失败轻提示使用新文案（不新增弹窗）
- [x] **P0-7** 文档：
  - [x] `docs/tts-design.md` §1/§7.5 增加百度源与“在线源链”说明；删掉“只 Google”的过期表述
  - [x] `README.md` 朗读条目补一句“国内网络优先使用可达的在线源”
  - [x] `CHANGELOG.md` 0.4.0 记录

### 2.5 测试清单

纯逻辑（默认全绿，已实现并通过；测试名以代码为准，部分做了合并）：

- [x] `baidu_tts_builds_language_and_text_url`（fake transport 断言 URL）
- [x] `baidu_tts_maps_ja_to_jp_and_ko_to_kor`
- [x] `baidu_tts_rejects_overlong_text_instead_of_truncating`
- [x] `baidu_tts_treats_empty_200_as_failure`
- [x] `baidu_is_used_for_the_four_languages_it_covers`
- [x] `a_failed_baidu_request_falls_back_to_google_after_one_retry`
- [x] `a_baidu_sized_chunk_is_resplit_before_google`
- [x] `all_sources_failing_reports_both_errors`
- [x] `later_chunks_do_not_repeat_the_id3_header`
- [x] `chunk_limit_follows_the_source_that_would_serve_the_language`
- [x] `cache_eviction_keeps_total_under_the_cap_and_keeps_the_new_file`
- [x] `a_long_request_stops_at_the_total_budget`
- [x] `an_unreachable_online_source_suggests_installing_a_system_voice`

联网自测（`#[ignore]`，需显式运行）：

- [x] `baidu_tts_reaches_the_live_endpoint`：0.45s，返回非空 MP3
- [x] `the_default_chain_reaches_a_live_source`：zh/en/ja/ko 四语 1.19s 全部成功
- [x] `a_long_live_request_produces_a_decodable_stream`：540 字符切两块，ffprobe 可解码、52.99s
- [ ] `google_tts_reaches_the_live_endpoint`：本机网络仍不可达，留待可访问网络验证

手工听感（需业主本机验收；代理只能做机械校验）：

- [ ] 英语卡 / 日语卡：点朗读出声、再点停止 —— 需人耳
- [x] 长文本（>500 字符）：不截断、可连续解码 —— 540 字符经 `SpeechManager` 切两块，ffmpeg 解码退出码 0
- [x] 断网 / 无源：给出可操作提示，不静默 —— `speech_error_message` 单测覆盖
- [ ] 快速连点两张卡：不叠音 —— 现有 ticket latest-wins 逻辑未改动，需本机操作验收

### 2.6 风险与回滚

| 风险 | 处理 |
|---|---|
| 百度 `gettts` 是非官方端点，可能变更/限流 | 保留 Google 兜底；端点变化时只改一个 provider；失败提示不静默 |
| 百度对某些 UA/Referer 拒绝 | 探针已用普通 UA 通过；实现里固定 UA + Referer，失败可回退 |
| 长文本多块导致总耗时变长 | 总预算 20s；超过即报错；后续可考虑并发取块 |
| 改动 `SpeechProfile` 缓存键导致旧缓存未命中 | 旧文件按 LRU 自然淘汰，不影响正确性 |
| 文档与实现不一致 | 提交前同步 `tts-design.md` / README |

**回滚**：P0 是独立提交；回滚只需还原 `baidu_tts.rs`、`OnlineTtsChain`、`speech.rs` 的切块/缓存改动与 `main.rs` 的装配。

---

## 3. P1 — OCR 多语言与运行时/语言包分开下载

> **状态（2026-12-04）**：清单 v2、运行时/共享/语言包三层、分包下载与删除、按卡片语言路由、
> 设置页勾选 UI、v1 迁移与测试已完成。cjk 包联网下载自测 41MB / 11.87s 通过；
> v5 cjk 识别截图中的中/英/日文本，latin 包识别 `Benutzerhandbuch` / `Guten Morgen` 正确。
> 模型已镜像到 ModelScope `KrisShin/Bead-OCR`（master `24a00ca`），清单首源为自有仓库；RapidOCR `v3.10.0` 保留兜底，SHA256 固定。

### 3.1 目标

- 内置 OCR 覆盖语言池里的主要语言：中文（简/繁）、英语、日语、韩语、拉丁语系、俄语、阿拉伯语、泰语。
- 运行时（onnxruntime）与模型包分开下载：运行时只下一次；语言包按需勾选。
- 卡片粘贴图片按卡片语言选择识别包；未安装时明确提示，不静默。
- 旧版已安装的 `1.0.0` 资产可平滑迁移或清理。
- 默认只装 `cjk` 包，包体可控；全装仍可接受（<100MB）。

### 3.2 模型候选（必须先探针）

| 包 id | 覆盖语言 | 候选模型 | 约大小 | 备注 |
|---|---|---|---|---|
| `cjk` | zh、zh-Hant、en、ja | `PP-OCRv5_mobile_rec` | 16MB | 替代现有 `ch_PP-OCRv4_rec`（10.9MB），需对比精度 |
| `ko` | ko | `korean_PP-OCRv5_mobile_rec` | 14MB | |
| `latin` | fr、de、es、pt、it、id、nl、tr、vi、en | `latin_PP-OCRv5_mobile_rec` | 14MB | en 也可由 cjk 覆盖 |
| `cyrillic` | ru、uk | `eslav_PP-OCRv5_mobile_rec` 或 `cyrillic_PP-OCRv5_mobile_rec` | 7.7–14MB | 二选一，按探针精度 |
| `arabic` | ar | `arabic_PP-OCRv5_mobile_rec` | 7.6MB | |
| `thai` | th | `th_PP-OCRv5_mobile_rec` | 7.5MB | |

共享资产：

| 资产 | 说明 |
|---|---|
| `det` | 继续用 `ch_PP-OCRv4_det_infer.onnx`（4.7MB）或升级 `PP-OCRv5_mobile_det`；探针对比 |
| `cls` | 继续用 `ch_ppocr_mobile_v2.0_cls_infer.onnx`（0.6MB） |
| runtime | Windows `onnxruntime.dll`；macOS `libonnxruntime.dylib`（arm64 / universal2） |

### 3.3 Manifest v2

```json
{
  "schema_version": 2,
  "version": "2.0.0",
  "engine": { "id": "ppocr-v5-mobile", "runtime": "onnxruntime", "runtime_version": "1.31.1" },
  "runtime": [
    { "platform": "windows", "arch": "x64", "files": ["onnxruntime.dll"], "total_size": 19288888 },
    { "platform": "macos", "arch": "arm64", "files": ["libonnxruntime.dylib"], "total_size": 0 }
  ],
  "shared": {
    "files": ["ch_PP-OCRv4_det_infer.onnx", "ch_ppocr_mobile_v2.0_cls_infer.onnx"],
    "total_size": 5331049
  },
  "packs": [
    {
      "id": "cjk",
      "name": "中日英繁",
      "languages": ["zh", "zh-Hant", "en", "ja"],
      "files": ["PP-OCRv5_mobile_rec.onnx"],
      "total_size": 16075000
    }
  ],
  "files": [
    {
      "name": "PP-OCRv5_mobile_rec.onnx",
      "kind": "rec",
      "size": 16075000,
      "sha256": "<64 hex>",
      "sources": ["https://modelscope.cn/...", "https://gitee.com/...", "https://github.com/..."],
      "dict": null
    }
  ]
}
```

规则：

- `schema_version: 2`；旧版应用解析失败会回落到编译期内置 v1 清单，继续用旧资产，不阻塞启动。
- 每个文件仍带 `size` + `sha256` + 多源；下载器逐文件校验。
- `dict` 可选：模型没有内嵌 `character` metadata 时，指向同包内的字典文件名（如 `ppocr_keys_cjk.txt`）。
- `runtime` 按 `platform + arch` 选择；找不到匹配项时内置 OCR 不可用，设置页置灰并写原因。
- `packs[].languages` 使用语言族（`zh-Hant` 可保留为特殊项；当前 `Lang` 只有基础码，路由时按 `zh` 处理）。

### 3.4 存储布局

```
<app_data>/ocr/
  installed.json                 # 各层已安装版本与文件清单
  runtime/<runtime-version>/     # onnxruntime.dll / .dylib
  shared/<shared-version>/       # det + cls
  packs/<pack-id>/<version>/     # rec + 可选 dict
```

- 运行时与模型包独立版本号：模型升级不重下运行时。
- `installed.json` 结构：
  ```json
  {
    "runtime": { "version": "1.31.1", "platform": "windows", "arch": "x64" },
    "shared": { "version": "2.0.0" },
    "packs": { "cjk": { "version": "2.0.0" } }
  }
  ```
- 状态读取只做尺寸检查；SHA256 在安装时逐文件校验（沿用现有策略）。
- 删除语言包只删 `packs/<id>`；删除全部才删根目录。

### 3.5 下载器

- [ ] `ocr/download.rs` 增加 `InstallPlan`：
  ```rust
  pub struct InstallPlan {
      pub assets: Vec<PlannedAsset>, // target path + expected size + sha256 + sources
      pub total: u64,
  }
  ```
- [ ] `install_plan(plan, report)`：已存在且大小/哈希正确的文件跳过；只下载缺失项。
- [ ] 进度事件增加 `pack: Option<String>`，设置页可按包显示。
- [ ] 先写 `.part` 再 rename；半截文件不计入已安装。
- [ ] 任一步失败不写 `installed.json` 对应条目；已下载的其他文件保留，重试可续。
- [ ] 运行时下载失败时，语言包可先装但引擎不可用；设置页明确“缺运行时”。

### 3.6 引擎

- [ ] `infer::Engine::load(runtime, shared_dir, rec_path, dict_path: Option<&Path>)`。
- [ ] `RUNTIME_NAME` 按平台：Windows `onnxruntime.dll`，macOS `libonnxruntime.dylib`。
- [ ] 字典优先读 ONNX metadata `character`；没有则读外部 `dict` 文件（每行一个字符）。
- [ ] `Manager` 持有：
  ```rust
  struct Manager {
      runtime: Mutex<Option<PathBuf>>,
      shared: Mutex<Option<PathBuf>>,
      installed: Mutex<InstalledState>,
      engines: Mutex<HashMap<String, Arc<Engine>>>, // pack id → engine
      last_used: Mutex<Instant>,
      ...
  }
  ```
- [ ] `recognize(image, language)`：
  - 解析 `pack_id`；未安装 → `None` + 记录原因 `pack_missing:<id>`。
  - 只加载共享 det/cls 一次；rec 按包加载。
  - 同时最多保留 2 个 rec 会话；超过按最久未用卸载。
  - 空闲 5 分钟卸载全部会话；runtime 与 Environment 保留。
- [ ] `remove_pack(id)`：卸载对应会话、删目录、更新 `installed.json`；其他包不受影响。
- [ ] `remove_all()`：卸载全部、删根目录。

### 3.7 语言路由

- [ ] 新增纯函数（放 `src-tauri/src/ocr/mod.rs` 或 `bead-core`，便于测试）：
  ```rust
  pub fn pack_for_language(language: &str) -> Option<&'static str>;
  ```
- [ ] 映射：
  | 语言族 | 包 |
  |---|---|
  | zh、en、ja | cjk |
  | ko | ko |
  | fr、de、es、pt、it、id、nl、tr、vi | latin |
  | ru、uk | cyrillic |
  | ar | arabic |
  | th | thai |
  | 其他 | None |
- [ ] `main.rs::ocr_clipboard_image_for_lang`：删除硬编码 `zh/en`，改用 `pack_for_language`；未安装对应包返回 `None`（前端行为不变，设置页给出提示）。
- [ ] 热键/无语言路径 `recognize_clipboard_text(app, None)`：
  - 优先 `cjk`（已安装时）；
  - 否则第一个已安装包；
  - 都没有则系统 OCR；仍没有则放弃。
  - 识别后仍由现有 `HeuristicDetector` 决定翻译源语言，不改这条链路。

### 3.8 设置页 UI

- [ ] `SettingsView` 增加：
  ```rust
  ocr_runtime_installed: bool,
  ocr_runtime_size: u64,
  ocr_shared_installed: bool,
  ocr_shared_size: u64,
  ocr_packs: Vec<OcrPackView>, // { id, name, languages, installed, size, version }
  ```
- [ ] 设置页结构（沿用现有 OCR 区块，不新建面板）：
  1. 引擎选择：内置（推荐）/ 系统。
  2. 运行时状态：未安装 → “需先下载运行时（约 X MB）”；已安装 → 版本。
  3. 语言包列表：每行 checkbox + 语言名 + 体积 + 已安装/未安装；底部“安装所选（共 X MB）”“删除所选”。
  4. 进度条：显示当前文件与包名。
  5. 错误：内联显示，不弹提示。
- [ ] 默认勾选 `cjk`；其他包默认不勾。
- [ ] 已安装包可单独删除；运行时/共享模型在“删除全部”时才删。
- [ ] 平台能力：
  - Windows：系统 OCR 可选；内置可选。
  - macOS M1：系统 OCR 置灰，文案“当前平台未接入系统 OCR”；内置可用（需装 dylib）。
- [ ] 文案不再写死“PP-OCRv4”，改为“内置 PP-OCR（按语言包）”。

### 3.9 迁移与兼容

- [ ] 启动时读取旧布局 `<app_data>/ocr/1.0.0/`：
  - 若存在且新布局没有可用包，提供一次性“迁移”：把 det/cls/runtime 复制到新布局，rec 映射为 `cjk`（旧模型只覆盖 zh/en）。
  - 迁移失败不阻塞启动；旧目录保留，设置页提示“可删除旧资产”。
- [ ] 旧 `settings.json` 的 `ocr_engine` 字段继续有效；新增语言包选择不需要新增设置字段（安装状态即选择）。
- [ ] 远端清单未发布 v2 时，使用内置 v2 清单；应用仍可安装。
- [ ] 旧版应用看到 v2 清单会解析失败并回落内置 v1，不影响旧用户。

### 3.10 步骤清单

**P1-A 模型探针（demo/）**

- [ ] 新建 `demo/ocr-multilang-probe/`（独立运行，不依赖主程序）。
- [ ] 输入候选 ONNX 路径，输出：
  - [ ] metadata 键列表，确认是否有 `character`
  - [ ] 输入名/形状、输出形状
  - [ ] 每模型在样例图上的识别文本与耗时
  - [ ] 与 `ch_PP-OCRv4_rec` 的精度对比（cjk 包）
- [ ] 样例图覆盖：中文简体、中文繁体、英文、日文、韩文、法文、俄文、阿拉伯文、泰文。
- [ ] 结论写入 `.scratch/bead/STATE.md`（决策 + 假设，不记进度）。
- [ ] 探针产物放 `demo/`，不进主程序构建。

**P1-B 资产与清单**

- [ ] 用 Paddle2ONNX 导出候选 rec 模型（记录命令与版本）。
- [ ] 确认 ONNX metadata 是否含 `character`；不含则同时生成 `dict` 文件。
- [ ] 计算 SHA256 与体积。
- [ ] 扩展 `scripts/ocr/publish-ocr-assets.ps1` 的 `catalog` 与 `bundles`，支持 v2 结构。
- [ ] 发布 `ocr-v2.0.0` 资产到 ModelScope / Gitee / GitHub 三源。
- [ ] 用 `scripts/ocr/verify-ocr-assets.ps1` 校验每个源可达、长度正确。
- [ ] 更新 `scripts/ocr/ocr-manifest.json` 与 `ocr-manifest.example.json`。

**P1-C 代码**

- [ ] `ocr/manifest.rs`：v2 解析/校验；运行时平台选择；`pack_for_language`；旧 v1 拒绝测试。
- [ ] `ocr/download.rs`：`InstallPlan` + 跳过已校验文件 + 进度含包名。
- [ ] `ocr/mod.rs`：新存储布局、`installed.json`、迁移、`remove_pack`、`remove_all`。
- [ ] `ocr/infer.rs`：平台 runtime 名、外部字典、按包加载。
- [ ] `main.rs`：StateView 字段、命令（安装/删除按包）、语言路由、能力判断。
- [ ] `settings.rs`：如需持久化“上次勾选的包”，新增 `ocr_selected_packs: Vec<String>`（默认 `["cjk"]`）；否则不加字段。
- [ ] `web/render.js` / `web/app.js`：语言包列表、勾选、安装/删除、进度、错误文案。
- [ ] `web/render.test.js`：新增 UI 快照/断言（不写死“PP-OCRv4”）。

**P1-D 文档与发布**

- [ ] `README.md` OCR 条目改为“多语言包、运行时与语言包分开下载”。
- [ ] `CHANGELOG.md` 0.4.0。
- [ ] `docs/tts-design.md` 不需改 OCR；如新增 OCR 设计说明，写进 `STATE.md` 决策，不新建文档。
- [ ] `AGENTS.md` 的 Out of Scope 含 OCR：**由业主本人修订**，代理不得改。

### 3.11 测试清单

- [ ] `manifest_v2_is_valid_and_lists_runtime_shared_and_packs`
- [ ] `manifest_v1_is_rejected_by_the_v2_parser`
- [ ] `runtime_asset_is_selected_by_platform_and_arch`
- [ ] `a_pack_covers_each_of_its_language_families`
- [ ] `pack_for_language_maps_every_pool_language`
- [ ] `unknown_language_has_no_pack`
- [ ] `install_plan_skips_files_that_already_match_size_and_hash`
- [ ] `a_failed_download_leaves_no_installed_marker`
- [ ] `empty_200_or_short_body_is_rejected`
- [ ] `installed_state_survives_restart_and_ignores_old_layout`
- [ ] `removing_one_pack_keeps_runtime_and_other_packs`
- [ ] `engine_loads_shared_det_cls_once_and_one_rec_per_pack`（用临时假文件测路径选择，不跑真模型）
- [ ] `idle_unload_drops_sessions_but_keeps_environment`
- [ ] 真模型自测（`#[ignore]`，需手动准备模型目录与样例图）：
  - [ ] `cjk_pack_recognizes_chinese_traditional_and_japanese`
  - [ ] `korean_pack_recognizes_korean`
  - [ ] `latin_pack_recognizes_french_and_german`
  - [ ] `cyrillic_pack_recognizes_russian`
  - [ ] `arabic_pack_recognizes_arabic`
  - [ ] `thai_pack_recognizes_thai`

### 3.12 风险

| 风险 | 处理 |
|---|---|
| 候选模型没有内嵌 `character` | 增加外部 `dict` 资产与引擎分支；探针先确认 |
| v5 在中文上不如 v4 | cjk 包保留 v4 rec，或按探针结果选 v4/v5；不盲换 |
| 语言包体积大、下载慢 | 默认只装 cjk；按包安装；多源回退 |
| 模型许可证/来源 | 只用 PaddleOCR Apache-2.0 官方模型自行导出；发布记录导出命令与哈希 |
| 旧布局并存 | 迁移 + 设置页提示；不自动删用户文件 |
| 系统 OCR 与内置包语言不一致 | 内置优先；未装包时回退系统 OCR；设置页写清 |
| 热键无语言路径误识别 | 默认 cjk；用户可在设置页看到已装包；后续可加语言检测 |

---

## 4. P2 — macOS 适配（先发布预览版，按反馈迭代）

### 4.1 发布策略（业主要求）

- 本机无 macOS 真机，**不把 macOS 写成“已支持”**；发布为 **预览版**，README、Release Notes、应用内设置页都要写明“未实机验证”。
- 先发布 M1（能启动、能翻译、能朗读、能 OCR），收集反馈后再做划词（M2）。
- 反馈入口：GitHub Issues 模板 `macOS 反馈`，要求附：
  - macOS 版本、芯片（Intel / Apple Silicon）
  - 应用版本、安装方式（dmg / zip）
  - 哪些功能可用/不可用
  - `~/Library/Logs/Bead/startup.log` 内容（不含文本/密钥）
- 预览期只发 GitHub，不同步 Gitee；验证稳定后再决定是否镜像。

### 4.2 M1 — 能启动、能用的最小闭环

> **进度（2026-12-04）**：M1 + M2 代码已落地：平台 runtime 分包（macOS arm64 / Intel x64、
> Linux x64 三套运行时）、剪贴板图片 OCR、`say` 本地朗读、Accessory/模板托盘、日志路径、
> Carbon 全局热键 + Accessibility 选区取词（Cmd+C 兜底）、macos-14 与 ubuntu-24.04 `cargo check`。
> 本机无 mac / Linux，尚未实机验证；自动选区图标、macOS 系统 OCR、预览发布工作流仍未做。
> Intel 运行时为 ONNX Runtime 1.23.2（上游最后一个 x86_64 版本），`ort` api 级别因此降到 23。

**构建与 CI**

- [ ] `.github/workflows/test.yml` 增加 macOS job：
  - [ ] `runs-on: macos-14`（Apple Silicon）
  - [ ] `cargo test --manifest-path bead-core/Cargo.toml`
  - [ ] `cargo test --manifest-path bead-providers/Cargo.toml`
  - [ ] `cargo check -p bead`（首次会暴露 mac 编译问题）
  - [ ] `npm ci && npm test`
- [ ] 新增 `.github/workflows/release-macos.yml`：
  - [ ] `release: published` 触发
  - [ ] `rustup target add x86_64-apple-darwin aarch64-apple-darwin`
  - [ ] `npm run tauri build -- --target universal-apple-darwin`（或先只 arm64）
  - [ ] 上传 `.dmg` / `.app.zip` / `SHA256SUMS-macos`
  - [ ] 无签名、无公证、无 secrets
- [ ] 处理 `SHA256SUMS` 冲突：Windows 与 macOS 各自上传 `SHA256SUMS-windows` / `SHA256SUMS-macos`，再由一个汇总 job 合并为 `SHA256SUMS`；或先各自命名，README 说明。

**运行时与核心功能**

- [ ] `startup.log` 路径：macOS 用 `~/Library/Logs/Bead/startup.log`；Windows 保持 `%LOCALAPPDATA%\Bead\startup.log`。
- [ ] 窗口：
  - [ ] 启动时 `app.set_activation_policy(ActivationPolicy::Accessory)`，隐藏 Dock 图标。
  - [ ] `always_on_top`、`visible_on_all_workspaces(true)`。
  - [ ] 托盘图标使用 template 模式（`icon_as_template(true)`），另做一张单色模板图。
  - [ ] 托盘菜单保留“显示 / 退出”（mac 上 Cmd+Q 在 Accessory 下不可用）。
- [ ] 剪贴板：
  - [ ] 文本读取沿用现有插件。
  - [ ] 图片读取：用 `tauri-plugin-clipboard-manager` 的 `read_image()`（内部 arboard）或直接依赖 arboard（已在依赖树，MIT/Apache-2.0，无新增编译单元）。
  - [ ] RGBA → BGRA 转换；尺寸上限沿用 `MAX_IMAGE_SIDE`。
  - [ ] `clipboard_has_image()` 在 mac 上用一次 `read_image` 的轻量探测；失败返回 false。
- [ ] OCR：
  - [ ] `ocr_bundled_supported` 改为“当前平台有对应 runtime 资产”。
  - [ ] `ocr_clipboard_image_for_lang` 不再 `#[cfg(windows)]` 限定。
  - [ ] `libonnxruntime.dylib` 资产与 `infer.rs` 平台名。
  - [ ] 系统 OCR 在 mac 上返回 `None`，设置页置灰并写原因。
- [ ] 本地朗读：
  - [ ] `speech_local::list_voices` mac 实现：`say -v ?` 解析 `Name  lang_REGION  # comment`。
  - [ ] `speak` mac 实现：`say -v <name> -r <wpm> -f <tempfile>`；kill 停止。
  - [ ] `rate_to_words_per_minute`（当前固定 1×，默认 175 wpm）。
  - [ ] `LocalPlayback` 复用现有 `Child` + 临时文件清理。
- [ ] 在线朗读：P0 的百度源在 mac 同样可用；Google 兜底。
- [ ] 划词：
  - [ ] M1 不实现；`anchor_gate` 保持 false；设置页写“macOS 划词适配中，快捷键取词暂不可用”（不得静默）。
- [ ] 自启动：`tauri-plugin-autostart` 在 mac 用 LaunchAgent；验证路径写入/移除。
- [ ] 打开链接：现有 `open` 分支已覆盖 mac。
- [ ] 构建脚本：新增 `scripts/build-macos.sh`（或 README 给出 `npm run tauri build` 命令）。

**M1 验收**

- [ ] 胶囊出现、悬停展开、多语言卡显示、翻译可用。
- [ ] 复制卡片、编辑联动、朗读（本地/在线）、OCR（内置 cjk 包）。
- [ ] 托盘显示/退出、开机自启开关。
- [ ] 设置页不出现“假开启”：系统 OCR、划词均明确不可用及原因。
- [ ] 未验证项写入 README 与 Release Notes：窗口手感、权限、TTS 听感、多显示器、Spaces。

### 4.3 M2 — 划词（等 M1 反馈后）

- [ ] 新建 `src-tauri/src/mac/`：
  - [ ] `ax.rs`：`AXUIElementCreateSystemWide`、`AXUIElementCopyAttributeValue`（`kAXFocusedUIElementAttribute`、`kAXSelectedTextAttribute`）、`AXUIElementSetMessagingTimeout`。
  - [ ] `permission.rs`：`AXIsProcessTrustedWithOptions`（带 prompt），设置页显示授权状态与跳转按钮。
  - [ ] `cg.rs`：`CGEventCreateKeyboardEvent` 模拟 Cmd+C；`CGEventPost`；剪贴板快照/还原。
  - [ ] `hotkey.rs`：Carbon `RegisterEventHotKey` + `InstallEventHandler`，复用现有热键解析。
  - [ ] `anchor.rs`：复用现有 anchor 窗口，mac 上 `focus: false`、`always_on_top`；按 AX bounds 定位。
- [ ] `bead-core::selection` 的纯逻辑复用；mac 只做平台适配。
- [ ] 失败/无权限时设置页写明确原因，不静默。
- [ ] 未签名风险：升级后辅助功能授权可能重置；README 写清如何重新授权。

### 4.4 M3 — 打磨（按反馈）

- [ ] 多显示器与菜单栏偏移。
- [ ] Spaces / 全屏应用行为。
- [ ] 托盘模板图标与菜单文案。
- [ ] dmg 首次运行 Gatekeeper 指引（未签名）。
- [ ] Apple Silicon / Intel 双架构验证。
- [ ] 反馈中高频问题修复。

### 4.5 风险

| 风险 | 处理 |
|---|---|
| 无真机，运行时问题只能靠用户反馈 | 预览版 + 诊断日志 + Issue 模板；不承诺“已支持” |
| 未签名导致 Gatekeeper 拦截 | README/Release Notes 写清放行方式；不接公证（D15） |
| 未签名导致辅助功能授权反复失效 | M2 前评估；README 明示；必要时建议用户固定安装路径 |
| `skipTaskbar` 在 mac 不生效 | 用 `ActivationPolicy::Accessory` |
| 托盘图标颜色不适配菜单栏 | 使用 template 图标 |
| macOS 上 `say` 音色缺失/名称差异 | 解析 `say -v ?`；缺音色时走在线；能力如实展示 |
| 通用二进制构建时间/体积 | 先 arm64 单架构，反馈需要再上 universal |
| Release assets 与 Gitee 同步冲突 | 预览期只发 GitHub；Gitee 同步脚本排除 mac 资产 |

---

## 5. 横向任务

### 5.1 文档

- [ ] `README.md`：朗读、OCR、macOS 状态、首次运行放行说明。
- [ ] `CHANGELOG.md`：0.4.0 分条记录。
- [ ] `docs/tts-design.md`：在线源链、缓存上限、超时/重试。
- [ ] `docs/platform-constraints.md`：macOS 预览状态与权限风险（作为调研留档更新）。
- [ ] `docs/README.md`：如新增文档，更新索引。
- [ ] `.scratch/bead/STATE.md`：只记决策、假设、基线；不记进度。
- [ ] `.scratch/bead/TICKETS.md`：如业主同意，把 P0/P1/P2 拆成 11–18 号工单。
- [ ] `AGENTS.md`：OCR Out of Scope 条目由业主本人修订，代理不改。

### 5.2 版本与发布

- [ ] 版本号统一为 `0.4.0`（`Cargo.toml`、`src-tauri/Cargo.toml`、`bead-core`、`bead-providers`、`package.json`、`tauri.conf.json`）。
- [ ] Windows 发布：沿用 `release-windows.yml`，确认 P0/P1 后出包。
- [ ] macOS 预览：新增 `release-macos.yml`，产物标注 `macOS preview (unsigned, untested)`。
- [ ] Gitee：预览期不同步 mac 资产；稳定后再评估。

### 5.3 提交规范（本次特别要求）

- 只用仓库本地账号：`git config --local user.name/user.email`。
- **不添加** `Co-Authored-By: Claude ...` 或任何 AI 署名。
- 每条提交正文写：改了什么 + 为什么现在改 + 影响面 + 验证结果 + “之前错在哪、现在为什么对”。
- 附 `Verified: <命令> — <真实输出>` trailer。
- 不推送；推送需单独授权。

---

## 6. 待业主决策

1. **P0 在线源**：是否接受百度 `gettts` 作为首选在线源（非官方端点）？还是只做 Google 重试/超时优化？
2. **P1 语言包范围**：第一版只上 `cjk` + `ko` + `latin`，还是连 `cyrillic` / `arabic` / `thai` 一起？
3. **默认包**：默认只装 `cjk` 是否可接受？旧用户升级后是否自动迁移 `zh_en` 为 `cjk`？
4. **P2 macOS**：预览版是否只发 GitHub、不同步 Gitee？首批只出 Apple Silicon 还是 universal？
5. **文档**：是否同意新增 `.scratch/bead/PLAN-0.4.md`（本文件）并把 P0/P1/P2 拆进 `TICKETS.md`？
6. **AGENTS.md**：OCR Out of Scope 条目是否由你修订为“剪贴板图片 OCR 在维护范围内”？

---

## 7. 附录 A — 关键文件索引

| 用途 | 文件 |
|---|---|
| OCR 清单/校验 | `src-tauri/src/ocr/manifest.rs` |
| OCR 下载器 | `src-tauri/src/ocr/download.rs` |
| OCR 调度/资产 | `src-tauri/src/ocr/mod.rs` |
| OCR 推理 | `src-tauri/src/ocr/infer.rs` |
| 剪贴板取图/系统 OCR | `src-tauri/src/clipboard_ocr.rs` |
| OCR 命令/路由 | `src-tauri/src/main.rs`（`ocr_clipboard_image_for_lang`、`recognize_clipboard_text`、StateView） |
| 在线 TTS | `bead-providers/src/google_tts.rs`、`bead-core/src/speech.rs` |
| 本地 TTS | `src-tauri/src/speech_local.rs` |
| 朗读状态机/命令 | `src-tauri/src/main.rs`（`SpeechService`、`speak_card`、`speech_capabilities`） |
| 设置结构 | `src-tauri/src/settings.rs` |
| 设置页渲染 | `web/render.js`、`web/app.js` |
| 资产发布脚本 | `scripts/ocr/publish-ocr-assets.ps1`、`scripts/ocr/verify-ocr-assets.ps1` |
| CI | `.github/workflows/test.yml`、`release-windows.yml`、`sync-gitee.yml` |
| Tauri 配置 | `src-tauri/tauri.conf.json` |

## 8. 附录 B — 命令速查

```bash
# 基线
cargo test --manifest-path bead-core/Cargo.toml
cargo test --manifest-path bead-providers/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npm test

# 单模块
cargo test -p bead-core speech
cargo test -p bead-providers google_tts
cargo test -p bead ocr

# 联网探针（示例，需显式运行）
cargo test -p bead-providers baidu_tts_reaches_the_live_endpoint -- --ignored --nocapture

# 模型探针
python demo/ocr-multilang-probe/probe.py --models <目录> --samples <目录>

# 构建（只在出包时）
npm run tauri build
```

## 9. 附录 C — 测试命名建议

按“一句可读的行为断言”命名，不写 `test_sync` / `test_boundary`：

- `baidu_tts_maps_ja_to_jp_instead_of_ja`
- `a_baidu_chunk_is_resplit_before_falling_back_to_google`
- `later_audio_chunks_never_keep_their_id3_header`
- `installing_only_the_cjk_pack_does_not_download_korean`
- `removing_a_pack_leaves_the_runtime_and_other_packs_untouched`
- `a_card_in_japanese_uses_the_cjk_pack`
- `a_card_in_russian_without_the_cyrillic_pack_falls_back_instead_of_failing_silently`
- `macos_without_accessibility_permission_reports_a_reason_instead_of_a_fake_enabled_state`

---

_本文件为 0.4 执行清单草案；确认后按 P0 → P1 → P2 推进。_
