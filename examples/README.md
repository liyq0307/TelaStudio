# 测试示例集（图生视频 / 参考生视频）

共 14 个示例：9 个实测原版（含官方实测耗时/成片）+ 5 个基于原版素材重新组合的扩展示例。每个示例一个独立目录，**素材 + 六段式提示词 + 参数全都在里面**。
所有示例都在本机（RTX 4090 D 24 GB / 16 GB 内存）用 **INT4 (W4A8)** 权重实测通过，耗时见下表。

```
examples/
├─ i2v-01_milan_cafe/         图生视频：首帧
├─ i2v-02_cara_whisper/       图生视频：首帧 + 语音生成
├─ i2v-03_first_last_transition/  图生视频：首帧 + 尾帧过渡
├─ i2v-04_tokyo_neon_loop/    图生视频：首帧 = 尾帧（无缝循环）
├─ ref-01_crush_swap/         参考生视频：人物图 + 表演视频
├─ ref-02_night_car/          参考生视频：只换脸不换衣
├─ ref-03_two_videos_cafe/    参考生视频：两条视频融合（两角色同框）
├─ ref-04_audio_talking_head/ 参考生视频：一张图 + 一段人声（口型同步）
├─ ref-05_prop_espresso/      参考生视频：人物图 + 道具图
└─ _output/                   跑出来的成片 + 预览图（previews/）
```

每个示例目录内容：

| 文件 | 说明 |
|---|---|
| `example.json` | 模式、参数（分辨率/帧数/种子/音频）、素材清单 |
| `prompt.txt` | 六段式 MiniMax-H3 提示词（`<Picture 1>` `<Video 1>` `<Audio 1>` 指代素材） |
| 素材本体 | `*.png` / `*.mp4` / `*.wav` |
| `output__<方案>.mp4` | 用该加速方案跑出来的成片（**Pika 方案的已随包提供**） |
| `output__<方案>.json` | 该次运行的方案/采样器/步数/耗时记录 |
| `preview__<方案>.jpg` | 成片第 12 帧缩略图 |

## 怎么跑

### 1. 网页里点选（推荐）

启动 `一键启动.bat` → 页面顶部「示例」下拉框选一个 → 提示词、参数、素材**自动填好** →
点「开始生成」。也可以直接深链：`http://127.0.0.1:8080/#ref-01_crush_swap`

### 2. 命令行批量（可指定 LoRA 方案与步数）

```powershell
python tools\run_examples.py --list                 # 看看有哪些
python tools\run_examples.py                        # 全部 9 个（约 15 分钟）
python tools\run_examples.py --only ref-01,ref-03   # 只跑指定
python tools\run_examples.py --mode i2v             # 只跑图生视频
python tools\run_examples.py --frames 73            # 强制短片段先冒烟
python tools\run_examples.py --only ref-01 --profile ref_turbo4      # 换 4 步加速 LoRA
python tools\run_examples.py --only i2v-04 --steps 12                # 覆盖步数
python tools\run_examples.py --only i2v-04 --profile i2v_base --cfg 4.5   # 原始 32 步
```

方案 id：`i2v_lightx8` / `i2v_turbo4` / `i2v_pika6` / `i2v_base` /
`ref_pika6` / `ref_turbo4` / `ref_base`（详见主 README「4b. 加速方案与步数」）。
用非默认方案跑出的成片会带后缀，例如 `_output/ref-01_crush_swap__ref_turbo4.mp4`。
结果写到 `examples/_output/<id>.mp4`，末尾打印耗时汇总表。或双击 `一键跑示例.bat`。

## 示例总览（Pika 6 步方案实测）

全部 9 个示例已用 **Pika Flex 6 步（LCM）** 方案跑完：图生视频用 `i2v_pika6`，参考生视频用 `ref_pika6`，
成片存在各自示例目录里（`output__i2v_pika6.mp4` / `output__ref_pika6.mp4`）。

