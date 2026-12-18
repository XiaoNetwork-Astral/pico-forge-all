# PicoForge All

English | [中文](README.zh.md)

PicoForge All is a desktop app for [Pico All](https://github.com/XiaoNetwork-Astral/pico-all) security keys. Use it to manage passkeys, one-time passwords, and smart cards, review audit logs, and sign and flash firmware.

## Run

### Windows

Download the x86 or x64 build from [Releases](https://github.com/XiaoNetwork-Astral/pico-forge-all/releases/latest). Run the installer, or extract the portable ZIP archive and launch `picoforge.exe`.

Connect your security key. When prompted, press and release **BOOTSEL** to confirm the operation.

### Run from source

Install stable Rust and the [dependencies for your platform](docs/Building.md).

```sh
git clone https://github.com/XiaoNetwork-Astral/pico-forge-all.git
cd pico-forge-all
cargo run --release --locked
```

For firmware operations, ensure [picotool 2.3.1 or later](https://github.com/raspberrypi/picotool/releases) is on your `PATH`, or set `PICOTOOL` to the executable path. Windows releases include picotool.

## Support

See [Troubleshooting](docs/Troubleshooting.md) or open a [GitHub issue](https://github.com/XiaoNetwork-Astral/pico-forge-all/issues). Never share PINs or private keys.

## Contributing

See the [contribution guide](.github/CONTRIBUTING.md).

## License

[AGPL-3.0](LICENSE)

An independent fork of [PicoForge](https://github.com/librekeys/picoforge) by Suyog Tandel and [contributors](CREDITS.md), maintained by BlueFunny.
