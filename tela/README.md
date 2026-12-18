# tela/ — 随程序打包的 tela 运行时目录

应用内「下载 tela」的默认安装目标就是本目录（`TelaStudio.exe` 同级的 `tela/`），
不再默认装到 `%LOCALAPPDATA%\tela`。解压后的布局：

```
tela/
├─ bin/
│  ├─ tela.exe        # 官方纯净 tela 可执行文件
│  └─ ffmpeg.exe      # 随包自带的 ffmpeg（若压缩包内提供）
├─ presets/           # tela 预设（由 tela 自行解析）
└─ assets/            # tela 资源（由 tela 自行解析）
```

程序启动时的探测顺序：`TELA_EXE` → 运行中心手动指定的 `tela.exe` → `TELA_INSTALL_DIR` →
**程序目录 `tela/bin/tela.exe`** → `%LOCALAPPDATA%\tela\bin\tela.exe` → 其他常见安装位置 → `PATH`。
在运行中心把安装目录改成别处后，会记住所选目录并优先使用。

> 仓库里只保留空目录占位（`.keep`）；`tela.exe` 不随仓库提交，通过应用内「下载 tela」或运行中心提示的官方安装命令获取。
