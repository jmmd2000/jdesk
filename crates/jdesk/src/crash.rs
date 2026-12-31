//! A record of each panic, so a crash that nobody saw can be found later.

use std::fs;
use std::panic;
use std::path::PathBuf;

use crate::clock;

/// Makes every panic write a small JSON file into `directory` before the usual message is printed.
pub fn record_panics_in(directory: PathBuf) {
    let usual = panic::take_hook();
    panic::set_hook(Box::new(move |details| {
        let place = details
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line()));
        let record = serde_json::json!({
            "at": clock::now_text(),
            "version": env!("CARGO_PKG_VERSION"),
            "message": details.payload_as_str(),
            "place": place,
        });
        let path = directory.join(format!("{}.json", clock::now_milliseconds()));
        if let Err(error) = fs::write(&path, record.to_string()) {
            eprintln!(
                "jdesk: could not write the crash record {}: {error}",
                path.display()
            );
        }
        usual(details);
    }));
}
