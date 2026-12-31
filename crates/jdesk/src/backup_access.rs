//! Reads who can open a backup folder on a Windows drive.
//!
//! Each Windows command has a time limit, and nothing else of the helper waits for one.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use crate::windows::{has_windows_drives, is_on_a_drive};

const COMMAND_LIMIT: Duration = Duration::from_secs(10);

/// Who can open a backup folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Access {
    /// Only its owner. Also for a folder that is not on a Windows drive.
    OwnerOnly,
    /// These Windows accounts too.
    Others(Vec<String>),
    Unknown,
}

impl Access {
    /// What `jdesk status` says of it.
    pub fn warning(&self, folder: &Path) -> Option<String> {
        let folder = folder.display();
        match self {
            Access::OwnerOnly => None,
            Access::Others(others) => Some(format!(
                "Others can open the backup folder {folder}: {}. Choose it again in the settings to close it.",
                others.join(", ")
            )),
            Access::Unknown => Some(format!(
                "The permissions of the backup folder {folder} could not be read."
            )),
        }
    }
}

/// `environment` is what a Windows program is started with.
pub async fn read(folder: &Path, environment: &HashMap<String, String>) -> Access {
    if !has_windows_drives() {
        return Access::OwnerOnly;
    }
    let output =
        async |program: &str, arguments: &[&str]| output(program, arguments, environment).await;
    let path = folder.display().to_string();
    let Some(windows_path) = output("wslpath", &["-w", &path]).await else {
        return Access::Unknown;
    };
    if !is_on_a_drive(&windows_path) {
        return Access::OwnerOnly;
    }
    let permissions = output("icacls.exe", &[&windows_path]).await;
    let account = output("whoami.exe", &[]).await;
    let others = match (permissions, account) {
        (Some(permissions), Some(account)) => {
            others_with_access(&permissions, &windows_path, &account)
        }
        _ => None,
    };
    match others {
        None => Access::Unknown,
        Some(others) if others.is_empty() => Access::OwnerOnly,
        Some(others) => Access::Others(others),
    }
}

async fn output(
    program: &str,
    arguments: &[&str],
    environment: &HashMap<String, String>,
) -> Option<String> {
    let run = Command::new(program)
        .args(arguments)
        .env_clear()
        .envs(environment)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(COMMAND_LIMIT, run).await.ok()?.ok()?;
    if !output.status.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string(),
    )
}

/// The accounts other than `owner` that `icacls` lists with any access to `folder`.
/// `None` when the text is not a list of permissions.
///
/// `icacls` prints the folder and the first entry on one line, then one entry a line, then a blank line:
///
/// ```text
/// D:\jdesk backup PC\Owner:(OI)(CI)(F)
///                 BUILTIN\Administrators:(I)(OI)(CI)(F)
/// ```
fn others_with_access(permissions: &str, folder: &str, owner: &str) -> Option<Vec<String>> {
    let entries = permissions.strip_prefix(folder)?;
    let mut others = Vec::new();
    let mut count = 0;
    for entry in entries.lines().map(str::trim) {
        if entry.is_empty() {
            break;
        }
        let (account, rights) = entry.split_once(":(")?;
        count += 1;
        let gives_nothing = rights.starts_with("DENY)") || rights.ends_with("N)");
        let is_owner = account.to_lowercase() == owner.to_lowercase();
        if !gives_nothing && !is_owner && !others.iter().any(|other| other == account) {
            others.push(account.to_string());
        }
    }
    (count > 0).then_some(others)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r"D:\jdesk backup";
    const OWNER: &str = r"pc\some one";
    const END: &str = "\r\n\r\nSuccessfully processed 1 files; Failed processing 0 files\r\n";

    fn others(entries: &[&str]) -> Option<Vec<String>> {
        let text = format!("{FOLDER} {}{END}", entries.join("\r\n                "));
        others_with_access(&text, FOLDER, OWNER)
    }

    #[test]
    fn a_folder_only_the_owner_can_open_has_no_others() {
        assert_eq!(others(&[r"PC\Some One:(OI)(CI)(F)"]), Some(Vec::new()));
    }

    #[test]
    fn lists_each_other_account_once() {
        let entries = [
            r"BUILTIN\Administrators:(I)(F)",
            r"BUILTIN\Administrators:(I)(OI)(CI)(IO)(F)",
            r"NT AUTHORITY\Authenticated Users:(I)(OI)(CI)(M)",
            r"PC\Some One:(I)(F)",
            r"PC\Some One Else:(R)",
        ];
        assert_eq!(
            others(&entries).unwrap(),
            [
                r"BUILTIN\Administrators",
                r"NT AUTHORITY\Authenticated Users",
                r"PC\Some One Else"
            ]
        );
    }

    #[test]
    fn an_entry_that_refuses_access_is_not_a_warning() {
        let entries = [
            r"PC\Guest:(DENY)(R)",
            r"PC\Visitor:(OI)(CI)(N)",
            r"PC\Some One:(F)",
        ];
        assert_eq!(others(&entries), Some(Vec::new()));
    }

    #[test]
    fn text_with_no_permissions_is_not_read_as_safe() {
        assert_eq!(
            others(&["No permissions are set. All users have full control."]),
            None
        );
        assert_eq!(others(&[""]), None);
        assert_eq!(others_with_access("Access is denied.", FOLDER, OWNER), None);
    }
}
