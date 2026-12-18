# logs/ — 随程序打包的日志目录

程序目录下存在本文件夹时，`tela serve` 的后端日志 `serve-<方案>.log`、PID 文件
`serve-<方案>.pid` 以及 `tela doctor` 相关日志都写到这里（「日志」菜单读取的就是本目录）；
文件夹不存在时才回退到 `%APPDATA%\com.sfumato.telastudio\logs`。

- 可在「运行中心 → 日志目录」改为其他目录并保存（手动设置优先）
- 日志可随时清理，不影响历史记录与成片

> 仓库只保留本说明与 `.keep` 占位，实际日志不入库。
