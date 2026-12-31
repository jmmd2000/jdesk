//! The number of chats that wait for the user, which the page has in its title.

/// Reads the number of a title such as `(2) Desk · jdesk`. Zero for a title with none.
pub fn waiting_count(title: &str) -> usize {
    let number = title
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(") "))
        .map(|(number, _)| number)
        .filter(|number| number.bytes().all(|byte| byte.is_ascii_digit()));
    number.and_then(|number| number.parse().ok()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_number_in_front_of_a_title_only() {
        assert_eq!(waiting_count("(2) Desk · jdesk"), 2);
        assert_eq!(waiting_count("(12) (3) sheds · jdesk"), 12);
        for title in [
            "",
            "jdesk",
            "Desk (2) · jdesk",
            "\u{2060}(3) sheds · jdesk",
            "(two) sheds · jdesk",
            "(+2) sheds · jdesk",
            "(99999999999999999999999) sheds · jdesk",
        ] {
            assert_eq!(waiting_count(title), 0, "{title}");
        }
    }
}
