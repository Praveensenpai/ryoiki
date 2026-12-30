<div align="center">

# Ryoiki

**One terminal app to set up your Ubuntu server, protect battery health, watch services, and manage media.**

[![Download Latest](https://img.shields.io/badge/Download-Latest_Release-89b4fa?style=for-the-badge&logo=github&logoColor=1e1e2e)](https://github.com/Praveensenpai/ryoiki/releases/latest)
[![Quick Start](https://img.shields.io/badge/Quick_Start-Install-a6e3a1?style=for-the-badge&logo=linux&logoColor=1e1e2e)](#quick-start)
[![Usage](https://img.shields.io/badge/Usage-Commands-cba6f7?style=for-the-badge&logo=gnubash&logoColor=1e1e2e)](#usage)
[![Report Issue](https://img.shields.io/badge/Support-Issues-f38ba8?style=for-the-badge&logo=github&logoColor=1e1e2e)](https://github.com/Praveensenpai/ryoiki/issues)

![Release](https://img.shields.io/github/v/release/Praveensenpai/ryoiki?style=flat-square&color=cba6f7)
![CI](https://img.shields.io/github/actions/workflow/status/Praveensenpai/ryoiki/ci.yml?branch=main&label=CI&style=flat-square&color=a6e3a1)
![Platform](https://img.shields.io/badge/Platform-Ubuntu%20%7C%20Debian-FCC624?style=flat-square&logo=linux&logoColor=black)
![License](https://img.shields.io/badge/License-MIT-89b4fa?style=flat-square)

</div>

---

## <img src="https://api.iconify.design/lucide/sparkles.svg?color=%23cba6f7" width="18" height="18" align="absmiddle" /> Features

| | Feature | What it does |
| :---: | :--- | :--- |
| <img src="https://api.iconify.design/lucide/layout-dashboard.svg?color=%2389b4fa" width="16" height="16" /> | **Live Dashboard** | CPU, memory, disk, battery, and service health in one view. |
| <img src="https://api.iconify.design/lucide/battery-charging.svg?color=%23a6e3a1" width="16" height="16" /> | **Battery Protection** | Caps maximum charge and powers off safely when low. |
| <img src="https://api.iconify.design/lucide/layers.svg?color=%23f9e2af" width="16" height="16" /> | **One-Click Setup** | Installs Docker, Jellyfin, qBittorrent, Tailscale, firewall, and shell tools. |
| <img src="https://api.iconify.design/lucide/send.svg?color=%23cba6f7" width="16" height="16" /> | **Telegram Control** | Sends boot, login, and battery alerts and accepts remote commands. |
| <img src="https://api.iconify.design/lucide/film.svg?color=%2389b4fa" width="16" height="16" /> | **Media Cleanup** | Sorts downloads for Jellyfin and frees space automatically when disk fills up. |

---

## <img src="https://api.iconify.design/lucide/download.svg?color=%2389b4fa" width="18" height="18" align="absmiddle" /> Quick Start

```bash
curl -fsSL https://raw.githubusercontent.com/Praveensenpai/ryoiki/main/remote-install.sh | bash
```

Update anytime:

```bash
ryoiki update
```

<details>
<summary>Build from source</summary>

```bash
git clone https://github.com/Praveensenpai/ryoiki.git
cd ryoiki && cargo build --release
install -Dm 755 target/release/ryoiki ~/.local/bin/ryoiki
```

</details>

---

## <img src="https://api.iconify.design/lucide/terminal.svg?color=%23a6e3a1" width="18" height="18" align="absmiddle" /> Usage

```bash
ryoiki                 # Open the control center
ryoiki --dry-run       # Preview setup changes safely
ryoiki bot             # Start the Telegram bot and alerts
ryoiki media ~/dl      # Sort downloads into your Jellyfin library
ryoiki prune --dry-run # Preview automatic disk cleanup
```

Keys inside the app: `1-8` switch tabs, `j/k` or arrows move, `Enter` select, `?` help, `q` quit.

---

## License

MIT License · [Praveensenpai](https://github.com/Praveensenpai)
