//! The daily backup: whether it is made, where it goes and which folders it refuses.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

#[path = "common/agent.rs"]
mod agent;
#[path = "common/browser.rs"]
mod browser;
mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use agent::Desk;
use serde_json::{Value, json};

fn state(desk: &mut Desk) -> Value {
    desk.client.result("settings.get", json!({}))["backup"].clone()
}

fn set_folder(desk: &mut Desk, folder: &Path) -> Value {
    let params = json!({ "folder": folder });
    desk.client.ask("backup.setFolder", params)
}

/// Has a backup made and gives what became of it.
fn back_up(desk: &mut Desk) -> Value {
    desk.client.result("backup.run", json!({}));
    desk.wait_until(|desk| state(desk)["is_running"] == false);
    state(desk)
}

/// The daily copies in a folder.
fn copies(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let mut paths: Vec<PathBuf> = entries.map(|entry| entry.unwrap().path()).collect();
    paths.retain(|path| path.extension().is_some_and(|end| end == "sqlite"));
    paths
}

#[test]
fn a_new_folder_gets_the_next_backup_and_the_old_one_stays_as_it_is() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open();
    desk.wait_until(|desk| state(desk)["last_at"].is_number());
    let first = home.path().join("one/two");
    let changed = set_folder(&mut desk, &first);
    let inside = desk.helper.data().join("backups/daily");
    assert_eq!(changed["result"]["old_folder"], json!(inside));
    let mode = first.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    assert_eq!(fs::read_dir(&first).unwrap().count(), 0);
    assert_eq!(state(&mut desk)["last_at"], Value::Null);

    let made = back_up(&mut desk);
    assert_eq!(
        [&made["folder"], &made["is_elsewhere"], &made["problem"]],
        [&json!(first), &json!(true), &Value::Null]
    );
    assert_eq!(copies(&first).len(), 1);
    let bytes = copies(&first)[0].metadata().unwrap().len();
    assert_eq!(made["bytes"], bytes);

    let old_copy = copies(&first).remove(0);
    fs::write(&old_copy, "an old copy").unwrap();
    let second = home.path().join("second");
    let changed = set_folder(&mut desk, &second);
    assert_eq!(changed["result"]["old_folder"], json!(first));
    back_up(&mut desk);
    assert_eq!(copies(&second).len(), 1);
    assert_eq!(fs::read_to_string(&old_copy).unwrap(), "an old copy");
    assert_eq!(copies(&inside).len(), 1);

    // The same folder again is no change. The choice stays after a restart.
    let same = set_folder(&mut desk, &second);
    assert_eq!(same["result"]["old_folder"], Value::Null);
    desk.helper.restart();
    desk.client = desk.helper.connect();
    assert_eq!(state(&mut desk)["folder"], json!(second));
    assert!(state(&mut desk)["last_at"].is_number());
    desk.close();
}

#[test]
fn a_folder_that_can_take_no_backup_is_refused_with_the_reason() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open();
    let before = state(&mut desk)["folder"].clone();
    let others = home.path().join("others");
    fs::create_dir(&others).unwrap();
    fs::write(others.join("photo.jpg"), "").unwrap();
    let file = home.path().join("file");
    fs::write(&file, "").unwrap();
    let closed = home.path().join("closed");
    fs::create_dir(&closed).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o500)).unwrap();
    let link = home.path().join("link");
    std::os::unix::fs::symlink(desk.helper.data(), &link).unwrap();
    for (folder, reason) in [
        (PathBuf::from("backups"), "full path"),
        (others, "holds other files"),
        (file, "is a file"),
        (closed.clone(), "can't write"),
        (closed.join("new"), "can't be made"),
        (desk.helper.data().join("new"), "inside jdesk's own data"),
        (link.join("new"), "inside jdesk's own data"),
        // No PC has a drive of this name mounted by its letter in the tests.
        (PathBuf::from(r"Q:\jdesk"), "The drive Q: isn't there"),
        (PathBuf::from(r"Q:\"), "whole drive"),
    ] {
        let error = set_folder(&mut desk, &folder)["error"].clone();
        assert_eq!(error["data"]["code"], "backup_folder_refused", "{error}");
        let message = error["message"].as_str().unwrap();
        assert!(message.contains(reason), "{message}");
        assert_eq!(state(&mut desk)["folder"], before);
    }
    assert!(!desk.helper.data().join("new").exists());
    desk.close();
}

#[test]
fn a_folder_that_disappears_is_not_made_again() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("drive/jdesk");
    let mut desk = Desk::open();
    set_folder(&mut desk, &folder);
    back_up(&mut desk);
    fs::rename(home.path().join("drive"), home.path().join("away")).unwrap();

    let failed = back_up(&mut desk);
    assert_eq!(
        [&failed["is_there"], &failed["free_bytes"]],
        [&json!(false), &Value::Null]
    );
    assert!(failed["problem"].as_str().unwrap().contains("isn't there"));
    assert!(!home.path().join("drive").exists());
    assert!(desk.status().contains("so no backup is made"));

    fs::rename(home.path().join("away"), home.path().join("drive")).unwrap();
    let made = back_up(&mut desk);
    assert_eq!([&made["problem"], &made["failed_at"]], [&Value::Null; 2]);
    let log = desk.close_and_read_log();
    assert_eq!(log.matches(" error ").count(), 1, "{log}");
}

#[test]
fn with_the_daily_backup_off_one_is_made_only_when_it_is_asked_for() {
    let home = tempfile::tempdir().unwrap();
    let mut desk = Desk::open();
    desk.wait_until(|desk| state(desk)["last_at"].is_number());
    let off = json!({ "settings": { "backup": { "is_on": false } } });
    desk.client.result("settings.set", off);
    let folder = home.path().join("jdesk");
    set_folder(&mut desk, &folder);
    // A start makes the backup that is due.
    desk.helper.restart();
    desk.client = desk.helper.connect();
    desk.wait_until(|desk| desk.status().contains("The daily backup is off"));
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert_eq!(copies(&folder).len(), 0);
    assert!(!desk.status().contains("No backup has been made"));
    let inside = desk.helper.data().join("backups/daily");
    assert_eq!(copies(&inside).len(), 1);

    back_up(&mut desk);
    assert_eq!(copies(&folder).len(), 1);
    desk.close();
}

#[test]
fn a_variable_sets_the_folder_whatever_was_chosen() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().display().to_string();
    let mut desk = Desk::open_with(vec![("JDESK_BACKUP", folder.clone())]);
    let refused = set_folder(&mut desk, &home.path().join("other"));
    assert_eq!(refused["error"]["data"]["code"], "backup_folder_refused");
    let state = state(&mut desk);
    assert_eq!(
        [&state["folder"], &state["variable"]],
        [&json!(folder), &json!("JDESK_BACKUP")]
    );
    assert!(!home.path().join("other").exists());
    desk.close();
}