| 示例 | 类型 | 参考素材 | 分辨率 | 帧 | DiT | 解码 | 总耗时 | 成片 |
|---|---|---|---|---:|---:|---:|---:|---|
| `i2v-01_milan_cafe` | 图生视频 · 首帧 | 4 MP 静帧 ×1 | 736×1024 | 73 | 20.9 s | 9.7 s | 68 s | 1.8 MB |
| `i2v-02_cara_whisper` | 图生视频 · 首帧+语音 | 人脸特写 ×1 | 736×1024 | 107 | 32.2 s | 11.0 s | 80 s | 2.6 MB |
| `i2v-03_first_last_transition` | 图生视频 · 首尾帧 | 起始帧 + 结束帧 | 736×1312 | 124 | 59.9 s | 12.6 s | 111 s | 3.3 MB |
| `i2v-04_tokyo_neon_loop` | 图生视频 · 无缝循环 | 同一张图当首/尾帧 | 736×1024 | 73 | 23.8 s | 9.7 s | 71 s | 1.3 MB |
| `ref-01_crush_swap` | 参考生视频 · 换人 | 人物三视图 + 表演视频 | 736×1312 | 73 | 82.1 s | 10.1 s | 96 s | 1.8 MB |
| `ref-02_night_car` | 参考生视频 · 换脸保衣 | 人物三视图 + 夜景视频 | 1024×736 | 90 | 68.1 s | 10.4 s | 122 s | 1.7 MB |
| `ref-03_two_videos_cafe` | 参考生视频 · 双视频融合 | 视频 ×2（两人） | 1312×736 | 107 | 74.8 s | 11.9 s | 129 s | 2.0 MB |
| `ref-04_audio_talking_head` | 参考生视频 · 音频驱动 | 人像 ×1 + 人声 wav | 736×1024 | 107 | 33.0 s | 10.9 s | 83 s | 2.7 MB |
| `ref-05_prop_espresso` | 参考生视频 · 人物+道具 | 人物三视图 + 道具图 | 736×1024 | 73 | 23.9 s | 9.6 s | 71 s | 1.9 MB |

> 总耗时含采样、VAE 解码、ffmpeg 编码与下载；不含后端首次加载权重（约 50 s）。
> 换成 8 步 LightX2V 时 DiT 约多 30%（例如 i2v-01 是 27 s）；换成 4 步 Turbo 约快 40%。

**重新生成某一个示例（会覆盖同方案成片）：**

```powershell
python tools\run_examples.py --only ref-01 --profile ref_pika6 --save-to-example
```

## 成片预览（Pika 6 步实跑，见各示例目录 `preview__*.jpg`）

| 图生视频 | 参考生视频 |
|---|---|
| ![米兰咖啡馆](i2v-01_milan_cafe/preview__i2v_pika6.jpg) | ![换人](ref-01_crush_swap/preview__ref_pika6.jpg) |
| ![耳语口播](i2v-02_cara_whisper/preview__i2v_pika6.jpg) | ![夜车换脸](ref-02_night_car/preview__ref_pika6.jpg) |
| ![首尾帧过渡](i2v-03_first_last_transition/preview__i2v_pika6.jpg) | ![双视频融合](ref-03_two_videos_cafe/preview__ref_pika6.jpg) |
| ![霓虹循环](i2v-04_tokyo_neon_loop/preview__i2v_pika6.jpg) | ![音频驱动](ref-04_audio_talking_head/preview__ref_pika6.jpg) |
| | ![人物+道具](ref-05_prop_espresso/preview__ref_pika6.jpg) |

## 逐个说明

### i2v-01_milan_cafe · 米兰咖啡馆（首帧生视频）
- 素材：`dama_4mp_milan_cafe.png`（1728×2368，4 MP 静帧）
- 提示词：文艺复兴人物在米兰大理石咖啡桌前轻抿咖啡，白鼬在桌上动，金色侧光，手持微抖
- 看点：4 MP 静帧直接「活起来」；首帧与输入图逐像素对齐（PSNR 31.6 dB 级）
- 适合改：换自己的产品图/人像图，改 `detailed_description` 里的动作句子

