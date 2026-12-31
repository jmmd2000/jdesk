//! What an install changes on the PC, as the user reads it before anything happens.

use super::places::Places;
use super::record::Record;
use crate::hold::SERVICE;
use crate::windows::{BackupFolder, TASK_NAME};

/// One line for each change. `uninstall.rs` reverses them.
pub fn list(places: &Places, earlier: Option<&Record>, backup: Option<&BackupFolder>) -> String {
    let mut lines = vec![
        "jdesk makes these changes to your PC:".to_string(),
        format!("  The program: {}", places.program.display()),
        format!(
            "  The interface and the adapters: {}",
            places.support.display()
        ),
        format!("  A service of your user: {SERVICE}"),
        "  Linger for your user. It starts your services when WSL starts, and does not keep WSL running".to_string(),
        format!("  Your chats: {}", places.data.display()),
    ];
    if earlier.is_some_and(|record| record.in_background) {
        lines.push(format!(
            "  The Windows task \"{TASK_NAME}\" stays, because jdesk runs in the background"
        ));
    }
    if earlier.is_some_and(|record| record.wsl_config.is_some()) {
        lines.push("  vmIdleTimeout in .wslconfig goes back to what it was".to_string());
    }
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
