//! The systemd scope that holds one chat's agent and every process the agent starts.

use std::fs;

/// Whether a process runs inside a chat's scope. A process that can't be read counts as inside.
pub fn holds_process(process_id: i32) -> bool {
    match fs::read_to_string(format!("/proc/{process_id}/cgroup")) {
        Ok(cgroup) => names_a_chat_scope(&cgroup),
        Err(_) => true,
    }
}

/// Looks for a chat's scope in the text of a process's `cgroup` file.
/// A scope is named `jdesk-<instance>-<chat>-<process number>.scope`.
fn names_a_chat_scope(cgroup: &str) -> bool {
    cgroup
        .lines()
        .flat_map(|line| line.split('/'))
        .any(|name| name.starts_with("jdesk-") && name.ends_with(".scope"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER: &str = "0::/user.slice/user-1000.slice/user@1000.service";

    #[test]
    fn finds_a_chat_scope_and_anything_nested_in_it() {
        let scope = "jdesk-daily-4f0c2f9e-52a1-4d43-9d0b-0a1b2c3d4e5f-2.scope";
        assert!(names_a_chat_scope(&format!("{USER}/app.slice/{scope}\n")));
        assert!(names_a_chat_scope(&format!(
            "{USER}/app.slice/{scope}/inner\n"
        )));
        assert!(names_a_chat_scope(&format!(
            "1:name=systemd:/\n{USER}/{scope}\n"
        )));
    }

    #[test]
    fn a_terminal_and_the_helper_itself_are_outside() {
        for place in [
            "/init.scope",
            "/app.slice/jdesk.service",
            "/session-2.scope",
            "/app.slice/other-jdesk-daily.scope",
            "/app.slice/jdesk-notes.service",
        ] {
            assert!(!names_a_chat_scope(&format!("{USER}{place}\n")), "{place}");
        }
    }

    #[test]
    fn a_process_that_is_gone_counts_as_inside() {
        assert!(!holds_process(std::process::id() as i32));
        assert!(holds_process(i32::MAX));
    }
}
