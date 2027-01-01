//! What every agent is told about jdesk: in the request that opens a new session, or in front of a prompt when the
//! session is older than the text.

use std::path::Path;

/// How the text starts when it goes in front of a prompt. It tells the text apart from anything that a user typed, so a
/// change here makes the texts in older sessions show in their chats.
const START: &str = "<system-reminder>\nAbout jdesk, the app that this chat runs in:\n";
/// Claude Code and its adapter hide what is between these two tags.
const END: &str = "</system-reminder>";

/// The text that is added to the agent's own instructions.
pub fn introduction(artefacts: &Path) -> String {
    let folder = artefacts.display();
    format!(
        "This chat runs in jdesk, a desktop app. The session is interactive, also when other instructions call it non-interactive: the user reads each reply in the app, and your questions and requests for approval reach them. They see no terminal, so a sign-in that needs one has to be done by them.

- Replies are shown as Markdown. A ```mermaid block is drawn as a diagram, and a ```markdown block as a document.
- You can make artefacts (also spelled \"artifacts\") here with your usual file tools. You need no artifact tool for it. An artefact is a file that you write in this folder: {folder}
  jdesk shows it beside the chat and keeps every version. Make one when the user asks for an artefact, or for something to look at, such as a web page, a mockup, a report, a diagram or a picture. Say its name when it is done, and give no command to open it.
- An HTML file there has to hold all of its scripts, styles, images and fonts, because it is shown in a sandbox without a network.
- Such a page can give you what the user fills in on it, such as a form, a checklist or a choice between mockups:
  Each time an answer changes, and never on load, it posts all of them: parent.postMessage({{ type: \"answers\", answers: {{ \"Colour\": \"blue\" }} }}, \"*\"). A value is text, a number, a boolean or a list of texts.
  Its fields are empty again after a reload. So on load it adds a listener for \"message\", and then posts {{ type: \"ready\" }}. If there are earlier answers, jdesk replies with them in the same form, and the page fills in the fields that it has.
  Listen to \"input\" and \"change\", because \"submit\" never fires there. The page needs no send button: jdesk shows one under it, and the answers come as the user's next message.
- Files that belong to the user's project go in the project, as always."
    )
}

/// The introduction as a text block in front of a prompt, for a session that has gone on without it.
pub fn late_introduction(introduction: &str) -> String {
    format!(
        "{START}{introduction}\n\nIf you said earlier in this chat that you can't make artefacts, that was wrong.\n{END}"
    )
}

/// The text of a prompt without the late introduction in front of it. `None` when nothing else was in the text.
pub fn without_introduction(text: &str) -> Option<&str> {
    let Some(marked) = text.strip_prefix(START) else {
        return Some(text);
    };
    let Some((_, rest)) = marked.split_once(END) else {
        return Some(text);
    };
    let prompt = rest.trim_start();
    (!prompt.is_empty()).then_some(prompt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_chat_s_own_folder() {
        let text = introduction(Path::new("/data/artefacts/pond"));
        assert!(text.contains("/data/artefacts/pond\n"), "{text}");
    }

    #[test]
    fn only_a_late_introduction_is_taken_out_of_a_prompt() {
        let late = late_introduction(&introduction(Path::new("/data/artefacts/pond")));
        assert_eq!(without_introduction(&late), None);
        let joined = format!("{late}\nCount the jars.");
        assert_eq!(without_introduction(&joined), Some("Count the jars."));

        for typed in [
            "Count the jars.",
            "",
            "<system-reminder>\nCount them.</system-reminder>\nAnd the lids.",
            &format!("What does this say?\n{late}"),
            START,
        ] {
            assert_eq!(without_introduction(typed), Some(typed));
        }
    }
}
