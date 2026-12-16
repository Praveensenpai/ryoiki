use anyhow::{bail, Result};
use std::process::Command;

use crate::notify::client::escape_html;
use crate::notify::style;

pub fn handle_charge_limit(arg: &str) -> String {
    let trimmed = arg.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("status") {
        let current = crate::charge_limit::load_configured_limit().unwrap_or(60);
        let backend = crate::charge_limit::detect_backend().map_or_else(
            |e| format!("Error: {e}"),
            |b| match b {
                crate::charge_limit::Backend::Sysfs(_) => "sysfs (Linux ACPI)".to_string(),
                crate::charge_limit::Backend::HpAcpi => "HP ACPI firmware".to_string(),
                crate::charge_limit::Backend::Tlp => "TLP power management".to_string(),
                crate::charge_limit::Backend::Unsupported { vendor, model } => {
                    format!("Unsupported ({vendor} {model})")
                }
            },
        );
        return format!(
            "{}\n\n{}{}\n{}{}\n\n<i>Adjust with <code>/charge &lt;percentage&gt;</code> (20–100).</i>",
            style::view("Battery Charge Control"),
            style::key("Active Target Limit"),
            format_args!("<b>{current}%</b>"),
            style::key("Hardware Backend"),
            format_args!("<code>{backend}</code>")
        );
    }

    let Ok(val) = trimmed.parse::<u8>() else {
        return format!(
            "{}\n\n<i>Provide a percentage between 20 and 100 (e.g. <code>/charge 80</code>).</i>",
            style::accent("!", "Invalid limit")
        );
    };

    match crate::charge_limit::apply_limit_programmatic(val) {
        Ok(msg) => format!(
            "{}\n\n{}\n{}{}\n{}",
            style::view("Charge Limit"),
            style::accent("✓", "Configured"),
            style::key("TARGET"),
            format_args!("<b>{val}%</b>"),
            format_args!("<i>{msg}</i>")
        ),
        Err(e) => format!(
            "{}\n<code>{e}</code>",
            style::accent("!", "Failed to set charge limit")
        ),
    }
}

pub fn handle_auto_poweron(arg: &str) -> String {
    let arg = arg.trim();
    if arg.is_empty() || arg.eq_ignore_ascii_case("status") {
        return format!(
            "{}\n\n<code>{}</code>\n\n<i>Use <code>/autopower on|off|battery &lt;sec&gt;|seconds</code>.</i>",
            style::view("Auto Power-On"),
            crate::auto_poweron::status()
        );
    }

    if let Some(value) = arg.strip_prefix("battery").map(str::trim) {
        if value.is_empty() {
            return format!(
                "{}\n{}",
                style::view("Battery Retry Delay"),
                format_args!("{}s", crate::auto_poweron::configured_battery_delay())
            );
        }
        let Ok(secs) = value.parse::<u32>() else {
            return format!(
                "{}<i>Use /autopower battery &lt;seconds&gt;.</i>",
                style::accent("!", "Invalid delay")
            );
        };
        return match crate::auto_poweron::set_battery_delay(secs) {
            Ok(msg) => format!("{}\n\n<i>{msg}</i>", style::accent("✓", "Battery Delay")),
            Err(e) => format!("{}<code>{e}</code>", style::accent("!", "Failed")),
        };
    }

    let Some((enable, delay)) = parse_auto_poweron_arg(arg) else {
        return format!(
            "{}<i>Use /autopower [on|off|battery &lt;sec&gt;|status|seconds].</i>",
            style::accent("!", "Invalid argument")
        );
    };
    match crate::auto_poweron::apply_programmatic(enable, delay) {
        Ok(msg) => format!("{}\n\n<i>{msg}</i>", style::accent("✓", "Auto Power-On")),
        Err(e) => format!(
            "{}<code>{e}</code>",
            style::accent("!", "Failed to configure auto power-on")
        ),
    }
}

fn parse_auto_poweron_arg(arg: &str) -> Option<(bool, u32)> {
    let delay = crate::auto_poweron::configured_delay();
    if arg.eq_ignore_ascii_case("on") {
        return Some((true, delay));
    }
    if arg.eq_ignore_ascii_case("off") {
        return Some((false, delay));
    }
    arg.parse::<u32>().ok().map(|secs| (true, secs))
}

pub fn execute_reboot() -> Result<String> {
    run_privileged_systemctl("reboot", run_command)
        .map_err(|e| anyhow::anyhow!("Reboot failed: {e}"))?;
    Ok(format!(
        "{}\n<i>System is restarting now.</i>",
        style::accent("↻", "Reboot initiated")
    ))
}

pub fn execute_poweroff() -> Result<String> {
    run_privileged_systemctl("poweroff", run_command)
        .map_err(|e| anyhow::anyhow!("Poweroff failed: {e}"))?;
    Ok(format!(
        "{}\n<i>System is powering off now.</i>",
        style::accent("⏻", "Shutdown initiated")
    ))
}

fn run_command(bin: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new(bin).args(args).output()
}

