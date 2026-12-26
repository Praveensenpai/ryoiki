pub mod cli_tools;
pub mod dev_runtimes;
pub mod docker;
pub mod dubstrip;
pub mod essentials;
pub mod git_ssh;
pub mod headless_audio;
pub mod jellyfin;
pub mod media;
pub mod prompt;
pub mod rclone;
pub mod security;
pub mod seedr;
pub mod tailscale;
pub mod timezone;
pub mod torrent;
pub mod trash;

use crate::configs;
use crate::runner::Runner;
use anyhow::Result;
use colored::Colorize;
use std::collections::HashSet;

/// Metadata describing an installable setup module.
#[derive(Clone, Debug)]
pub struct Module {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub default_enabled: bool,
    pub deps: &'static [&'static str],
}

/// Checks if any of the selected module IDs require root (sudo) privileges.
pub fn requires_sudo(modules: &[String]) -> bool {
    modules.iter().any(|m| {
        matches!(
            m.as_str(),
            "essentials"
                | "cli_tools"
                | "dev_runtimes"
                | "security"
                | "docker"
                | "jellyfin"
                | "torrent"
                | "prompt"
                | "tailscale"
                | "timezone"
                | "charge_limit"
                | "auto_poweron"
                | "rclone"
        )
    })
}

/// Returns the registry of all available provisioning modules in execution order.
pub fn get_available_modules() -> Vec<Module> {
    let mut mods = core_modules();
    mods.extend(platform_modules());
    mods.extend(environment_modules());
    mods
}

fn core_modules() -> Vec<Module> {
    vec![
        Module {
            id: "git_ssh",
            title: "Git & SSH Key Setup",
            description: "Ed25519 key generation & GitHub link",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "essentials",
            title: "System Essentials",
            description: "git, tmux, neovim, adb, GitHub CLI (gh) & OpenCode AI",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "cli_tools",
            title: "Modern CLI Suite",
            description: "eza, bat, zoxide, fzf, and ble.sh",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "dev_runtimes",
            title: "Dev Runtimes",
            description: "Go, Rust (rustup), Python (uv), JavaScript (Bun)",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "timezone",
            title: "System Timezone",
            description: "Auto-detect via IP provider or configure custom IANA timezone",
            default_enabled: true,
            deps: &[],
        },
    ]
}

fn platform_modules() -> Vec<Module> {
    vec![
        Module {
            id: "security",
            title: "Server Security",
            description: "UFW Firewall (22, 80, 443)",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "docker",
            title: "Docker Platform",
            description: "Docker Engine CE & Docker Compose plugin",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "jellyfin",
            title: "Jellyfin Media Server",
            description: "Dockerized media streaming with Intel QuickSync / VAAPI GPU",
            default_enabled: false,
            deps: &["docker"],
        },
        Module {
            id: "torrent",
            title: "qBittorrent Server",
            description: "Dockerized BitTorrent client with Web UI (port 6881)",
            default_enabled: false,
            deps: &["docker"],
        },
        Module {
            id: "rclone",
            title: "Rclone Google Drive",
            description: "Zero-hassle Google Drive cloud mount with systemd auto-start",
            default_enabled: false,
            deps: &[],
        },
    ]
}

fn environment_modules() -> Vec<Module> {
    let mut mods = user_app_modules();
    mods.extend(system_tuning_modules());
    mods
}

fn user_app_modules() -> Vec<Module> {
    vec![
        Module {
            id: "prompt",
            title: "Shell Prompt",
            description: "Starship cross-shell prompt & Fastfetch CLI utility",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "trash",
            title: "Trash Manager",
            description: "toss-rs (FreeDesktop trash TUI & rm alias)",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "dubstrip",
            title: "DubStrip Audio Preserver",
            description:
                "Autonomous zero-loss theatrical audio dub stripper (Praveensenpai/dubstrip)",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "seedr",
            title: "Seedr Cloud Downloader",
            description: "High-speed multi-threaded Seedr.cc CLI (Praveensenpai/seedr-dl)",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "tailscale",
            title: "Tailscale Mesh VPN",
            description: "WireGuard mesh, MagicDNS (hostname SSH) & Tailscale SSH",
            default_enabled: true,
            deps: &[],
        },
    ]
}

fn system_tuning_modules() -> Vec<Module> {
    vec![
        Module {
            id: "dotfiles",
            title: "Aesthetic Dotfiles",
            description: "Deploy embedded ~/.tmux.conf, ~/.bash_aliases, starship.toml",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "charge_limit",
            title: "Battery Charge Limit",
            description: "Cap charge at 60/80/100% — extends lifespan on always-plugged laptops",
            default_enabled: false,
            deps: &[],
        },
        Module {
            id: "auto_poweron",
            title: "RTC Auto Power-On",
            description: "Boot automatically N minutes after every shutdown (RTC wake alarm)",
            default_enabled: true,
            deps: &[],
        },
        Module {
            id: "media",
            title: "AI Media Organizer",
            description: "Auto-classify & move downloads to Jellyfin (Gemini/Regex)",
            default_enabled: true,
            deps: &["jellyfin", "torrent"],
        },
        Module {
            id: "headless_audio",
            title: "Headless Audio Null Sink",
            description: "Route default ALSA PCM to a null device (~/.asoundrc)",
            default_enabled: true,
            deps: &[],
        },
    ]
}

