//! What an install changes on the PC, as the user reads it before anything happens.

use super::places::Places;
use crate::hold::SERVICE;
use crate::windows::{BackupFolder, TASK_NAME};

/// One line for each change. `uninstall.rs` reverses them.
pub fn list(places: &Places, backup: Option<&BackupFolder>) -> String {
    let mut lines = vec![
        "jdesk makes these changes to your PC:".to_string(),
        format!("  The program: {}", places.program.display()),
        format!(
            "  The interface and the adapters: {}",
            places.support.display()
        ),
        format!("  A service of your user: {SERVICE}"),
        "  Linger for your user, so the service runs with no terminal open".to_string(),
        format!("  The Windows task \"{TASK_NAME}\", which starts WSL when you sign in"),
        "  A name and an icon for its alerts, in the Windows registry of your user".to_string(),
        "  vmIdleTimeout=-1 in .wslconfig, so WSL doesn't stop when it is idle".to_string(),
        format!("  Your chats: {}", places.data.display()),
    ];
    if let Some(folder) = backup {
        lines.push(format!(
            "  The backups: {}, closed to other Windows accounts",
            folder.linux.display()
        ));
    }
    lines.push(format!(
        "To reverse them and keep the chats and the backups: {} uninstall",
        places.program.display()
    ));
    lines.join("\n")
}