/// Runs `systemctl <action>`, falling back to `sudo -n systemctl <action>`
/// whenever direct execution fails to spawn or exits non-zero.
fn run_privileged_systemctl<F>(action: &str, mut exec: F) -> Result<()>
where
    F: FnMut(&str, &[&str]) -> std::io::Result<std::process::Output>,
{
    let direct = exec("systemctl", &[action]);
    if direct.as_ref().is_ok_and(|out| out.status.success()) {
        return Ok(());
    }

    match exec("sudo", &["-n", "systemctl", action]) {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => bail!("{}", best_stderr(&out, direct.as_ref().ok())),
        Err(sudo_err) => {
            if let Some(err) = direct
                .as_ref()
                .ok()
                .map(stderr_text)
                .filter(|s| !s.is_empty())
            {
                bail!("{err}");
            }
            Err(sudo_err.into())
        }
    }
}

fn best_stderr(primary: &std::process::Output, fallback: Option<&std::process::Output>) -> String {
    let msg = stderr_text(primary);
    if !msg.is_empty() {
        return msg;
    }
    if let Some(err) = fallback.map(stderr_text).filter(|s| !s.is_empty()) {
        return err;
    }
    format!("exit status {}", primary.status)
}

fn stderr_text(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).trim().to_string()
}

pub fn handle_self_update() -> String {
    let current_version = env!("CARGO_PKG_VERSION");
    match crate::updater::run_self_update(current_version) {
        Ok(()) => format!(
            "{}\n\n{}\n{}\n\n<i>Binary updated to the latest release. Restarting bot daemon.</i>",
            style::view("Update"),
            style::accent("✓", "Updated"),
            style::row("VERSION", &format!("<code>v{current_version}</code>"))
        ),
        Err(e) => format!(
            "{}\n\n{}\n{}\n{}",
            style::view("Update"),
            style::accent("·", "Update check"),
            style::row("VERSION", &format!("<code>v{current_version}</code>")),
            style::row("STATUS", &escape_html(&e.to_string()))
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handle_charge_limit_invalid() {
        let res = handle_charge_limit("abc");
        assert!(res.contains("Invalid limit"));

        let res_negative = handle_charge_limit("-5");
        assert!(res_negative.contains("Invalid limit"));
    }

    #[test]
    fn test_handle_charge_limit_status_queries_backend() {
        let res = handle_charge_limit("status");
        assert!(res.contains("Battery Charge Control"));
        assert!(res.contains("Active Target Limit"));
    }

    #[test]
    fn test_parse_auto_poweron_arg() {
        let delay = crate::auto_poweron::configured_delay();
        assert_eq!(parse_auto_poweron_arg("on"), Some((true, delay)));
        assert_eq!(parse_auto_poweron_arg("off"), Some((false, delay)));
        assert_eq!(parse_auto_poweron_arg("600"), Some((true, 600)));
        assert_eq!(parse_auto_poweron_arg("abc"), None);
    }

    #[test]
    fn test_handle_auto_poweron_rejects_garbage() {
        assert!(handle_auto_poweron("garbage").contains("Invalid argument"));
    }

    #[cfg(unix)]
    fn fake_output(code: i32, stderr: &str) -> std::process::Output {
        use std::os::unix::process::ExitStatusExt;
        std::process::Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: Vec::new(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    #[cfg(unix)]
    #[test]
    fn test_privileged_systemctl_uses_sudo_on_nonzero_exit() {
        let mut calls: Vec<(String, Vec<String>)> = Vec::new();
        let res = run_privileged_systemctl("reboot", |bin, args| {
            calls.push((
                bin.to_string(),
                args.iter().map(|s| (*s).to_string()).collect(),
            ));
            if bin == "systemctl" {
                Ok(fake_output(
                    1,
                    "Access denied: interactive authentication required",
                ))
            } else {
                Ok(fake_output(0, ""))
            }
        });

        assert!(res.is_ok());
        assert_eq!(
            calls,
            vec![
                ("systemctl".to_string(), vec!["reboot".to_string()]),
                (
                    "sudo".to_string(),
                    vec![
                        "-n".to_string(),
                        "systemctl".to_string(),
                        "reboot".to_string()
                    ]
                ),
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn test_privileged_systemctl_skips_sudo_when_direct_succeeds() {
        let mut calls = 0;
        let res = run_privileged_systemctl("poweroff", |bin, _| {
            calls += 1;
            assert_eq!(bin, "systemctl");
            Ok(fake_output(0, ""))
        });
        assert!(res.is_ok());
        assert_eq!(calls, 1);
    }

    #[cfg(unix)]
    #[test]
    fn test_privileged_systemctl_reports_error_when_both_fail() {
        let res = run_privileged_systemctl("reboot", |bin, _| {
            if bin == "systemctl" {
                Ok(fake_output(1, "interactive authentication required"))
            } else {
                Ok(fake_output(1, "sudo: a password is required"))
            }
        });
        let Err(err) = res else {
            panic!("expected failure when sudo also fails");
        };
        assert!(err.to_string().contains("sudo: a password is required"));
    }

    #[cfg(unix)]
    #[test]
    fn test_privileged_systemctl_preserves_direct_stderr_if_sudo_missing() {
        let res = run_privileged_systemctl("reboot", |bin, _| {
            if bin == "systemctl" {
                Ok(fake_output(1, "interactive authentication required"))
            } else {
                Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "sudo not found",
                ))
            }
        });
        let Err(err) = res else {
            panic!("expected failure when sudo is missing");
        };
        assert!(err
            .to_string()
            .contains("interactive authentication required"));
    }
}
