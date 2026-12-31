//! Lines of the environment files that systemd reads for the service.

use std::collections::HashMap;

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

/// The variables in a file whose every line was made by `line`.
pub fn variables(text: &str) -> HashMap<String, String> {
    let mut variables = HashMap::new();
    let mut rest = text;
    while let Some((name, quoted)) = rest.split_once("=\"") {
        let mut value = String::new();
        let mut characters = quoted.chars();
        while let Some(character) = characters.next() {
            match character {
                '"' => break,
                '\\' => value.extend(characters.next()),
                _ => value.push(character),
            }
        }
        variables.insert(name.trim_start().to_string(), value);
        rest = characters.as_str();
    }
    variables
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
    use proptest::prelude::*;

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
    proptest! {
        #[test]
        fn reads_back_the_values_it_wrote(first in ".*", second in "[\"\\\\$`=\n a]*") {
            let text = line("FIRST", &first) + &line("SECOND", &second);
            let expected = HashMap::from([
                ("FIRST".to_string(), first),
                ("SECOND".to_string(), second),
            ]);
            prop_assert_eq!(variables(&text), expected);
        }
    }
}
