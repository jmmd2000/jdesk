//! Lists that an agent gives in pages.

use serde_json::{Value, json};

/// Asks for one page after another, each with the cursor of the page before, and gives the items under `name`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the helper asks an agent for no list yet")
)]
pub async fn every_page<Failure>(
    name: &str,
    mut ask: impl AsyncFnMut(Value) -> Result<Value, Failure>,
) -> Result<Vec<Value>, Failure> {
    let mut items = Vec::new();
    let mut cursors: Vec<Value> = Vec::new();
    let mut params = json!({});
    loop {
        let page = ask(params).await?;
        items.extend(page[name].as_array().cloned().unwrap_or_default());
        let cursor = page["nextCursor"].clone();
        // An agent that gives a cursor again would never come to an end.
        if cursor.is_null() || cursors.contains(&cursor) {
            return Ok(items);
        }
        params = json!({ "cursor": cursor });
        cursors.push(cursor);
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    #[tokio::test]
    async fn follows_the_cursor_to_the_last_page_and_never_in_a_circle() {
        let ask = |last: Value| {
            async move |params: Value| {
                let page = match params["cursor"].as_str() {
                    None => json!({ "sessions": [1, 2], "nextCursor": "b" }),
                    Some("b") => json!({ "sessions": [3], "nextCursor": "c" }),
                    _ => json!({ "sessions": [4], "nextCursor": last }),
                };
                Ok::<Value, Infallible>(page)
            }
        };
        let all = [json!(1), json!(2), json!(3), json!(4)];
        assert_eq!(
            every_page("sessions", ask(json!(null))).await,
            Ok(all.to_vec())
        );
        assert_eq!(
            every_page("sessions", ask(json!("b"))).await,
            Ok(all.to_vec())
        );
    }
}
