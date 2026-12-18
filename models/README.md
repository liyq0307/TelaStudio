# models/ — 随程序打包的模型目录

程序启动时优先使用本目录（位于 `TelaStudio.exe` 同级的 `models/`）作为模型根目录，
无需把权重放到 `~/.tela/models`。若本目录不存在，才会回退到 `~/.tela/models`。

在「模型库」页面点击下载时，权重会直接写入这里对应的子目录：

| 子目录 | 内容 |
|---|---|
| `diffusion_models/` | `minimax-h3-fl2va-int4.safetensors`、`minimax-h3-ref2va-int4.safetensors`（INT4 / W4A8 主干） |
| `text_encoders/` | `qwen3vl_32b_minimax_h3_int4.safetensors` |
| `vae/` | `minimax_h3_video_vae_int8_convrot.safetensors`（及音频 VAE） |
| `loras/` | 各加速方案的蒸馏 LoRA（LightX2V / FL2V Turbo / Pika Flex 等） |
| `refmods/` | Ref2VA 预编码参考潜变量（可选的 `*.refmod`） |

> 模型文件体积较大（核心模型约 48 GB），仓库里只保留空目录骨架（`.keep`），
> 实际权重通过应用内「模型库」下载或手动放入对应子目录。
> 已有 `~/.tela/models` 时也会作为只读回退参与查找；在「运行中心」手动指定目录则优先于本目录。
