use crate::runner::Runner;
use anyhow::{bail, Context, Result};
use colored::Colorize;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;

pub mod api;
pub mod cli;
pub mod dedup;
pub mod history;
pub mod notify;
pub mod prefs;
pub mod queue;
pub mod report;
pub mod scheduler;
pub mod seedr;
pub mod seedr_eviction;
pub mod seedr_health;
pub mod seedr_reaper;
pub mod seedr_retry;
pub mod seedr_tasks;
pub mod telegram;

pub(crate) use prefs::{apply_credentials, apply_default_preferences, insert_into_section};

/// Sets up qBittorrent server directly with Docker without compose files.
pub fn setup(runner: &mut Runner, non_interactive: bool) -> Result<()> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let config_dir = Path::new(&home).join(".config/qbittorrent");
    let download_dir = Path::new(&home).join("torrents");

    create_directories(runner, &config_dir, &download_dir)?;

    let (user, pass) = prompt_credentials(runner, non_interactive)?
        .unwrap_or_else(|| ("mochi".to_string(), "mochimochi".to_string()));
    if !runner.dry_run {
        let hash = hash_password(&pass)?;
        apply_credentials(&config_dir, &user, &hash)?;
    }

    let tg_config = telegram::prompt_telegram_config(runner, non_interactive)?;
    let tg_installed = if let Some(cfg) = &tg_config {
        cfg.save()?;
        cfg.save_to(&config_dir)?;
        let _ = telegram::install_bot_service(&home);
        true
    } else {
        config_dir.join("telegram.json").exists()
    };

    if tg_installed {
        let bin_path = Path::new(&home).join(".local/bin/ryoiki");
        crate::notify::hooks::install_hooks(&bin_path);
    }

    if !runner.dry_run {
        apply_default_preferences(&config_dir, tg_installed)?;
    }

    let uid = unsafe { libc::getuid() };
    let gid = unsafe { libc::getgid() };

    start_container(runner, &config_dir, &download_dir, (uid, gid))?;
    configure_firewall(runner);
    print_access_info(&home, Some((&user, &pass)));

    Ok(())
}

fn create_directories(runner: &Runner, config_dir: &Path, download_dir: &Path) -> Result<()> {
    for dir in [config_dir, download_dir] {
        if !runner.dry_run && !dir.exists() {
            fs::create_dir_all(dir)
                .with_context(|| format!("Failed to create directory: {}", dir.display()))?;
        }
    }
    Ok(())
}

fn prompt_credentials(runner: &Runner, non_interactive: bool) -> Result<Option<(String, String)>> {
    if non_interactive || runner.dry_run {
        return Ok(None);
    }

    print!("  Configure custom WebUI credentials? [y/N]: ");
    io::stdout().flush()?;
    let mut choice = String::new();
    io::stdin().lock().read_line(&mut choice)?;
    if !choice.trim().eq_ignore_ascii_case("y") {
        return Ok(Some(("mochi".to_string(), "mochimochi".to_string())));
    }

    print!("  Enter WebUI username [{}]: ", "mochi".cyan());
    io::stdout().flush()?;
    let mut user = String::new();
    io::stdin().lock().read_line(&mut user)?;
    let user = user.trim();
    let final_user = if user.is_empty() { "mochi" } else { user };

    print!("  Enter WebUI password [{}]: ", "mochimochi".cyan());
    io::stdout().flush()?;
    let mut pass = String::new();
    io::stdin().lock().read_line(&mut pass)?;
    let pass = pass.trim();
    let final_pass = if pass.is_empty() { "mochimochi" } else { pass };

    Ok(Some((final_user.to_string(), final_pass.to_string())))
}

