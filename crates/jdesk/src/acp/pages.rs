//! Lists that an agent gives in pages.

use serde_json::{Value, json};

/// A list that is read page by page. While there are parameters for a next page, ask for it and `take` the reply.
pub struct Pages {
    name: &'static str,
    items: Vec<Value>,
    cursors: Vec<Value>,
    next: Option<Value>,
}

impl Pages {
    /// The items of a page are under `name`.
    pub fn new(name: &'static str) -> Pages {
        Pages {
            name,
            items: Vec::new(),
            cursors: Vec::new(),
            next: Some(json!({})),
        }
    }

    /// The parameters that ask for the next page. `None` after the last one.
    pub fn next(&mut self) -> Option<Value> {
        self.next.take()
    }

    pub fn take(&mut self, page: &Value) {
        let items = page[self.name].as_array();
        self.items.extend(items.cloned().unwrap_or_default());
        let cursor = page["nextCursor"].clone();
        // An agent that gives a cursor again would never come to an end.
        if cursor.is_null() || self.cursors.contains(&cursor) {
            return;
        }
        self.next = Some(json!({ "cursor": cursor }));
        self.cursors.push(cursor);
    }

    pub fn items(self) -> Vec<Value> {
        self.items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_cursor_to_the_last_page_and_never_in_a_circle() {
        for last in [json!(null), json!("b")] {
            let mut pages = Pages::new("sessions");
            while let Some(params) = pages.next() {
                pages.take(&match params["cursor"].as_str() {
                    None => json!({ "sessions": [1, 2], "nextCursor": "b" }),
                    Some("b") => json!({ "sessions": [3], "nextCursor": "c" }),
                    _ => json!({ "sessions": [4], "nextCursor": last }),
                });
            }
            assert_eq!(pages.items(), [json!(1), json!(2), json!(3), json!(4)]);
        }
    }
}