### i2v-02_cara_whisper · 手机自拍耳语（UGC 口播）
- 素材：`cara-face.png`（1122×1402 人脸特写）
- 提示词：普通卧室里趴在床上凑近前置镜头，轻声耳语 `You know... I do not exist.`
- 看点：只给一张脸，模型自己补环境、姿势、手机曝光质感，并生成同步英文语音
- 适合改：把 `<d>[English] ...</d>` 换成你要说的台词（中文台词也支持）

### i2v-03_first_last_transition · 首尾帧过渡
- 素材：`fl2va_dama_start.png`（低头、瓶身靠近镜头）+ `fl2va_dama_end.png`（抬头、瓶身递向镜头）
- 提示词：一个连续镜头从 <Picture 1> 平滑过渡到 <Picture 2>
- 看点：`--first-frame` + `--last-frame` 双关键帧锁定，实测 首帧 31.6 dB / 尾帧 35.9 dB
- 适合改：商品「使用前/使用后」两个角度做转场，或舞蹈动作 A→B

### i2v-04_tokyo_neon_loop · 东京霓虹无缝循环
- 素材：`dama_4mp_tokyo_neon.png` 同时作为首帧和尾帧（引擎只编码一次）
- 提示词：雨夜霓虹下轻微呼吸/眨眼/镜头微摆，最后回到起始帧
- 看点：实测 首帧 vs 末帧 30.8 dB ≈ 闭环，可直接做动态壁纸、电商轮播
- 适合改：换任何图 —— 循环 = 首帧尾帧同一张图

### ref-01_crush_swap · 角色换人（图 + 视频）
- 素材：`dama_sheet_final.png`（<Picture 1> 人物三视图）+ `crush_input_v1.mp4`（<Video 1> 表演/机位）
- 参数：参考分辨率 **0.92 MP**（保身份，最慢也最像）
- 提示词：官方 showcase 同款六段式（subject_definitions / summary / retention_analysis / detailed_description / overall_soundscape / non_diegetic_music）
- 看点：脸、发型、头带、珠链、酒红天鹅绒胸衣整体迁移；场景与机位、原声保留
- 适合改：`<Picture 1>` 换你的角色图，`<Video 1>` 换你要表演的动作片段

### ref-02_night_car · 只换脸不换衣
- 素材：`dama_sheet_final.png` + `night_car_input_v2.mp4`（720×540 车内夜景）
- 提示词里 `retention_analysis` 明确写 «只保留 face / hair / headband，其余全部来自 <Video 1>»
- 看点：**选择性迁移** —— 衣服、身体、车内环境、车流灯光全部保持原视频
- 适合改：给自己拍的视频换脸最实用的一档

### ref-03_two_videos_cafe · 两条视频融合
- 素材：`cara_input_v1.mp4`（<Video 1>，人物 A）+ `dama_espresso_input_v2.mp4`（<Video 2>，人物 B）
- 参数：参考分辨率 0.23 MP（最快），横屏 1312×736
- 看点：**没有人物图也能融合**：两条视频各出一个角色、各自音色绑定 <Audio 1>/<Audio 2>，AI 自己编一个新场景让两人同框对话

### ref-04_audio_talking_head · 音频驱动口播
- 素材：`giulia-face.png`（<Picture 1>）+ `voice_cara.wav`（<Audio 1>，4.45 s 英文女声，48 kHz 单声道）
- 看点：脸来自图、音色/语言/节奏来自音频，口型随音频走
- 适合改：把 `voice_cara.wav` 换成你自己的配音（`ffmpeg -i in.mp4 -vn -ac 1 -ar 48000 -c:a pcm_s16le voice.wav`）

