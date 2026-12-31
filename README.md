![Open Redragon K619](app/icon.svg)

# Open Redragon K619

红龙 K619-RGB 键盘配置工具

轻量、开源、跨平台。

[![CI](https://img.shields.io/github/actions/workflow/status/JIAFALSEDREAM/open-redragon-k619/ci.yml?label=CI&logo=githubactions&logoColor=white)](https://github.com/JIAFALSEDREAM/open-redragon-k619/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-2024-B7410E?logo=rust&logoColor=white)
![Windows, macOS, Linux](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-2563EB)
[![Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-16845B)](LICENSE)

[**下载最新版**](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest) · [English](README.en.md)

支持按键映射、RGB 灯效、板载宏和配置备份。适用于 USB ID 为 `258A:0049` 的 K619-RGB。

## 下载最新版

| 系统 | x64 | ARM64 |
| --- | --- | --- |
| Windows | [ZIP · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-windows-x64-portable.zip) | [ZIP · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-windows-arm64-portable.zip) |
| macOS | [tar.gz · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-x86_64-apple-darwin.tar.gz) | [tar.gz · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-aarch64-apple-darwin.tar.gz) |
| Debian / Ubuntu | [DEB · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/open-redragon-k619_amd64.deb) | [DEB · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/open-redragon-k619_arm64.deb) |
| Fedora | [RPM · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/open-redragon-k619-x86_64.rpm) | [RPM · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/open-redragon-k619-aarch64.rpm) |
| 其他 Linux 发行版 | [tar.gz · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-x86_64-unknown-linux-gnu.tar.gz) | [tar.gz · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-aarch64-unknown-linux-gnu.tar.gz) |

[SHA256SUMS](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/SHA256SUMS)

Intel 和 AMD 处理器通常选 **x64**（`x86_64`、`amd64`），Apple 芯片和其他 ARM64 处理器选 **ARM64**（`aarch64`、`arm64`）。

## Linux 常见问题

**检测不到键盘**

DEB 和 RPM 已包含设备访问规则，安装后请重新插拔键盘。使用 tar.gz 时，在解压后的 `k619` 目录中执行以下命令，再重新插拔键盘。

```sh
sudo install -m 0644 udev/70-k619.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
```

**界面卡顿或 CPU 占用高**

如果 OpenGL 渲染器显示为 `llvmpipe`，可尝试设置环境变量 `GSK_RENDERER=cairo`。已启用 GPU 加速的桌面建议保留默认设置。

---

[Apache-2.0](LICENSE) · 非官方独立项目，与 Redragon 无隶属、合作或赞助关系。
