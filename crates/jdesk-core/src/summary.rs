//! The summary that a chat's agent writes when the user asks for one.

/// What the agent is asked. The interface finds the summary's sections by these headings.
pub const SUMMARY_PROMPT: &str = "Write a summary of this chat, for someone who goes on with the work and has not read it. \
Give it these three headings, in this order: `## Done`, `## Decided` and `## Left`. \
Under each, say in short points what was finished, what was decided and why, and what is still to do. \
Reply with the summary and nothing else. Don't use any tools and don't change any files.";

const START: &str = "This is the latest summary from an earlier chat in this project.";
const END: &str = "(End of the summary.)";

/// What a new chat's agent is told before its first prompt, when the user sends a summary along.
pub fn summary_text(summary: &str) -> String {
    format!("{START}\n\n{summary}\n\n{END}")
}
