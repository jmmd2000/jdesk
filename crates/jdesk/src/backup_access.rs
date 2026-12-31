//! Checks that only the owner can open a backup folder on a Windows drive.
//!
//! `jdesk status` runs this itself, not the helper: a Windows command that hangs must not hold the helper up.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

const COMMAND_LIMIT: Duration = Duration::from_secs(10);

/// A warning when anyone but the owner can open `folder`, or when its permissions can't be read.
/// `None` when all is well, and for a folder that is not on a Windows drive.
pub async fn warning(folder: &Path) -> Option<String> {
    let windows_path = output("wslpath", &["-w", folder.to_str()?]).await?;
    if !is_on_a_drive(&windows_path) {
        return None;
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
        None => Some(format!(
            "The permissions of the backup folder {windows_path} could not be read."
        )),
        Some(others) if others.is_empty() => None,
        Some(others) => Some(format!(
            "Others can open the backup folder {windows_path}: {}. Run make install BACKUP='{windows_path}' to close it.",
            others.join(", ")
        )),
    }
}

async fn output(program: &str, arguments: &[&str]) -> Option<String> {
    let run = Command::new(program)
        .args(arguments)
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

/// True for `D:\backups`, and false for a folder inside WSL, which Windows sees as `\\wsl.localhost\...`.
fn is_on_a_drive(windows_path: &str) -> bool {
    windows_path.as_bytes().get(1) == Some(&b':')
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

    #[test]
    fn tells_a_drive_from_a_folder_inside_wsl() {
        assert!(is_on_a_drive(r"D:\backups"));
        assert!(!is_on_a_drive(r"\\wsl.localhost\Distro\home"));
    }
}
