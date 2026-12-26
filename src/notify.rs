pub mod client;
pub mod config;
pub mod hooks;
pub mod power;
pub mod server;
pub mod session;
pub mod shutdown;
pub mod style;
pub mod system;

use anyhow::Result;
use clap::Subcommand;
use colored::Colorize;

pub use config::TelegramConfig;

#[derive(Subcommand, Debug)]
pub enum NotifySubcommand {
    /// Send custom alert via Telegram
    Send {
        /// Alert message body
        message: String,
        /// Optional title or category
        #[arg(short, long)]
        title: Option<String>,
        /// Alert level: info, success, warn, error
        #[arg(short, long, default_value = "info")]
        level: String,
    },
    /// Send system boot notification
    Boot,
    /// Send SSH or user login security notification
    Login {
        /// Logged in username
        #[arg(long)]
        user: Option<String>,
        /// Client remote IP
        #[arg(long)]
        ip: Option<String>,
        /// Service name (e.g. sshd)
        #[arg(long)]
        service: Option<String>,
        /// TTY name (e.g. pts/0)
        #[arg(long)]
        tty: Option<String>,
    },
    /// Send torrent event notification (qBittorrent `AutoRun` hook)
    Torrent {
        /// Event type ("started" or "completed")
        event: String,
        /// Torrent info hash
        hash: String,
    },
    /// Start local HTTP notification webhook listener
    Serve {
        /// Local port to listen on
        #[arg(short, long, default_value_t = 9119)]
        port: u16,
    },
    /// Send AC power plug/unplug notification (called by udev rule)
    Power {
        /// Event status: "plugged" or "unplugged"
        status: String,
    },
    /// Start battery watch daemon — fires Telegram alert at each low-battery threshold
    BatteryWatch,
    /// Send system shutdown / poweroff notification (called by systemd shutdown service)
    Shutdown,
    /// Install systemd boot service and PAM/profile login hooks
    InstallHooks,
    /// Send audio dub stripping event notification (called by dubstrip)
    AudioStrip(AudioStripArgs),
    /// Legacy alias for torrent started event
    #[command(hide = true)]
    Started { hash: String },
    /// Legacy alias for torrent completed event
    #[command(hide = true)]
    Completed { hash: String },
}

#[derive(clap::Args, Debug, Clone)]
pub struct AudioStripArgs {
    /// Movie or media title
    #[arg(long)]
    pub title: String,

    /// Detected origin language
    #[arg(long)]
    pub origin: String,

    /// Native tracks kept
    #[arg(long)]
    pub kept: String,

    /// Dubbed tracks stripped
    #[arg(long)]
    pub stripped: String,

    /// Previous file size before stripping
    #[arg(long)]
    pub prev_size: String,

    /// New file size after stripping
    #[arg(long)]
    pub new_size: String,

    /// Space reclaimed
    #[arg(long)]
    pub reclaimed: String,
}

pub fn handle_cli(cmd: NotifySubcommand) -> Result<()> {
    let config = TelegramConfig::load()?;
    if let Some(msg) = dispatch_notify_cmd(cmd, &config)? {
        println!("  {} {msg}", "✔".green().bold());
    }
    Ok(())
}

fn dispatch_notify_cmd(cmd: NotifySubcommand, config: &TelegramConfig) -> Result<Option<String>> {
    match cmd {
        NotifySubcommand::Send {
            message,
            title,
            level,
        } => {
            system::send_custom_notification(config, &message, title.as_deref(), &level)?;
            Ok(Some("Telegram notification sent".to_string()))
        }
        NotifySubcommand::Boot => {
            system::send_boot_notification(config)?;
            Ok(Some("Boot notification sent to Telegram".to_string()))
        }
        NotifySubcommand::Login {
            user,
            ip,
            service,
            tty,
        } => {
            system::send_login_notification(
                config,
                user.as_deref(),
                ip.as_deref(),
                service.as_deref(),
                tty.as_deref(),
            );
            Ok(None)
        }
        NotifySubcommand::Torrent { event, hash } => {
            crate::modules::torrent::notify::execute(&event, &hash)?;
            Ok(None)
        }
        NotifySubcommand::Started { hash } => {
            crate::modules::torrent::notify::execute("started", &hash)?;
            Ok(None)
        }
        NotifySubcommand::Completed { hash } => {
            crate::modules::torrent::notify::execute("completed", &hash)?;
            Ok(None)
        }
        other => dispatch_system_cmd(other, config),
    }
}

fn dispatch_system_cmd(cmd: NotifySubcommand, config: &TelegramConfig) -> Result<Option<String>> {
    match cmd {
        NotifySubcommand::Serve { port } => {
            server::run_server(config.clone(), port)?;
            Ok(None)
        }
        NotifySubcommand::InstallHooks => {
            hooks::install_hooks(&std::env::current_exe()?);
            Ok(None)
        }
        NotifySubcommand::Power { status } => {
            power::send_power_event(config, &status)?;
            Ok(Some(format!("Power event ({status}) sent to Telegram")))
        }
        NotifySubcommand::BatteryWatch => {
            println!("  {} Starting battery watcher…", "▶".cyan().bold());
            power::run_battery_watch(config)?;
            Ok(None)
        }
        NotifySubcommand::Shutdown => {
            shutdown::send_shutdown_notification(config)?;
            Ok(Some("Shutdown notification sent to Telegram".to_string()))
        }
        NotifySubcommand::AudioStrip(args) => {
            system::send_audio_strip_notification(config, &args)?;
            Ok(Some(
                "Audio strip notification sent to Telegram".to_string(),
            ))
        }
        _ => Ok(None),
    }
}
