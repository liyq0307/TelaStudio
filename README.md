# TELA Studio · MiniMax-H3 本地视频工作台

> 基于 [sfumato-ai/tela](https://github.com/sfumato-ai/tela) **纯净版**（纯 C++20 / CUDA 推理引擎）打造的 **Rust + Tauri 2** 原生桌面工作台。
> 直接驱动官方 `tela.exe` 与 tela 标准目录（`~/.tela/models`、`~/tela-output`、`~/.cache/tela`），不依赖 Python 运行时，也不依赖任何第三方整合包目录。

![创作台](docs/screenshots/studio.png)

---

## 1. 功能特性

### 创作台

默认单屏工作台，四个模式标签共用同一布局（左栏素材 + 提示词，右栏控制台 + 最近作品，`开始生成` 固定在底部生成条）：

| 模式 | 说明 |
|---|---|
| **图生视频** | 上传首帧图（或首尾帧），描述动作、镜头与氛围，生成带声音的视频 |
| **参考生视频** | 图片 / 视频 / 音频混搭作为参考素材，用 `<Picture 1>` / `<Video 1>` / `<Audio 1>` 标签指代；可直接新建参考预设 |
| **文生视频** | 无需上传素材，输入文字直接生成带声音的视频（AnyFlow 2.0） |
| **图像** | 两种方案一键切换：**Ideogram 4.6**（文生图 / 参考图改图，尺寸 1K–2K）与 **H3 超清**（6 步直出 4–16MP 大图）；左栏参考图 1–4 张（拖拽 / 多选）+ 画面描述（示例 / 清空 / 字数），右栏图像控制台（尺寸档随方案切换、数量 1–4、步数、种子、单图可选「锁定原背景」或「自由重绘」）与生成结果画廊 |

创作台控件：

- **方案选择**：每个模式内置多套加速方案（共 13 套，见[方案一览](#31-模式与方案)），卡片标注推荐理由与预估耗时。
- **参数**：步数、引导强度（CFG）、分辨率、时长、种子、音频、参考分辨率；画面规格 / 时长 / 种子 / 音频收在「高级参数」中，按需展开。
- **高级参数**：**长视频分窗**（窗口帧数 / 段间重叠帧数）与**视频续写**（选择已有视频作为续写起点）。
- **提示词辅助**：六段式提示词模板（按钮显示中文名，一键插入对应英文段名）；`<Picture N>` / `<Video N>` / `<Audio N>` 标签随素材实时匹配校验；参考生视频模式下输入 `@`（或全角 `＠`）弹出已添加素材的标签补全，可继续输入 `p` / `v` / `a` 或素材名筛选，`↑` / `↓` 选择、`Enter` / `Tab` 或点击插入、`Esc` 关闭。
- **参考预设（RefMod）**：参考生视频模式下选择或勾选预编码参考预设；「新建参考预设」弹窗以中文「人物 / 道具 / 风格 / 场景」「完全保留 / 部分保留 / 属性迁移 / 弱参考」呈现，调用 `tela refmod` 生成并自动刷新。

### 渲染放映厅

全屏放映弹层（顶栏「放映厅」按钮打开，生成时自动打开，Esc 关闭；生成中有呼吸点、完成后按钮转绿提示）：

- 实时进度环 + 流水线阶段（加载模型 → 理解提示词 → 生成画面 → 解码画面 → 封装成片）
- 已用 / 预计剩余时间、成片播放、耗时明细
- 导出 MP4、打开位置、同参数再生成
- **放大 2×**：快速（RelayVSR）/ 高画质（SeedVR2），输出到输出目录

### 示例库

随程序附带 `examples/` 目录（14 个示例：9 个实测原版 + 5 个素材重组扩展，均含素材 + 提示词 + 参数，一键填入创作台）；也可在「运行中心 → 示例目录」指向其他含 `*/example.json` 的目录，留空即使用程序目录下的 `examples/`。

### 模型库

- **多镜像下载器**：ModelScope → hf-mirror → huggingface.co 自动选源与故障轮换；分片并行、`.parts` 断点续传、实时速度 / ETA / 分片进度；直接写入模型目录（程序目录下 `models/`，不存在时回退 `~/.tela/models`）。
- **用途说明**：每个模型附一行中文说明（负责什么、服务哪个方案）。
- **核心模型与可选模型**：核心 10 项为视频方案基础权重；可选区 11 项对应 AnyFlow 2.0、人物替换 / 视频编辑、Ideogram 4.6 与 H3 超清图等扩展方案，受限仓库支持 `HF_TOKEN`。
- **缺失定位**：缺少模型时点击生成按钮或图像模式的「前往模型库下载」，会跳到模型库、自动展开可选区并高亮、滚动到对应缺失条目。
- **量化转换**：选择 `diffusion_models/` 下的源模型，转换为 `int4`（通用）或 `nvfp4`（Blackwell），可合并 `loras/` 中的加速组件并自定义输出名，调用 `tela quantize` 后台执行。

### 运行中心

- **本地引擎**：自动探测 / 手动指定 `tela.exe` / 一键下载安装，可更改安装目录；下载前做显卡兼容性检测（见[运行时与诊断](#32-运行时与诊断)）。
- **路径表**：模型、输出、缓存、日志、示例目录可点击选择并保存；每行显示来源（打包目录 / 自定义 / 待保存）。
- **方案服务**：13 个方案的运行状态、端口、进程、显存占用与启停；单后端驻留，按方案热切换。
- **环境诊断**：`tela doctor --json` 诊断卡片，一键查看引擎与运行环境。

### 日志

独立「日志」菜单：按加速方案查看 `serve-<方案>.log`，实时 tail 后端日志，支持方案切换、自动滚动 / 实时跟随；运行中心方案行上的「日志」按钮可直接跳转到对应方案日志。

### 历史作品

任务完成后自动归档（程序目录有 `outputs/` 时归档到 `outputs/`，否则 `~/tela-output/` 下的 `<时间戳>_<方案>_<job>.mp4`，遵循 `TELA_OUTPUT_DIR`），ffmpeg 生成缩略图；历史记录持久化（重启保留，最多 100 条），点击回放，可复用参数再生成。

### 设置

仅界面与运行偏好：后端端口起始、下载并发数、**运行显卡**（多显卡机器可选择 `--device N`，保存后按新显卡重新加载引擎）、4 种界面强调色、背景动效 / 减少动态效果、**完成后提示音**（生成完成或失败时播放提示音，可关闭）、**低显存适配**（显存预算 / 内存预算 / 溢写目录，后端启动时生效）；tela 路径与目录统一放在「运行中心」；右上角信息图标打开「关于 TELA Studio」弹窗，展示版本、引擎、模型与许可。

### 界面结构约定

- 默认窗口按当前屏幕工作区自适应（最大 1280×800），不会出现窗口比屏幕大、底部内容看不到的问题。
- 创作台默认只展示核心控件；画面规格 / 时长 / 种子 / 音频收在「高级参数」中按需展开。
- 「开始生成」固定在底部生成条，控制台再长也不会被挤出可视区域。
- 放映厅为全屏弹层（顶栏「放映厅」按钮打开 / 生成时自动打开）；关于为右上角信息图标弹窗。
- **可折叠侧栏**：左侧菜单顶部的「收起菜单」按钮可把侧栏收成纯图标窄栏，为工作台腾出宽度；再点展开。折叠状态会被记住，下次打开保持一致；窄窗口下自动进入窄栏。

### 快捷键

| 按键 | 作用 |
|---|---|
| `Ctrl + Enter` | 生成（创作台；图像模式为生成图片） |
| `@` / `＠`（参考生视频提示词框） | 弹出素材标签补全：`↑↓` 选择，`Enter` / `Tab` 或点击插入，`Esc` 关闭 |
| `Ctrl + 1 / 2 / 3 / 4` | 切换 图生视频 / 参考生视频 / 文生视频 / 图像 |
| `Esc` | 关闭拖拽遮罩 / 放映厅 / 关于弹窗 |

---

## 2. 界面预览

| 示例库 | 渲染中 |
|---|---|
| ![示例库](docs/screenshots/examples.png) | ![渲染中](docs/screenshots/run.png) |

| 成片结果 | 模型库 |
|---|---|
| ![成片](docs/screenshots/done.png) | ![模型库](docs/screenshots/models.png) |

| 运行中心 | 设置 |
|---|---|
| ![运行中心](docs/screenshots/runtime.png) | ![设置](docs/screenshots/settings.png) |

| 日志 | 关于弹窗（右上角信息图标） |
|---|---|
| ![日志](docs/screenshots/logs.png) | ![关于](docs/screenshots/about.png) |

**tela 缺失时：可选择已安装的 tela.exe，或一键下载安装官方 tela**

| 未检测到 tela | 下载安装中 |
|---|---|
| ![tela 缺失](docs/screenshots/install-missing-runtime.png) | ![下载进度](docs/screenshots/runtime-progress.png) |

**进阶功能入口**

| 长视频分窗 / 续写（创作台 → 高级参数） | 参考预设（创作台参考生视频模式） |
|---|---|
| ![长视频分窗与续写](docs/screenshots/studio-advanced-long.png) | ![参考预设](docs/screenshots/studio-refmod.png) |

| 新建参考预设弹窗 | 低显存适配（设置页底部通栏卡片） |
|---|---|
| ![新建参考预设](docs/screenshots/studio-refmod-modal.png) | ![低显存适配](docs/screenshots/settings-low-vram.png) |

| 放大 2×（放映厅成片页） | 选择放大模式弹窗 |
|---|---|
| ![放大 2×](docs/screenshots/cinema-upscale.png) | ![放大模式](docs/screenshots/cinema-upscale-modal.png) |

| 创作台 · 图像模式（Ideogram / H3 超清） | 模型量化转换弹窗 |
|---|---|
| ![图像模式](docs/screenshots/images.png) | ![量化转换](docs/screenshots/quantize.png) |

**左侧菜单可折叠（顶部按钮切换，状态自动记忆）**

| 展开 | 收起 |
|---|---|
| ![侧栏展开](docs/screenshots/sidebar-expanded.png) | ![侧栏收起](docs/screenshots/sidebar-collapsed.png) |

> 截图为前端 mock 预览（1280×800，用于界面视觉验收）；真实 Tauri 应用已通过端到端验证（见[测试与验证](#7-测试与验证)）。

---

## 3. 方案与运行机制

### 3.1 模式与方案

共 13 套方案：7 套常规方案 + AnyFlow 2.0（参考生 / 文生视频）+ 人物替换与视频编辑（Viggle）+ Ideogram 4.6 与 H3 超清两套图像方案。

| 方案 id | 模式 | 界面名 | 用到的组件 | 采样器 · 步数 | CFG | 说明 |
|---|---|---|---|---|---|---|
| `i2v_lightx8` | 图生视频 | 快速均衡 ⭐ | FL2V Turbo 8 步 | euler · 8 | 1.0 | 画质与速度最平衡 |
| `i2v_turbo4` | 图生视频 | 极速 | FL2V Turbo 4 步 | euler · 4 | 1.0 | 耗时约为 8 步的一半 |
| `i2v_pika6` | 图生视频 | 人脸更稳 | Pika Flex FL2VA | lcm · 6 | 1.0 | 人脸与口型更稳，适合口播 |
| `i2v_base` | 图生视频 | 最高画质 | 无加速组件 | euler · 32 | 4.5 | 3 秒片段约 5 分钟 |
| `ref_pika6` | 参考生视频 | 快速均衡 ⭐ | Pika Flex Ref2VA | lcm · 6 | 1.0 | 动作、口型与人物一致性兼顾 |
| `ref_turbo4` | 参考生视频 | 极速 | Ref2V Turbo 4 步 | euler · 4 | 1.0 | 出片最快，先看构图 |
| `ref_base` | 参考生视频 | 最高画质 | 无加速组件 | euler · 25 | 4.5 | 换脸保真最好，约 4 分钟 |
| `anyflow_ref` | 参考生视频 | AnyFlow 2.0 | Singularity INT8 + AnyFlow Ref2VA | 预设 `anyflow2-ref2va` | — | 4 步生成，动作与人物更稳 |
| `anyflow_t2v` | 文生视频 | AnyFlow 2.0 | FL2VA INT8 + AnyFlow T2VA | 预设 `anyflow2-t2va` | — | 文字直出带声音视频 |
| `viggle_swap` | 参考生视频 | 人物替换 | Viggle Remake Swap INT8 | 预设 `viggle-remake` | — | 参考视频 + 人物图，替换视频中的人物 |
| `viggle_edit` | 参考生视频 | 视频编辑 | Viggle Remake Edit INT8 | euler · 6（固定 knots） | 1.0 | 上传 1 段视频，用文字改画面（去物体 / 换场景 / 改动作），沿用原声 |
| `img_ideogram` | 图像 | Ideogram 4.6 | Ideogram 4.6 INT8 + Qwen3-VL-8B INT8 + Flux.2 VAE | euler · 12 | 1.0 | 文生图 / 参考改图，尺寸 1K–2K |
| `img_h3_hd` | 图像 | H3 超清 | H3-Image INT4 + Qwen3-VL-32B INT4 + Ostris 图像 VAE | euler · 6 | 1.0 | 原生超清生图，4–16MP，适合壁纸 / 印刷 |

> 预设方案的步数、采样计划、加速组件由 tela 内置预设（`tela/presets/<name>.txt`）决定，应用只传 `--preset <名> --checkpoint <主模型>`。「视频编辑」不走预设，直接以 `--remake on --knots <编辑计划> --audio forced --megapixels 0.38 --keyframe-until 0.9` 启动，采样计划固定、不随请求步数变化。

### 3.2 运行时与诊断

- **自动探测**：`TELA_EXE` → 运行中心手动路径 → `TELA_INSTALL_DIR/bin/tela.exe` → 程序目录 `tela/bin/tela.exe` → `%LOCALAPPDATA%\tela\bin\tela.exe` → `%LOCALAPPDATA%\Programs\tela\bin\tela.exe` → `~/.tela/bin`、`~/.local/bin` → `PATH`。
- **缺失时一键下载安装**：下载官方 GitHub Release `tela-windows-x86_64-{cu128|cu134}.zip`。下载前先做**显卡兼容性检测**——读取 `nvidia-smi` 的显卡型号、算力与驱动最高 CUDA 版本：仅 NVIDIA 显卡、算力在官方预编译包范围（`sm_86 / sm_89 / sm_120`，RTX 30/40/50 系）、且驱动支持 CUDA ≥ 12.8 时才允许安装（驱动 ≥ 13 选 `cu134`，否则 `cu128`）；不匹配（无 N 卡 / 驱动过旧 / RTX 20 系 `sm_75` / `sm_80` A100 等）会禁用下载按钮并给出原因（**tela 推理没有 CPU / 非 CUDA 版本**：官方 Release 中通用包 `tela-windows-x86_64.zip`、`tela_w4a4-windows-x86_64.dll` 与 `-cu128` 同名资产在 `SHA256SUMS.txt` 中哈希完全相同，只是同一 CUDA 12.8 构建的别名）。解压到界面指定的安装目录（默认程序目录 `tela/`；可用 `TELA_INSTALL_DIR` 覆盖；`TELA_CUDA=cu128|cu134` 可跳过检测），校验 `bin/tela.exe` 后自动接入并记住目录；也支持手动选择 `tela.exe`。
- **诊断与进程清理**：`tela doctor --json` 诊断面板；启动时清理遗留 `logs/serve-*.pid` 进程；退出 / 关窗时回收进程树。

### 3.3 `tela serve` 进程与参数

启动参数与 tela CLI 一致：

```text
tela serve --listen 127.0.0.1:<port> --work-dir <cache> --max-body-mb 512
  --checkpoint <ckpt>
  --quant dit=w4a8 --quant vae-video-dec=int8
  --lora <lora>:1.0:branch | none
  --sampler <s> --shift <v>/<a> [--steps N] --cfg <c> --spark on
  [--preset <name>] [--vram-budget <gb> [--qkv-chunk auto] [--preload-codecs off]]
  [--ram-budget <gb>] [--spill-dir <dir>] [--device <n>]
```

- 注入 `TELA_MODELS` / `TELA_CACHE` / `TELA_OUTPUT_DIR` / `CUDA_DEVICE_ORDER=PCI_BUS_ID`，把 `tela.exe` 所在目录前置到 `PATH`（复用其自带 / 同目录的 ffmpeg）。
- 多显卡：选择显卡序号 > 0 时把 `--device N` 传给 `tela serve`、`render`（放大 2×）、`refmod`、`quantize` 与 `doctor`；`--device` 序号与 `nvidia-smi` 的 PCI 顺序一致。
- 单后端驻留 + 按方案热切换（加速组件在 tela 侧只能随进程启动固定，切换 = 重启对应方案的 `tela serve`）。
- Ideogram 4.6：固定 INT8 图像栈 `--checkpoint ideogram_4.6_int8_convrot.safetensors --quant dit=int8 --quant text=int8 --sampler euler --steps 12 --cfg 1.0`。
- H3 超清：`--checkpoint minimax-h3-image-int4.safetensors --image-vae auto --audio none --sampler euler --steps 6 --cfg 1.0`，尺寸以 megapixel（4mp / 8mp / 12mp / 16mp）下发。

### 3.4 HTTP 任务接口封装

- `POST /v1/videos`（multipart）：`prompt` / `size` / `frames` / `seed` / `audio` / `cfg` / `first-frame` / `last-frame` / 可重复 `ref` / `options[]`。
- 步数覆盖：与 `tela --steps N --shift S` 等价，按 tela `build_default_knots()` 公式生成 `knots=` 通过 `options[]` 下发：
  `sigma_i = s·t / (1 + (s-1)·t), t = 1 - i/N`。
- 参考生视频：`guide-megapixels=<0.23|0.57|0.92>`、`refmod=<name>`（tela HTTP 白名单允许的 bare model id）；长视频：`window-frames=`、`window-overlap=`；续写：multipart `extend` 字段。
- 音频：`generate`（32 kHz 立体声）/ `none`；参考生视频额外支持 `forced`（沿用参考视频原声）。
- 轮询 `GET /v1/videos/{id}` 解析 `status/progress/elapsed_s/frames/seconds/width/height/tela.{wall_ms,dit_ms,decode_ms,...}`（兼容 tela 原始 snake_case 字段）。
- 完成后拉取 `GET /v1/videos/{id}/content` 流式归档，并使用 ffmpeg 生成缩略图。
- 取消任务：`DELETE /v1/videos/{id}`；进行中的任务 tela 拒绝 DELETE，此时停止后端进程以中止采样。
- 图像模式：`POST /v1/images/generations`（文生图）与 `POST /v1/images/edits`（参考改图，multipart 上传参考图）；请求带 `profileId` 选择 Ideogram 4.6 / H3 超清；Ideogram 用像素尺寸（1024×1024 等），H3 超清用 megapixel 尺寸（4mp–16mp）并固定 `audio=none`；结果 base64 解码后以 `img_<时间戳>.png` 写入输出目录；单图可选 `snapback=on`（锁定原背景，按原图尺寸输出）或 `snapback=off` + 显式尺寸。

### 3.5 进阶能力实现

| 能力 | 入口与实现 |
|---|---|
| 低显存适配 | 「设置 → 低显存适配」选择显存预算（3/4/6/7/8/9/12/16/24gb）、内存预算（4–32gb）与溢写目录；仅在启动参数可设：后端启动（及切换方案）时附加 `--vram-budget`（同时带 `--qkv-chunk auto`；12gb 及以下再加 `--preload-codecs off` 省出显存）/ `--ram-budget` / `--spill-dir`；留空保持默认 |
| 长视频 | 「创作台 → 高级参数 → 长视频分窗」：窗口帧数（`window-frames=`）与窗口重叠（`window-overlap=`）通过 HTTP `options[]` 下发；「视频续写」选择视频后以 multipart `extend` 字段上传作为续写锚点 |
| 参考预设 RefMod | 「参考生视频 → 参考预设 → 新建参考预设」弹窗，调用 `tela refmod --ref <图>:1mp ... -o <name>`；产物写入 `models/refmods/<name>.safetensors` 后自动刷新列表并勾选 |
| 放大 2× | 「放映厅」成片页「放大 2×」弹窗：选择「快速」（RelayVSR）或「高画质」（SeedVR2），调用 `tela render -i <成片> --upscaler <engine> -o outputs/<原名>_upscaled_<engine>_2x.mp4`（所需模型由 tela 按需准备） |
| 内置预设 | `anyflow2-ref2va`（AnyFlow 2.0 参考生视频，需 Singularity INT8 + AnyFlow Ref2VA）、`anyflow2-t2va`（文生视频，需 FL2VA INT8 + AnyFlow T2VA）、`viggle-remake`（人物替换，需 Viggle Remake Swap INT8）；启动时把预设名解析为 `presets/<name>.txt` 绝对路径传给 `tela serve --preset … --checkpoint …` |
| 图像模式 | 创作台「图像」模式可在 **Ideogram 4.6** 与 **H3 超清** 间切换，共用结果画廊，支持 1–4 张、步数 / 种子；Ideogram 为 1K–2K 文生图 / 改图（需 Ideogram 4.6 INT8 + Qwen3-VL-8B INT8 + Flux.2 VAE），H3 超清为 4–16MP 原生生图（需 H3-Image INT4 + Qwen3-VL-32B INT4 + Ostris 图像 VAE） |
| 视频编辑 | 「参考生视频 → 视频编辑」方案：上传 1 段视频，用文字描述要改的画面（去物体 / 换场景 / 改动作）；Viggle Remake Edit INT8，6 步固定采样计划，编辑后沿用原视频声音，支持 `--pins` 关键帧锚定（tela 侧） |
| 量化转换 | 「模型库 → 量化转换」弹窗：选择源模型、格式 `int4` / `nvfp4`、可选合并加速组件、自定义输出名；调用 `tela quantize --in <src> --format <fmt> [--lora name:1.0] -o models/diffusion_models/<out>.safetensors` |

> **受限模型说明**：Ideogram 4.6 的 3 个权重位于受限 Hugging Face 仓库 `ideogram-ai/Ideogram-4.6-dev-Comfy`，需先在网页接受许可并设置环境变量 `HF_TOKEN`（或 `HUGGING_FACE_HUB_TOKEN`）后，在「模型库 → 可选模型」下载；也可自行用 `huggingface-cli download` 下载到模型目录对应子文件夹。AnyFlow 2.0（`sfumato-ai/AnyFlow2-H3-safetensors`）、Singularity（`WarmBloodAban/Minimax-h3_Singularity`）、Viggle Remake（`Viggle/Viggle-Remake`）、H3-Image INT4（`sfumato-ai/MiniMax-H3-INT4`）、Ostris 图像 VAE（`ostris/ostris_h3_image_vae`）、FL2VA INT8（`Comfy-Org/MiniMax-H3`）为公开仓库，可直接在可选模型区下载。

### 3.6 模型下载器与示例

- **下载器**：读取可选的 `%APPDATA%\com.sfumato.telastudio\models.json`，缺失时使用内置清单；`Range: bytes=0-0` 探测选镜像、分片并行、失败轮换镜像与指数退避、`.parts` 续传、合并与可选 sha256 校验，目标目录为 `TELA_MODELS`（默认程序目录 `models/`）。
- **示例**：扫描示例目录（默认程序目录 `examples/`），读取 `example.json` / `prompt.txt` / 素材与预览图；六段式模板一键插入；参考素材 `P1/V1/A1` 编号与提示词标签实时校验。

---

## 4. 路径与目录约定

| 项目 | 默认值 / 探测顺序 | 说明 |
|---|---|---|
| `tela.exe` | `TELA_EXE` → 运行中心手动路径 → `TELA_INSTALL_DIR/bin/tela.exe` → **程序目录 `tela/bin/tela.exe`** → `%LOCALAPPDATA%\tela\bin\tela.exe` → `%LOCALAPPDATA%\Programs\tela\bin\tela.exe` → `~/.tela/bin`、`~/.local/bin` → `PATH` | 官方安装脚本（`install.ps1`）默认安装到 `%LOCALAPPDATA%\tela`，`bin/tela.exe` 同级的 `presets/`、`assets/` 由 tela 自行解析 |
| 模型根目录（可写） | `TELA_MODELS` → 运行中心路径表选择 → **程序目录 `models/`**（随包附带骨架）→ `~/.tela/models` | 子目录：`diffusion_models/`、`text_encoders/`、`vae/`、`loras/`、`refmods/` 等；使用打包目录时 `~/.tela/models` 仍作为只读回退参与查找 |
| 模型只读回退 | `COMFYUI_MODELS` → `~/ComfyUI/models`、`~/Documents/ComfyUI/models` | 与 tela `model_search_roots()` 一致；`COMFYUI_MODELS=off` 可关闭；模型检测与缺失提示会同时检查这些根目录 |
| 输出目录 | `TELA_OUTPUT_DIR` → 运行中心路径表选择 → **程序目录 `outputs/`**（随包附带）→ `~/tela-output` | 成片归档与 `thumbs/` 缩略图 |
| 缓存目录 | `TELA_CACHE` → 运行中心路径表选择 → **程序目录 `cache/`**（随包附带）→ `~/.cache/tela` | 作为 `tela serve --work-dir` 与 `TELA_CACHE` 环境变量 |
| 日志目录 | 运行中心路径表 → **程序目录 `logs/`**（随包附带）→ `%APPDATA%\com.sfumato.telastudio\logs` | 点击「日志目录」行选择其他目录并保存；`history.json` 固定在应用数据目录 |
| tela 下载安装目录 | 缺失横幅「安装到：… → 更改路径」→ `TELA_INSTALL_DIR` → **程序目录 `tela/`**（随包附带骨架）→ `%LOCALAPPDATA%\tela` | 应用内下载 tela 时的解压目标，默认就是程序目录下的 `tela/`，点击「更改路径」即可指定并记住 |
| 示例目录 | `TELA_STUDIO_EXAMPLES` → 运行中心路径表选择 → **程序目录 `examples/`**（随包附带 14 个示例）→ 应用数据目录 `examples/` | 每个子目录包含 `example.json` + `prompt.txt` + 素材 / 预览图 |

> **便携分发**：程序目录指 `TelaStudio.exe` 所在文件夹。项目根目录的 `tela/`、`examples/`、`models/`、`outputs/`、`cache/`、`logs/` 会随 `dist/` 一起分发，并作为 NSIS 安装包资源一并打包；启动时若这些文件夹存在就优先使用，不存在才回退到原来的用户目录默认值。环境变量与「运行中心」里手动保存的路径始终优先于程序目录。
>
> 已有整合包里的模型文件完全兼容：把其 `models/` 下的子目录复制到程序目录 `models/` 或 `~/.tela/models/` 即可（tela 标准目录结构一致）；应用本身不读取或写入任何整合包目录。

---

## 5. 架构

```text
TelaStudio/
├─ tela/                         # 随程序打包的 tela 运行时安装目录（应用内下载 tela 默认解压到此，bin/tela.exe）
├─ examples/                     # 随程序打包的示例库（14 个示例：9 原版 + 5 扩展；素材 + prompt + example.json）
├─ models/                       # 随程序打包的模型目录骨架（diffusion_models/ loras/ refmods/ text_encoders/ vae/）
├─ outputs/  cache/  logs/       # 随程序打包的运行目录（便携模式，各含 README.md + .keep 占位）
├─ .github/workflows/build.yml   # GitHub Actions：测试 → 编译 → package.ps1 → zip → artifact / tag 自动 Release
├─ src/                          # 零构建前端（原生 ES Module + CSS，无 npm 依赖）
│  ├─ index.html                 # 应用外壳与 6 个页面
│  ├─ styles.css                 # Graphite 设计系统
│  ├─ app.js                     # 状态机 / IPC / 渲染逻辑
│  ├─ icons.js                   # 内联 SVG 图标
│  └─ mock-tauri.js              # 仅 ?mock=1 浏览器预览用的 IPC mock
├─ src-tauri/
│  ├─ Cargo.toml  build.rs  tauri.conf.json
│  ├─ capabilities/default.json
│  ├─ icons/                     # 32/128/256 PNG + DIB 多尺寸 icon.ico
│  ├─ resources/models.json      # 内置模型清单（id / 路径 / 大小 / 用途说明 / 镜像 URL）
│  └─ src/
│     ├─ main.rs / lib.rs        # Tauri 启动、插件、setup、退出清理、命令注册
│     ├─ config.rs               # 路径解析（env / 运行中心 / 程序目录打包目录 / 安装目录 / ComfyUI 回退）
│     ├─ profiles.rs             # 13 套方案、启动参数、knots 公式、缺失检测、低显存参数
│     ├─ manager.rs              # tela serve 进程管理、健康检查、切换、孤儿清理、doctor
│     ├─ installer.rs            # tela 探测、显卡兼容性检测、Release 下载与解压安装
│     ├─ jobs.rs                 # 视频任务提交/轮询/归档/缩略图/取消、图像生成、历史持久化
│     ├─ download.rs             # 多镜像分片续传下载器 + 进度事件
│     ├─ examples.rs             # 示例扫描
│     ├─ commands.rs             # Tauri IPC 命令 + 原生对话框
│     ├─ state.rs / types.rs     # 应用状态与序列化模型
│     └─ bin/mock_tela.rs        # 可选 mock 后端（feature = "mock"）
├─ dev/
│  ├─ preview_server.py          # 浏览器视觉预览服务器（mock 数据源）
│  ├─ package.ps1                # 组装 dist/ 便携包（exe + 5 个数据目录）
│  ├─ e2e_cdp.mjs                # 通过 WebView2 远程调试驱动真实应用的 E2E 脚本
│  ├─ e2e_install.mjs            # tela 下载安装流程 E2E 脚本
│  └─ icon.html                  # 应用图标源文件
└─ docs/screenshots/
```

- **前后端通信**：Tauri `invoke` 命令 + 事件（`job://update`、`submit://stage`、`download://progress`、`studio://status`、`backend://error`、`tauri://drag-drop`）。
- **媒体预览**：本地路径通过 `convertFileSrc` 走 Tauri asset 协议；所选/拖入文件会动态加入 asset scope。
- **归档命名**：`<TELA_OUTPUT_DIR>/YYYYMMDD-HHMMSS_<profile>_<vid>.mp4`，缩略图在 `thumbs/`。
- **配置与历史**：`%APPDATA%\com.sfumato.telastudio\settings.json` 与 `history.json`（最多 100 条）。

---

## 6. 构建与运行

### 环境要求

- Windows 10/11 x64 + WebView2 Runtime（Win11 自带）
- Rust 稳定版（已验证 1.100 / MSVC 工具链；无需 Node.js、无需 Python）
- 纯净 tela：

  ```powershell
  irm https://raw.githubusercontent.com/sfumato-ai/tela/main/install.ps1 | iex
  ```

  安装后 `tela.exe` 位于 `%LOCALAPPDATA%\tela\bin\tela.exe` 并自动加入用户 PATH，应用会自动探测到；也可在「运行中心」中手动选择 `tela.exe`。

### 本地构建

```powershell
cd F:\Workspace\Rust\TelaStudio\src-tauri
cargo build --release
# 产物: src-tauri\target\release\tela-studio.exe

cd F:\Workspace\Rust\TelaStudio
powershell -ExecutionPolicy Bypass -File dev\package.ps1
# 组装便携包: dist\TelaStudio.exe + tela\ examples\ models\ outputs\ cache\ logs\
```

> 项目根目录的 `tela/`（tela 下载安装目标骨架，解压后为 `bin/tela.exe`）、`examples/`（附带 14 个示例）、`models/`（空目录骨架 + `.keep`）、`outputs/`、`cache/`、`logs/` 在打包时一并复制到 `dist/`；`tauri.conf.json` 的 `bundle.resources` 也声明了这 6 个目录，所以 `cargo tauri build` 生成的 NSIS 安装包同样会把它们装到程序目录（安装包需要 Tauri CLI，配置已启用 nsis 目标）。

### GitHub Actions 云端打包

仓库已包含 `.github/workflows/build.yml`（`windows-latest`）：

- **触发**：推送到 `main` / `master`、`v*` 标签、Pull Request，或手动 `workflow_dispatch`
- **步骤**：`cargo test --lib --locked` → `cargo build --release --locked` → `dev/package.ps1` 组装 `dist/`（exe + `tela/ examples/ models/ outputs/ cache/ logs/`）→ 压缩为 `TelaStudio-windows-x64.zip`
- **产物**：所有构建都可在 Actions 页面下载 workflow artifact `TelaStudio-windows-x64`；推送 `v*` 标签时自动创建 GitHub Release 并附上该 zip（`permissions: contents: write`）
- 不需要 Node.js / npm，runner 自带 MSVC 工具链；`outputs/`、`cache/`、`logs/`、`models/`、`tela/` 里的 `README.md` / `.keep` 保证空目录也会进压缩包
- 仓库里的 `tela/` 只跟踪骨架（`README.md` / `.keep`），`tela.exe` 等 ~950MB 运行时不入 git，所以云端 zip 约 90MB、不含 `tela.exe`，首次启动后在「运行中心」一键下载即可；本机执行 `dev/package.ps1` 时若 `tela/` 已有下载好的运行时会被一起复制进 `dist/`

### 运行

直接双击 `dist\TelaStudio.exe`。首次启动会自动探测纯净 `tela.exe`；若未找到，左侧「引擎状态」卡与「运行中心」会提示安装命令，也可手动指定路径。

- 模型目录默认程序目录 `models/`（随包附带骨架），不存在时回退 `~/.tela/models`（遵循 `TELA_MODELS`）。未下载模型时方案卡片会提示缺失文件，点击「前往模型库」下载全部缺失（约 48 GB，多镜像自动切换，断点续传）。
- 首次生成会自动拉起对应方案的 `tela serve`（约 20–60 s 加载权重），之后同方案热复用；切换方案约 50 s。
- 支持把图片 / 视频 / 音频直接拖进窗口。

---

## 7. 测试与验证

```powershell
# 单元测试（knots 公式、方案参数、路径解析、0 字节模型识别、ComfyUI 回退、低显存参数、显卡兼容检测）
cd src-tauri; cargo test --lib

# 浏览器视觉预览（mock 数据，无需 GPU / 模型）
python dev/preview_server.py --port 8791 --studio F:\Workspace\Rust\TelaStudio
# 打开 http://127.0.0.1:8791/?mock=1&page=settings （可用 page=studio|examples|models|runtime|logs|settings）

# Mock 后端构建与真实应用 E2E
cargo build --features mock    # 额外产出 target/debug/mock-tela.exe
```

E2E 使用**纯 tela 安装布局**的临时目录验证自动探测：

- `TELA_INSTALL_DIR=<pure-tela>`（`bin/tela.exe` 为 mock-tela 副本 + `bin/ffmpeg.exe`，模拟 `%LOCALAPPDATA%\tela` 安装结构）
- `TELA_MODELS` / `TELA_OUTPUT_DIR` / `TELA_CACHE` 指向临时目录；`TELA_STUDIO_EXAMPLES` 提供可选示例
- `TELA_READY_TIMEOUT_MS=8000`、`TELA_POLL_MS=150`、`MOCK_TELA_JOB_MS=2800`、`MOCK_TELA_VIDEO=<mp4>`、`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9337`
- 安装流程测试：`TELA_INSTALL_DIR` 指向空目录、`TELA_DOWNLOAD_BASE_URL=http://127.0.0.1:<port>`（本地提供 `tela-windows-x86_64-cu128.zip` / `cu134.zip`）、`TELA_CUDA=cu128`（跳过显卡兼容检测，E2E 机器可能是非受支持的 GPU），运行 `dev/e2e_install.mjs`

**已在真实 Tauri 发布版应用中验证通过的链路**（本机为 GTX 1060 + 无模型权重，推理后端使用 `mock-tela` 模拟 tela serve 协议）：

- 纯净 tela 自动探测（`TELA_INSTALL_DIR/bin/tela.exe`）、路径解析与运行中心路径表展示（未手动指定 `TELA_EXE`）；
- 数据根目录默认值：`~/.tela/models`、`~/tela-output`、`~/.cache/tela`；
- 示例图片经 asset 协议在 WebView2 内渲染；
- `submit_video` → 拉起后端进程 → `/health` loading→ready → multipart 提交（含 Content-Length 校验）→ 进度事件 → 完成归档 MP4（1,070,363 字节真实 H.264）→ ffmpeg 生成缩略图（24 KB）→ `<video>` 可播放（duration 3.04 s）；
- 历史记录持久化（重启后恢复）；
- 运行中取消：DELETE 被 409 拒绝 → 后端进程被终止 → `get_status().active == null`；
- 停止后端、模型页 10 核心 + 11 可选条目、doctor / 日志；
- **tela 缺失 → 指定目录 → 一键下载安装**：以本地 HTTP 服务模拟官方 Release zip（`TELA_DOWNLOAD_BASE_URL`），应用检测到 tela 缺失并显示缺失横幅（上方「选择 tela.exe」+ 横幅「下载 tela」、目标目录与「更改目录」）；在界面把安装目录改为自定义路径 → 下载进度事件（downloading / extracting）→ 解压到指定目录 → `settings.installDir` 持久化、`tela.exe` 固定为自定义路径（显示「自定义」）→ 用新安装的 tela 启动后端并完成出片；
- **目录覆盖**：在运行中心点击日志路径行选择自定义目录并「保存目录设置」→ `get_settings` 返回新的 `settings.logsDir` / `paths.logs`，目录自动创建；路径行显示「已选择 · 待保存」→ 保存后变为「自定义」；路径行可点击集合为 `tela / models / outputs / cache / logs / examples`。

**未在本机验证**：真实 `tela.exe` + 48 GB 权重在 RTX 30/40/50 上的实际出片（本机 GTX 1060 不受 tela 支持且未下载权重）。所有启动参数、HTTP 字段、knots 公式与返回字段解析均对照 `sfumato-ai/tela` 源码（`serve/routes.cpp`、`serve/jobs.cpp`、`models/h3/options.cpp`、`core/parse.h`、`skills/tela/tasks/serve.md`）逐项核对。

---

## 8. 许可与致谢

- 推理引擎 `tela` 采用 BUSL-1.1（营收 < 100 万美元免费），详见 tela 仓库 `LICENSE` / `ENTERPRISE.md`。
- 模型权重版权归 MiniMax / Comfy-Org / sfumato-ai 所有。
- 本项目为围绕纯净 tela 的 Rust + Tauri 原生桌面封装。
