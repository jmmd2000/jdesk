//! Made-up programs for the tests, here and in `tests`.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Writes a program that a test runs. Linux refuses to run a file that is open for writing, and a process that another
/// test starts at that moment holds this one's open files for a while. So a process of its own writes it.
pub fn write_program(path: &Path, text: impl AsRef<[u8]>) {
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    writer
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_ref())
        .unwrap();
    assert!(writer.wait().unwrap().success());
}
