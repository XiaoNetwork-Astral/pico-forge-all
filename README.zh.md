# PicoForge All

[English](README.md) | 中文

PicoForge All 是 [Pico All](https://github.com/XiaoNetwork-Astral/pico-all) 安全密钥的桌面管理工具，可用于管理通行密钥、动态口令与智能卡，查看审计日志，以及签名和刷写固件。

## 运行

### Windows

从 [Releases](https://github.com/XiaoNetwork-Astral/pico-forge-all/releases/latest) 下载 x86 或 x64 版本。运行安装程序，或解压便携版 ZIP 后启动 `picoforge.exe`。

接入安全密钥后，若应用提示确认操作，请按下并松开 **BOOTSEL** 键。

### 从源码运行

安装稳定版 Rust 和[对应平台的依赖](docs/Building.md)。

```sh
git clone https://github.com/XiaoNetwork-Astral/pico-forge-all.git
cd pico-forge-all
cargo run --release --locked
```

如需执行固件操作，请将 [picotool 2.3.1 或更高版本](https://github.com/raspberrypi/picotool/releases) 加入 `PATH`，或将环境变量 `PICOTOOL` 设为可执行文件路径。Windows 发行版已内置 picotool。

## 支持

参阅[故障排查](docs/Troubleshooting.md)，或通过 [GitHub Issues](https://github.com/XiaoNetwork-Astral/pico-forge-all/issues) 反馈问题。请勿公开 PIN 或私钥。

## 参与贡献

参见[贡献指南](.github/CONTRIBUTING.md)。

## 许可证

[AGPL-3.0](LICENSE)

本项目是 [PicoForge](https://github.com/librekeys/picoforge)（由 Suyog Tandel 及[贡献者](CREDITS.md)开发）的独立分支，由 BlueFunny 维护。