fn hash_password(password: &str) -> Result<String> {
    let script = format!(
        "import hashlib, os, base64; salt=os.urandom(16); dk=hashlib.pbkdf2_hmac('sha512', {password:?}.encode(), salt, 100000); print(f'@ByteArray({{base64.b64encode(salt).decode()}}:{{base64.b64encode(dk).decode()}})')"
    );
    let output = std::process::Command::new("python3")
        .args(["-c", &script])
        .output()
        .context("Failed to run python3 for password hash")?;

    if !output.status.success() {
        bail!("Password hash generation failed");
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn start_container(
    runner: &mut Runner,
    config: &Path,
    download: &Path,
    (uid, gid): (u32, u32),
) -> Result<()> {
    if runner.dry_run {
        println!("  • [dry-run] docker rm -f qbittorrent");
        println!("  • [dry-run] docker run -d --name qbittorrent --restart unless-stopped ...");
        return Ok(());
    }

    let _ = std::process::Command::new("docker")
        .args(["rm", "-f", "qbittorrent"])
        .output();

    let cfg_vol = format!("{}:/config", config.display());
    let dl_vol = format!("{}:/downloads", download.display());
    let uid_env = format!("PUID={uid}");
    let gid_env = format!("PGID={gid}");
    let tz = crate::modules::timezone::get_current_timezone();
    let tz_env = format!("TZ={tz}");

    let envs = [
        uid_env.as_str(),
        gid_env.as_str(),
        tz_env.as_str(),
        "WEBUI_PORT=6881",
        "TORRENTING_PORT=6882",
    ];
    let args = build_qbittorrent_args(&cfg_vol, &dl_vol, &envs);

    runner.exec_silent("Starting qBittorrent container...", "docker", &args)?;
    std::thread::sleep(std::time::Duration::from_millis(1500));
    Ok(())
}

fn build_qbittorrent_args<'a>(cfg_vol: &'a str, dl_vol: &'a str, envs: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "run",
        "-d",
        "--name",
        "qbittorrent",
        "--restart",
        "unless-stopped",
        "--memory",
        "384m",
    ];
    for &env in envs {
        args.push("-e");
        args.push(env);
    }
    args.extend_from_slice(&[
        "-p",
        "6881:6881",
        "-p",
        "6882:6882",
        "-p",
        "6882:6882/udp",
        "-v",
        cfg_vol,
        "-v",
        dl_vol,
        "lscr.io/linuxserver/qbittorrent:latest",
    ]);
    args
}

fn configure_firewall(runner: &mut Runner) {
    if !Runner::command_exists("ufw") {
        return;
    }

    let can_sudo = std::process::Command::new("sudo")
        .args(["-n", "true"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());

    if can_sudo {
        let _ = runner.exec_silent(
            "Allowing qBittorrent Web UI port (6881/tcp) in UFW...",
            "sudo",
            &["ufw", "allow", "6881/tcp"],
        );
        let _ = runner.exec_silent(
            "Allowing BitTorrent peer ports (6882) in UFW...",
            "sudo",
            &["ufw", "allow", "6882"],
        );
    }
}

pub(crate) fn get_access_urls() -> (String, String) {
    let ts_ip = std::process::Command::new("tailscale")
        .args(["ip", "-4"])
        .output()
        .map_or_else(
            |_| String::new(),
            |o| String::from_utf8_lossy(&o.stdout).trim().to_string(),
        );

    let hostname = std::process::Command::new("hostname").output().map_or_else(
        |_| String::new(),
        |o| String::from_utf8_lossy(&o.stdout).trim().to_string(),
    );

    (ts_ip, hostname)
}

fn get_initial_password() -> Option<String> {
    let output = std::process::Command::new("docker")
        .args(["logs", "qbittorrent"])
        .output()
        .ok()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    for line in stdout.lines().chain(stderr.lines()) {
        if line.contains("temporary password is provided for this session:") {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 {
                return Some(parts[parts.len() - 1].trim().to_string());
            }
        }
    }
    None
}

fn print_access_info(home: &str, custom_creds: Option<(&str, &str)>) {
    let (ts_ip, host) = get_access_urls();
    let url = if ts_ip.is_empty() {
        if host.is_empty() {
            "http://<server-ip>:6881".to_string()
        } else {
            format!("http://{host}:6881")
        }
    } else {
        format!("http://{ts_ip}:6881")
    };

    println!("  {} qBittorrent web UI: {url}", "✔".green().bold());
    if !host.is_empty() && !ts_ip.is_empty() {
        println!("  {} MagicDNS URL: http://{host}:6881", "•".dimmed());
    }

    if let Some((user, pass)) = custom_creds {
        println!("  {} Username: {}", "•".dimmed(), user.cyan().bold());
        println!("  {} Password: {}", "✔".green().bold(), pass.cyan().bold());
    } else {
        println!("  {} Default username: admin", "•".dimmed());
        if let Some(pwd) = get_initial_password() {
            println!(
                "  {} Temporary password: {}",
                "✔".green().bold(),
                pwd.cyan().bold()
            );
        } else {
            println!(
                "  {} Check password: docker logs qbittorrent | grep -i password",
                "•".dimmed()
            );
        }
    }

    println!("  {} Downloads directory: {home}/torrents", "•".dimmed());
}
