//! Linger, which has the user's own systemd run without a login.

use super::places::Places;
use super::record::Record;
use super::user_name;
use crate::command;
use crate::error::HelperError;

/// Has the user's systemd start with WSL, also when WSL does not count the user as logged in. It does not keep WSL up.
pub fn turn_on(places: &Places, record: &mut Record) -> Result<(), HelperError> {
    let user = user_name()?;
    // It fails for a user who is not logged in, as is usual in WSL, unless linger is on.
    let linger = command::run(
        "loginctl",
        &["show-user", &user, "--property=Linger", "--value"],
    );
    if linger.is_ok_and(|linger| linger == "yes") {
        return Ok(());
    }
    record.linger_turned_on = true;
    record.save(&places.record)?;
    command::run("loginctl", &["enable-linger", &user])?;
    Ok(())
}

/// A user who is not logged in, as is usual in WSL, has a systemd of their own only while linger is on. Turning it off
/// stops that systemd at once, with every service and scope in it. So it stays on while anything else runs there.
pub fn turn_off(user: &str) -> Result<(), HelperError> {
    let sessions = command::run(
        "loginctl",
        &["show-user", user, "--property=Sessions", "--value"],
    );
    let has_session = sessions.is_ok_and(|sessions| !sessions.is_empty());
    let others = if has_session {
        Vec::new()
    } else {
        other_units()?
    };
    if others.is_empty() {
        command::run("loginctl", &["disable-linger", user])?;
        println!("Turned linger off for {user}");
        return Ok(());
    }
    println!(
        "Left linger on for {user}, because turning it off now would stop: {}",
        others.join(", ")
    );
    println!("To turn it off when they may stop: loginctl disable-linger {user}");
    Ok(())
}

/// What runs in the user's systemd, without the two units that are always there.
fn other_units() -> Result<Vec<String>, HelperError> {
    let list = command::run(
        "systemctl",
        &[
            "--user",
            "list-units",
            "--type=service,scope",
            "--state=running",
            "--plain",
            "--no-legend",
            "--full",
        ],
    )?;
    let names = list.lines().filter_map(|line| line.split(' ').next());
    let others = names.filter(|name| !["", "init.scope", "dbus.service"].contains(name));
    Ok(others.map(str::to_string).collect())
}
