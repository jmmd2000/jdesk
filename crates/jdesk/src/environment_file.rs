//! Lines of the environment files that systemd reads for the service.

/// Writes `NAME="value"` with the escapes systemd undoes inside double quotes. See `man systemd.exec`.
pub fn line(name: &str, value: &str) -> String {
    let mut quoted = String::new();
    for character in value.chars() {
        if matches!(character, '"' | '\\' | '`' | '$') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    format!("{name}=\"{quoted}\"\n")
}

/// The file's text with `name` set to `value`, or with no line for `name` when there is no value.
/// Every other line is kept.
pub fn with_setting(text: &str, name: &str, value: Option<&str>) -> String {
    let start = format!("{name}=");
    let mut result = String::new();
    for kept in text.lines().filter(|line| !line.starts_with(&start)) {
        result.push_str(kept);
        result.push('\n');
    }
    if let Some(value) = value {
        result.push_str(&line(name, value));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_what_systemd_would_change_inside_quotes() {
        assert_eq!(
            line("PATH", r#"/mnt/c/Program Files (x86):/a$b`c"d\e"#),
            "PATH=\"/mnt/c/Program Files (x86):/a\\$b\\`c\\\"d\\\\e\"\n"
        );
    }

    #[test]
    fn replaces_one_setting_and_keeps_the_other_lines() {
        let text = "# mine\nJDESK_BACKUP=/old\nOTHER=1";
        assert_eq!(
            with_setting(text, "JDESK_BACKUP", Some("/mnt/e/new folder")),
            "# mine\nOTHER=1\nJDESK_BACKUP=\"/mnt/e/new folder\"\n"
        );
        assert_eq!(
            with_setting(text, "JDESK_BACKUP", None),
            "# mine\nOTHER=1\n"
        );
    }
}
