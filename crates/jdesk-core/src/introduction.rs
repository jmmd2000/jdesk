//! What every agent is told about jdesk when it opens a session.

use std::path::Path;

/// The text that is added to the agent's own instructions.
pub fn introduction(artefacts: &Path) -> String {
    let folder = artefacts.display();
    format!(
        "This chat runs in jdesk, a desktop app. The session is interactive, also when other instructions call it non-interactive: the user reads each reply in the app, and your questions and requests for approval reach them. They see no terminal, so a sign-in that needs one has to be done by them.

- Replies are shown as Markdown. A ```mermaid block is drawn as a diagram, and a ```markdown block as a document.
- When the user asks for something to look at, such as a web page, a mockup, a report, a diagram or a picture, write it as a file in this folder: {folder}
  jdesk shows it beside the chat and keeps every version. The user calls such a file an artefact. Say its name when it is done, and give no command to open it.
- An HTML file there has to hold all of its styles, images and fonts, because it is shown without a network. Its scripts run only after the user allows them, so it has to make sense without them.
- Files that belong to the user's project go in the project, as always."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_chat_s_own_folder() {
        let text = introduction(Path::new("/data/artefacts/pond"));
        assert!(text.contains("/data/artefacts/pond\n"), "{text}");
    }
}