/// Resolves and appends any missing dependencies for the selected modules,
/// preserving canonical module execution order.
pub fn resolve_dependencies(selected_ids: &[String]) -> Vec<String> {
    let all_modules = get_available_modules();
    let mut needed: HashSet<&str> = selected_ids.iter().map(String::as_str).collect();

    while expand_deps_once(&all_modules, &mut needed) {}

    all_modules
        .iter()
        .filter(|m| needed.contains(m.id))
        .map(|m| m.id.to_string())
        .collect()
}

fn expand_deps_once<'a>(all_modules: &'a [Module], needed: &mut HashSet<&'a str>) -> bool {
    let mut changed = false;
    for module in all_modules {
        if !needed.contains(module.id) {
            continue;
        }
        for &dep in module.deps {
            changed |= needed.insert(dep);
        }
    }
    changed
}

/// Dispatches and executes a selected module by its unique identifier.
pub fn execute_module(module_id: &str, runner: &mut Runner, non_interactive: bool) -> Result<()> {
    match module_id {
        "git_ssh" => git_ssh::setup(runner, non_interactive),
        "essentials" => essentials::setup(runner),
        "cli_tools" => cli_tools::setup(runner),
        "dev_runtimes" => dev_runtimes::setup(runner),
        "security" => security::setup(runner),
        "docker" => docker::setup(runner),
        "jellyfin" => jellyfin::setup(runner),
        "torrent" => torrent::setup(runner, non_interactive),
        "prompt" => prompt::setup(runner),
        "trash" => trash::setup(runner),
        "dubstrip" => dubstrip::setup(runner, non_interactive),
        "seedr" => seedr::setup(runner, non_interactive),
        "tailscale" => tailscale::setup(runner, non_interactive),
        "dotfiles" => deploy_dotfiles_module(runner),
        "timezone" => timezone::setup(runner, non_interactive),
        "charge_limit" => crate::charge_limit::run(non_interactive),
        "auto_poweron" => crate::auto_poweron::run(),
        "media" => media::organizer::setup(runner, non_interactive),
        "headless_audio" => headless_audio::setup(runner),
        "rclone" => rclone::setup(runner, non_interactive),
        _ => anyhow::bail!("Unknown module: {module_id}"),
    }
}

fn deploy_dotfiles_module(runner: &Runner) -> Result<()> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    if runner.dry_run {
        println!("  {} [dry-run] Deploying dotfiles to {home}", "•".dimmed());
    } else {
        let start = std::time::Instant::now();
        configs::deploy_dotfiles(&home)?;
        let elapsed = crate::runner::format_duration(start.elapsed());
        println!(
            "  {} Dotfiles deployed (~/.tmux.conf, ~/.bash_aliases, starship.toml) {}",
            "✔".green().bold(),
            format!("({elapsed})").dimmed()
        );
    }
    Ok(())
}

/// Audits core server and development CLI tools on the system.
pub fn run_system_check() {
    let tools = [
        ("git", "Git VCS"),
        ("tmux", "Tmux Terminal Multiplexer"),
        ("nvim", "Neovim Text Editor"),
        ("gh", "GitHub CLI"),
        ("eza", "Eza modern ls"),
        ("bat", "Bat syntax-highlighting cat"),
        ("zoxide", "Zoxide smarter cd"),
        ("fzf", "FZF fuzzy finder"),
        ("go", "Go programming language"),
        ("rustc", "Rust compiler"),
        ("cargo", "Cargo package manager"),
        ("uv", "uv Python tool"),
        ("bun", "Bun JS/TS runtime"),
        ("docker", "Docker Engine"),
        ("starship", "Starship shell prompt"),
        ("fastfetch", "Fastfetch system stats"),
        ("toss", "toss-rs trash manager"),
        ("dubstrip", "DubStrip Audio Preserver"),
        ("seedr-dl", "Seedr.cc Cloud Downloader"),
        ("opencode", "OpenCode AI coding agent"),
        ("tailscale", "Tailscale Mesh VPN"),
        ("rclone", "Rclone Cloud Sync & Mount"),
    ];

    println!("  {} System Tool Audit:\n", "🔍".bold());
    for (cmd, desc) in tools {
        let exists = Runner::command_exists(cmd);
        let status = if exists {
            "✔ installed".green().bold()
        } else {
            "✖ missing".red().dimmed()
        };
        println!("    {cmd:<12} {desc:<32} {status}");
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_dependencies_adds_prerequisites() {
        let chosen = vec!["torrent".to_string()];
        let resolved = resolve_dependencies(&chosen);
        assert!(resolved.contains(&"docker".to_string()));
        assert!(resolved.contains(&"torrent".to_string()));

        let docker_pos = resolved.iter().position(|x| x == "docker");
        let torrent_pos = resolved.iter().position(|x| x == "torrent");
        assert!(docker_pos < torrent_pos);
    }

    #[test]
    fn test_resolve_dependencies_deduplicates() {
        let chosen = vec!["jellyfin".to_string(), "torrent".to_string()];
        let resolved = resolve_dependencies(&chosen);
        let docker_count = resolved.iter().filter(|x| *x == "docker").count();
        assert_eq!(docker_count, 1);
    }

    #[test]
    fn test_resolve_dependencies_noop_when_no_deps() {
        let chosen = vec!["git_ssh".to_string(), "essentials".to_string()];
        let resolved = resolve_dependencies(&chosen);
        assert_eq!(resolved, chosen);
    }

    #[test]
    fn test_resolve_dependencies_rclone_standalone() {
        let chosen = vec!["rclone".to_string()];
        let resolved = resolve_dependencies(&chosen);
        assert_eq!(resolved, vec!["rclone".to_string()]);
    }
}
