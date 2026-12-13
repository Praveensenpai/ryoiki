use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Resolves the non-root target username from sudo/session environment variables.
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

/// Parses a user's home directory from `/etc/passwd` content.
fn home_from_passwd(passwd: &str, username: &str) -> Option<String> {
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        let name = fields.next()?;
        if name != username {
            return None;
        }
        let home = fields.nth(4)?.trim();
        (!home.is_empty()).then(|| home.to_string())
    })
}

fn resolve_target_home_from(
    sudo_user: Option<&str>,
    user: Option<&str>,
    logname: Option<&str>,
    home_env: Option<&str>,
    passwd: Option<&str>,
) -> String {
    if let Some(target) = resolve_linger_user(sudo_user, user, logname) {
        if let Some(home) = passwd.and_then(|p| home_from_passwd(p, &target)) {
            return home;
        }
        if let Some(home) = home_env
            .map(str::trim)
            .filter(|h| !h.is_empty() && *h != "/root")
        {
            return home.to_string();
        }
        return format!("/home/{target}");
    }

    home_env
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .unwrap_or("/root")
        .to_string()
}

/// Resolves the target user's home directory, preferring `SUDO_USER` over `/root`.
#[must_use]
pub fn resolve_target_home() -> String {
    let passwd = fs::read_to_string("/etc/passwd").ok();
    resolve_target_home_from(
        std::env::var("SUDO_USER").ok().as_deref(),
        std::env::var("USER").ok().as_deref(),
        std::env::var("LOGNAME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
        passwd.as_deref(),
    )
}

/// Removes a superseded user systemd unit and its `default.target.wants` symlink.
pub fn remove_superseded_user_unit(name: &str) {
    let home = resolve_target_home();
    let user_dir = Path::new(&home).join(".config/systemd/user");
    let unit_path = user_dir.join(name);
    let wants_link = user_dir.join("default.target.wants").join(name);
    if !unit_path.exists() && !wants_link.exists() {
        return;
    }

    let _ = Command::new("systemctl")
        .args(["--user", "disable", "--now", name])
        .output();
    if let Some(target) = resolve_linger_user(
        std::env::var("SUDO_USER").ok().as_deref(),
        std::env::var("USER").ok().as_deref(),
        std::env::var("LOGNAME").ok().as_deref(),
    ) {
        let machine = format!("{target}@.host");
        let _ = Command::new("systemctl")
            .args(["--machine", &machine, "--user", "disable", "--now", name])
            .output();
    }

    let _ = fs::remove_file(&wants_link);
    if fs::remove_file(&unit_path).is_ok() {
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .output();
        println!(
            "  ✔ Removed superseded user unit {name} ({})",
            PathBuf::from(&home).display()
        );
    }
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
    use super::{home_from_passwd, resolve_linger_user, resolve_target_home_from};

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

    #[test]
    fn test_resolve_target_home_prefers_sudo_user_over_root_home() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\nneko:x:1000:1000::/home/neko:/bin/bash\n";
        assert_eq!(
            resolve_target_home_from(
                Some("neko"),
                Some("root"),
                Some("root"),
                Some("/root"),
                Some(passwd)
            ),
            "/home/neko"
        );
        assert_eq!(
            resolve_target_home_from(Some("neko"), Some("root"), None, Some("/root"), None),
            "/home/neko"
        );
        assert_eq!(
            resolve_target_home_from(None, Some("root"), None, Some("/root"), Some(passwd)),
            "/root"
        );
    }

    #[test]
    fn test_home_from_passwd_parses_matching_user() {
        let passwd = "alice:x:1001:1001::/srv/alice:/bin/zsh\n";
        assert_eq!(
            home_from_passwd(passwd, "alice"),
            Some("/srv/alice".to_string())
        );
        assert_eq!(home_from_passwd(passwd, "bob"), None);
    }
}
