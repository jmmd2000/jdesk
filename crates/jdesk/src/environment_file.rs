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
}
