use std::path::Path;

const RULES_FILE: &str = "71-razer-kit.rules";
const RULES: &str = include_str!("../../../resources/linux/71-razer-kit.rules");
const RULES_DIRS: [&str; 3] = [
    "/etc/udev/rules.d",
    "/usr/lib/udev/rules.d",
    "/lib/udev/rules.d",
];

/// Whether the razer-kit udev rules are installed in one of the standard rules directories
pub fn udev_rules_installed() -> bool {
    let dirs: Vec<&Path> = RULES_DIRS.iter().map(Path::new).collect();
    udev_rules_installed_in(&dirs)
}

/// Whether `71-razer-kit.rules` exists in one of `dirs`
pub fn udev_rules_installed_in(dirs: &[&Path]) -> bool {
    dirs.iter().any(|dir| dir.join(RULES_FILE).is_file())
}

/// Shell command that installs the bundled udev rules and reloads udev
/// It carries the rules itself, so it works without the source checkout
pub fn udev_install_command() -> String {
    install_command_for(RULES)
}

fn shell_quote(line: &str) -> String {
    format!("'{}'", line.replace('\'', r"'\''"))
}

fn install_command_for(rules: &str) -> String {
    let lines: Vec<String> = rules
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(shell_quote)
        .collect();
    format!(
        "printf '%s\\n' {} | sudo tee {}/{RULES_FILE} > /dev/null && sudo udevadm control --reload-rules && sudo udevadm trigger",
        lines.join(" "),
        RULES_DIRS[0],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_skips_comments_and_quotes_each_line() {
        let cmd = install_command_for("# comment\nA==\"1\"\n\nB==\"it's\"\n");
        assert_eq!(
            cmd,
            "printf '%s\\n' 'A==\"1\"' 'B==\"it'\\''s\"' | sudo tee /etc/udev/rules.d/71-razer-kit.rules > /dev/null && sudo udevadm control --reload-rules && sudo udevadm trigger"
        );
    }

    #[test]
    fn bundled_command_contains_both_rules_and_no_comment() {
        let cmd = udev_install_command();
        assert!(cmd.starts_with("printf '%s\\n' 'KERNEL==\"hidraw*\""));
        assert!(cmd.contains("'SUBSYSTEM==\"usb\""));
        assert!(!cmd.contains("# razer-kit"));
        assert!(cmd.ends_with("sudo udevadm trigger"));
    }

    #[test]
    fn bundled_rules_give_access_to_the_active_session_only() {
        for rule in RULES.lines().filter(|l| !l.starts_with('#')) {
            assert!(rule.contains("MODE=\"0660\""), "{rule}");
            assert!(rule.contains("TAG+=\"uaccess\""), "{rule}");
        }
    }

    #[test]
    fn installed_detection_looks_for_the_rules_file() {
        let dir = std::env::temp_dir().join(format!("razer-kit-udev-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("missing");
        assert!(!udev_rules_installed_in(&[
            dir.as_path(),
            missing.as_path()
        ]));
        std::fs::write(dir.join(RULES_FILE), "x").unwrap();
        assert!(udev_rules_installed_in(&[missing.as_path(), dir.as_path()]));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
