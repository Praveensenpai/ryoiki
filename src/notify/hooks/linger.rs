use std::process::Command;

/// Resolves the non-root target username for `loginctl enable-linger`.
fn resolve_linger_user(
    sudo_user: Option<&str>,
    user: Option<&str>,
    logname: Option<&str>,
) -> Option<String> {
    [sudo_user, user, logname]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|name| !name.is_empty() && *name != "root")
        .map(ToString::to_string)
}

/// Enables systemd user lingering so `--user` bots and timers start at boot
/// without requiring an interactive or SSH login.
pub fn ensure_user_linger() -> Option<String> {
    let target = resolve_linger_user(
        std::env::var("SUDO_USER").ok().as_deref(),
        std::env::var("USER").ok().as_deref(),
        std::env::var("LOGNAME").ok().as_deref(),
    )?;

    let ok = Command::new("loginctl")
        .args(["enable-linger", &target])
        .output()
        .is_ok_and(|o| o.status.success())
        || Command::new("sudo")
            .args(["-n", "loginctl", "enable-linger", &target])
            .output()
            .is_ok_and(|o| o.status.success());

    ok.then_some(target)
}

#[cfg(test)]
mod tests {
    use super::resolve_linger_user;

    #[test]
    fn test_resolve_linger_user_prefers_sudo_user_over_root() {
        assert_eq!(
            resolve_linger_user(Some("neko"), Some("root"), Some("root")),
            Some("neko".to_string())
        );
        assert_eq!(
            resolve_linger_user(None, Some("neko"), None),
            Some("neko".to_string())
        );
        assert_eq!(resolve_linger_user(None, Some("root"), None), None);
    }
}