### ref-05_prop_espresso · 人物 + 道具
- 素材：`dama_sheet_final.png`（人物）+ `prop_sunglasses_espresso.png`（道具：圆框玳瑁墨镜压在咖啡杯上）
- 看点：两张图各管一件事 —— 身份来自 <Picture 1>，道具形状/材质/杯子来自 <Picture 2>，动作由提示词给定（取墨镜、戴上）

## 提示词写法速查

```
subject_definitions:      每个素材是什么（<Picture 1> / <Video 1> / <Audio 1>），越具体越好
summary:                  一句话目标
retention_analysis:       逐条写「谁保留什么、谁被替换」—— 换人/融合类最关键
detailed_description:     [Shot 1] 镜头、构图、逐秒动作、光线、质感；口播用 <d>[语言] 台词</d>
overall_soundscape:       环境声
non_diegetic_music:      配乐，没有就 N/A
```

- 换人/融合：一定要写清楚 `<Video 1>` 里哪些「不是画面的一部分」（例如原人物、模糊/打点）永不出现在成片里
- 图生视频：`detailed_description` 里写清「从 <Picture 1> 无缝延续」，并给出逐秒动作
- 口播：`<d>[English] ...</d>` 或 `<d>[Chinese] ...</d>`

## 常见调整

| 想要 | 怎么改 |
|---|---|
| 更快 | 参考分辨率降到 0.23 MP、帧数降到 73、分辨率降到 576×1024 |
| 更像原人物 | 参考分辨率调到 0.92 MP（甚至 1:1），并在 `retention_analysis` 里列全特征 |
| 更长 | 帧数改 107 / 124 / 141 / 192（24 fps，必须是 17k+5） |
| 换脸以外的元素 | 在 `retention_analysis` 里把对应行从 `partially_preserved` 改成 `fully_preserved` |
| 不要音频 | 网页「音频」选「不生成」，或命令行 `--audio none` |

## 素材来源

素材全部取自 tela 官方 showcase 数据集 `sfumato-ai/tela-showcase`（公开演示素材），
提示词中 4 个（`i2v-01`、`i2v-02`、`ref-01`、`ref-02`）直接对应该数据集的 `canonical/prompts/*.txt`
官方提示词，其余按同一格式改写。详见 [`素材来源与许可.md`](素材来源与许可.md)。

---

## 扩展示例（基于现有素材重新组合，5 个）

以下 5 个示例没有新增拍摄素材，素材全部复用上表原版目录，用来覆盖更多参数 / 组合玩法；
**封面 `preview__sample.jpg` 复用来源示例的成片截帧，未在本地重新跑片**（跑过后可自行替换）。

| 目录 | 模式 | 参数 | 玩法 / 素材来源 |
|---|---|---|---|
| `i2v-05_milan_seamless_loop` | I2V | 576×1024 · 107 帧 · seed 42 | 首帧=尾帧做无缝循环，小竖屏 + 4.46 s；素材来自 i2v-01 |
| `i2v-06_milan_to_tokyo` | I2V | 736×1312 · 141 帧 · seed 777 | 跨场景首尾帧：米兰咖啡馆 → 东京霓虹，同一人物昼夜/地点转换；首帧 i2v-01 + 尾帧 i2v-04 |
| `ref-06_crush_cara_swap` | Ref2VA | 736×1312 · 73 帧 · refMP 0.57 | 只换脸不换衣：自拍女生（i2v-02 的脸）+ 表演视频（ref-01 的 crush_input） |
| `ref-07_dama_voice_talking_head` | Ref2VA | 736×1024 · 124 帧 · refMP 0.57 | 角色三视图做人脸口播 + 4.45 s 英文女声（ref-01 角色卡 + ref-04 音频） |
| `ref-08_cara_prop_sunglasses` | Ref2VA | 736×1024 · 73 帧 · refMP 0.92 | 自拍女生（i2v-02）当人物 + 圆框墨镜咖啡杯（ref-05）当道具，纯图参考 |
