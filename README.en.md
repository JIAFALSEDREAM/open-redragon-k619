![Open Redragon K619](app/icon.svg)

# Open Redragon K619

Configuration tool for the Redragon K619-RGB keyboard

Lightweight, open source, and cross-platform.

[![CI](https://img.shields.io/github/actions/workflow/status/JIAFALSEDREAM/open-redragon-k619/ci.yml?label=CI&logo=githubactions&logoColor=white)](https://github.com/JIAFALSEDREAM/open-redragon-k619/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-2024-B7410E?logo=rust&logoColor=white)
![Windows, macOS, Linux](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-2563EB)
[![Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-16845B)](LICENSE)

[**Download latest**](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest) · [简体中文](README.md)

Remap keys, customize RGB lighting, edit onboard macros and back up settings on the K619-RGB (USB ID `258A:0049`).

## Download the latest release

| System | x64 | ARM64 |
| --- | --- | --- |
| Windows | [ZIP · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-windows-x64-portable.zip) | [ZIP · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-windows-arm64-portable.zip) |
| macOS | [tar.gz · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-x86_64-apple-darwin.tar.gz) | [tar.gz · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-aarch64-apple-darwin.tar.gz) |
| Debian / Ubuntu | [DEB · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/open-redragon-k619_amd64.deb) | [DEB · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/open-redragon-k619_arm64.deb) |
| Fedora | [RPM · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/open-redragon-k619-x86_64.rpm) | [RPM · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/open-redragon-k619-aarch64.rpm) |
| Other Linux distributions | [tar.gz · x64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-x86_64-unknown-linux-gnu.tar.gz) | [tar.gz · ARM64](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/k619-aarch64-unknown-linux-gnu.tar.gz) |

[SHA256SUMS](https://github.com/JIAFALSEDREAM/open-redragon-k619/releases/latest/download/SHA256SUMS)

Choose **x64** (`x86_64`, `amd64`) for most Intel and AMD computers, or **ARM64** (`aarch64`, `arm64`) for Apple silicon and other ARM64 processors.

## Linux troubleshooting

**Keyboard not detected**

DEB and RPM packages include the device access rule. Unplug and reconnect the keyboard after installation. For the tar.gz package, run these commands from the extracted `k619` directory, then reconnect the keyboard.

```sh
sudo install -m 0644 udev/70-k619.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
```

**Sluggish interface or high CPU usage**

If your OpenGL renderer reports `llvmpipe`, try setting the environment variable `GSK_RENDERER=cairo`. Keep the default renderer on GPU-accelerated desktops.

---

[Apache-2.0](LICENSE) · Independent project with no affiliation, partnership or sponsorship from Redragon.
