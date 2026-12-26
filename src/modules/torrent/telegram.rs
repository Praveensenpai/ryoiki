use anyhow::Result;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

pub use crate::notify::TelegramConfig;
use crate::runner::Runner;

fn read_prompt(prompt: &str) -> Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().to_string())
}

fn default_telegram_config(
    bot_token: String,
    chat_id: String,
    gemini_api_key: Option<String>,
) -> TelegramConfig {
    TelegramConfig {
        bot_token,
        chat_id,
        qbittorrent_url: "http://localhost:6881".to_string(),
        server_name: None,
        api_port: 9119,
        gemini_api_key,
        gemini_model: Some("gemini-3.1-flash-lite".to_string()),
        jellyfin_url: "http://localhost:8096".to_string(),
        jellyfin_api_key: None,
        session_cooldown_mins: crate::notify::config::DEFAULT_LOGIN_WINDOW_MINS,
        timezone: Some(crate::modules::timezone::get_current_timezone()),
        seedr_queue_policy: "fifo".to_string(),
        seedr_prompt_timeout_secs: 120,
        seedr_max_active_secs: 9_000,
        seedr_slow_speed_bps: 307_200,
        seedr_slow_grace_secs: 300,
        seedr_missing_grace_secs: 3_600,
        seedr_max_torrent_mb: 4_999,
    }
}

pub fn prompt_telegram_config(
    _runner: &mut Runner,
    non_interactive: bool,
) -> Result<Option<TelegramConfig>> {
    if non_interactive {
        return Ok(TelegramConfig::load().ok());
    }
    if !read_prompt("  Configure Telegram bot & alerts? [y/N]: ")?.eq_ignore_ascii_case("y") {
        return Ok(TelegramConfig::load().ok());
    }

    let bot_token = read_prompt("  Enter Telegram Bot Token: ")?;
    let chat_id = read_prompt("  Enter Telegram Chat ID: ")?;
    if bot_token.is_empty() || chat_id.is_empty() {
        println!("  ⚠️ Telegram token or chat ID is empty; skipping.");
        return Ok(None);
    }

    let key = read_prompt("  Enter Gemini API Key for AI media classification [skip]: ")?;
    let gemini_api_key = (!key.is_empty()).then_some(key);
    let config = default_telegram_config(bot_token, chat_id, gemini_api_key);

    let test_msg = format!(
        "{}\n\n{}\n\n{}",
        crate::notify::style::alert("qBittorrent"),
        "🤖 <b>Bot active</b>",
        crate::notify::style::card("<i>Type /help for commands, or paste a magnet link.</i>")
    );
    let _ = crate::notify::client::send_alert(&config.bot_token, &config.chat_id, &test_msg);

    println!("  ✔ Sent Telegram test notification");
    Ok(Some(config))
}

pub fn install_bot_service(home: &str) -> Result<()> {
    let service_dir = Path::new(home).join(".config/systemd/user");
    fs::create_dir_all(&service_dir)?;

    let service_file = service_dir.join("ryoiki-bot.service");
    let content = format!(
        "[Unit]\n\
        Description=Ryoiki Pure-Rust 2-Way Telegram Bot for qBittorrent\n\
        After=network.target\n\n\
        [Service]\n\
        Type=simple\n\
        ExecStart={home}/.local/bin/ryoiki bot\n\
        Restart=always\n\
        RestartSec=5\n\n\
        [Install]\n\
        WantedBy=default.target\n"
    );

    fs::write(&service_file, content)?;
    if let Some(user) = crate::notify::hooks::ensure_user_linger() {
        println!("  ✔ Enabled systemd user lingering for {user}");
    }
    let _ = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .output();
    let _ = Command::new("systemctl")
        .args(["--user", "enable", "--now", "ryoiki-bot.service"])
        .output();

    println!("  ✔ Installed and started ryoiki-bot systemd service");
    Ok(())
}

pub fn configure_autorun(lines: &mut Vec<String>, enabled: bool) {
    if !enabled {
        return;
    }

    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let bin = format!("{home}/.local/bin/ryoiki");

    let autorun_entries = [
        "enabled=true".to_string(),
        format!("program={bin} notify completed \"%I\""),
        "OnTorrentAdded\\Enabled=true".to_string(),
        format!("OnTorrentAdded\\Program={bin} notify started \"%I\""),
    ];

    lines.retain(|l| {
        !l.starts_with("enabled=")
            && !l.starts_with("program=")
            && !l.starts_with("OnTorrentAdded\\")
    });

    let refs: Vec<&str> = autorun_entries.iter().map(String::as_str).collect();
    super::insert_into_section(lines, "[AutoRun]", &refs);
}
