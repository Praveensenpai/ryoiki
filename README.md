<div align="center">

# Ryoiki · 領域

Manage your Ubuntu or Debian server from one terminal.<br>Check battery health, restart services, and get alerts on Telegram.

[![Download for Linux](https://img.shields.io/badge/Download_for_Linux-89b4fa?style=flat&logo=github&logoColor=1e1e2e)](https://github.com/Praveensenpai/ryoiki/releases/latest) [![Get help](https://img.shields.io/badge/Get_help-cba6f7?style=flat&logo=github&logoColor=1e1e2e)](https://github.com/Praveensenpai/ryoiki/issues)

</div>

## Get started

You’ll need a 64-bit Intel or AMD server. The installer asks for administrator access to set up power and login alerts.

```bash
curl -fsSL https://raw.githubusercontent.com/Praveensenpai/ryoiki/main/remote-install.sh | bash
```

The dashboard opens automatically. To open it again, run `ryoiki`.

## Try it out

- Press `1` to check memory, disk space, and power status.
- Press `3` to set a charging limit on supported laptops.
- Press `5` to check which services are running.

Press `?` for help or `q` to quit.

<details>
<summary>More commands and settings</summary>

### Control Center & Provisioning
```bash
# Open the interactive 8-tab control center
ryoiki

# Open directly to the provisioning checklist
ryoiki install

# Preview provisioning changes without modifying system
ryoiki --dry-run

# Headless provisioning: run all modules non-interactively
ryoiki --all --yes

# Run specific modules by identifier
ryoiki run dev_runtimes docker security

# Audit installed system packages and CLI tools
ryoiki check

# Deploy embedded dotfiles only (~/.tmux.conf, ~/.bash_aliases, starship.toml)
ryoiki dotfiles

# In-place self-update to latest release from GitHub
ryoiki update
```

### Telegram Bot & Notifications
```bash
# Start 2-way Telegram bot & embedded webhook gateway (:9119)
ryoiki bot

# Dispatch custom Telegram alert card
ryoiki notify send "Database backup completed successfully" --title "Backup" --level success

# Dispatch system boot metrics notification
ryoiki notify boot

# Dispatch SSH login security alert (called via PAM or shell profile)
ryoiki notify login --user neko --ip 198.51.100.42

# Fire alert via local HTTP webhook (works from Docker, Python, curl)
curl -d "text=Service restart completed" http://127.0.0.1:9119/notify

# Install systemd boot service & PAM login notification hooks
ryoiki notify install-hooks

# Start battery watch daemon (alerts at 50%, 40%, 30%, 25%, 15%, 5%, 1%)
ryoiki notify battery-watch
```

### Seedr Cloud & Media Pipeline
```bash
# Inspect active Seedr cloud caching & disk download progress
ryoiki seedr status

# Offload torrent/magnet to Seedr cloud (cleans up qBittorrent duplicates)
ryoiki seedr "magnet:?xt=urn:btih:..."

# Preview AI media classification without moving files
ryoiki media /path/to/downloads --dry-run

# Classify and organize media files into Jellyfin Movies/Shows/Anime
ryoiki media /path/to/downloads

# Media auto-prune: preview policy (triggers at 90%, recovers to 75%)
ryoiki prune --threshold 90 --target 75 --dry-run

# Deploy hourly media auto-prune systemd user timer
ryoiki prune --schedule

# Visually select and trash [Multi] audio files on Local SSD and Google Drive
ryoiki multi

# Preview [Multi] files and whether their single-language original exists
ryoiki multi --dry-run
```

</details>

<details>
<summary>Keyboard shortcuts</summary>

| Key | Action |
|:---:|:---|
| <kbd>q</kbd> / <kbd>Ctrl-C</kbd> | Quit and restore the terminal |
| <kbd>?</kbd> | Toggle the help overlay |
| <kbd>Tab</kbd> | Switch focus between the menu and content panes |
| <kbd>1</kbd>–<kbd>8</kbd> | Jump to Dashboard, Provision, Battery, Notifications, Services, Media, Updates, or Settings |
| <kbd>j</kbd> / <kbd>k</kbd> / <kbd>↑</kbd> / <kbd>↓</kbd> | Move the cursor |
| <kbd>h</kbd> / <kbd>l</kbd> / <kbd>←</kbd> / <kbd>→</kbd> | Previous/next tab in the menu, or adjust a stepper in content |
| <kbd>Enter</kbd> / <kbd>Space</kbd> | Activate the focused row or toggle a module/toggle |
| <kbd>g</kbd> / <kbd>G</kbd> | Jump to the first/last selectable row |
| <kbd>r</kbd> / <kbd>s</kbd> | Refresh the snapshot / save settings |
| <kbd>Ctrl-U</kbd> | Clear the active text input |
| <kbd>y</kbd> / <kbd>n</kbd> | Confirm or cancel a privileged action |

> Modals take over keyboard inputs: <kbd>Esc</kbd> cancels an input or confirmation, <kbd>Enter</kbd> saves an input, and any key closes the help overlay.

</details>

<details>
<summary>Optional server tools</summary>

| # | Module | Identifier | Included Components & Configuration |
|:---:|:---|:---|:---|
| `01` | **Git & SSH Key** | `git_ssh` | Ed25519 SSH keypair generation, GitHub CLI association & connection test |
| `02` | **System Essentials** | `essentials` | `git`, `tmux`, `neovim`, `adb`, `curl`, `build-essential`, official GitHub CLI (`gh`), OpenCode AI agent |
| `03` | **Modern CLI Suite** | `cli_tools` | `eza` (modern ls), `bat` (cat with wings), `zoxide` (smart cd), `fzf`, `ble.sh` |
| `04` | **Dev Runtimes** | `dev_runtimes` | Latest stable Go, Rust toolchain (`rustup`), Python (`uv`), JavaScript (`bun`) |
| `05` | **Server Security** | `security` | UFW Firewall (ports 22, 80, 443) & unneeded daemon cleanup |
| `06` | **Docker Platform** | `docker` | Official Docker CE Engine, `containerd`, and Docker Compose v2 plugin |
| `07` | **Jellyfin Media Server** | `jellyfin` | Dockerized media streaming with Intel QuickSync / VAAPI GPU hardware acceleration |
| `08` | **qBittorrent Server** | `torrent` | Dockerized BitTorrent client with Web UI (port 6881) & peer ports |
| `09` | **Shell Prompt** | `prompt` | Cross-shell Starship prompt with Nerd Font glyphs & Fastfetch CLI |
| `10` | **Trash Manager** | `trash` | `toss-rs` safe terminal trash TUI with FreeDesktop spec & safe `rm` alias |
| `11` | **Tailscale Mesh VPN** | `tailscale` | WireGuard mesh, MagicDNS (hostname SSH) & Tailscale SSH without static IP |
| `12` | **Aesthetic Dotfiles** | `dotfiles` | Zero-clone deployment of embedded `~/.tmux.conf`, `~/.bash_aliases`, and `starship.toml` |
| `13` | **AI Media Organizer** | `media` | Automated Jellyfin library classifier & mover (Gemini Flash-Lite Primary + Regex fallback) |
| `14` | **Headless Audio Null Sink** | `headless_audio` | Routes default ALSA PCM/CTL to a null device via `~/.asoundrc` |

</details>

<details>
<summary>Configuration files</summary>

### 1. Unified Settings (`~/.config/ryoiki/settings.json`)

Written atomically and validated on every update:

```json
{
  "battery": {
    "max_charge_enabled": true,
    "max_charge_percent": 60,
    "alert_thresholds": [50, 40, 30, 25, 15, 5, 1]
  },
  "power": {
    "poweroff_on_low": false,
    "poweroff_percent": 5
  },
  "storage": {
    "prune_threshold": 90,
    "prune_target": 75
  },
  "ui": {
    "refresh_secs": 5
  }
}
```

### 2. Telegram & AI Config (`~/.config/ryoiki/telegram.json`)

```json
{
  "bot_token": "123456789:ABCdefGhIJKlmNoPQRsTUVwxyZ",
  "chat_id": "987654321",
  "server_name": "mochi",
  "gemini_api_key": "AIzaSyD-ExampleKey...",
  "gemini_model": "gemini-3.1-flash-lite"
}
```

</details>

[License](LICENSE)
