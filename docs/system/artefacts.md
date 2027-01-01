---
title: Artefacts
tags: [ai_made, jdesk, docs]
---

# Artefacts

An artefact is a file that an agent makes for the user to look at, such as a report or a mockup. The helper keeps every version of it.

## The folder

Each chat has a folder of its own, `artefacts/<chat>/` in the data folder. It is made when the chat's agent starts. The agent gets it in three ways:

| Way                                                      | For                                               |
| -------------------------------------------------------- | ------------------------------------------------- |
| `additionalDirectories` in `session/new` and in `resume` | The agent's own file tools may write there        |
| The [introduction](agents.md#the-introduction)           | The agent knows what the folder is for            |
| The variable `JDESK_ARTEFACTS`                           | The agent, and every command it runs, can find it |

## Versions

```mermaid
flowchart LR
  file[An agent writes a file] --> event[The file system tells of it]
  event --> quiet[Wait until the folder is quiet for 500 ms]
  quiet --> look[Look through the whole folder]
  look --> same{Same content as the newest version?}
  same -- yes --> nothing[Nothing]
  same -- no --> keep["Content file, and an artefact_version row"]
```

- A folder that is never quiet is looked through after 5 seconds.
- A new version gets the turn that ran when the file changed. The time is the file's `ctime`, which no program can set. When no turn fits, the turn that runs now is taken.
- At its start the helper looks through every folder, so it finds what changed while it was stopped.
- A version's bytes are a content file, and are backed up like any other.
- A file that is deleted keeps its versions.

The helper passes over some files:

| Passed over                       | Reason                              |
| --------------------------------- | ----------------------------------- |
| A link                            | It may lead out of the folder       |
| A name that starts with a dot     | Programs give such names to copies  |
| A name that is not UTF-8          | It can't be sent to the interface   |
| A file over 50 MB                 | Each version is kept whole          |
| Any after the first 500 in a chat | The folder was filled with packages |
| A file more than 8 folders deep   | The same                            |

A file that is too large, or one too many, leaves a line in the log, once for each chat.

## Kinds

| Kind       | Files                                              |
| ---------- | -------------------------------------------------- |
| `image`    | PNG, JPEG, GIF and WebP, by their first bytes      |
| `markdown` | Text with a name that ends in `.md` or `.markdown` |
| `html`     | Text with a name that ends in `.html` or `.htm`    |
| `text`     | Any other UTF-8 text                               |
| `other`    | Anything else                                      |

## HTML pages

An agent can put anything in a page, so the interface never shows one as its own. The helper has a second port that shows pages and does nothing else.

```mermaid
sequenceDiagram
  participant Interface
  participant Helper
  participant Port as Port for artefacts
  Interface->>Helper: artefact.open
  Helper->>Helper: make an address with 32 random bytes
  Helper-->>Interface: the address
  Interface->>Port: open it in a sandboxed frame
  Port->>Port: drop the address
  Port-->>Interface: the page, shut off by its headers
```

An address works once, within 60 seconds. It keeps the scripts setting of the moment it was made. Any other request gets 404: another path, another method than `GET`, and a `Host` that is not the port's own.

| Header                                                       | What it does                                                                                                  |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| `Content-Security-Policy: sandbox`                           | Gives the page an origin of its own, with no storage and no cookies, also in a tab of its own                 |
| `default-src 'none'` in the same policy                      | Lets it load nothing. Styles have to be in the page, and images, fonts and sound have to be `data:` addresses |
| `frame-ancestors` in the same policy                         | Lets only the interface put it in a frame                                                                     |
| `Connection-Allowlist: ()`                                   | Lets it connect to nothing                                                                                    |
| `Permissions-Policy`                                         | Takes away the camera, the microphone, the place, the screen and the clipboard                                |
| `Referrer-Policy`, `Cache-Control`, `X-DNS-Prefetch-Control` | Leave no trace of the address, and look up no names                                                           |

**Scripts** are on. `artefact.setScripts` turns them off for every version of one page. With them on, the policy has `sandbox allow-scripts` and `script-src 'unsafe-inline'`. It never has `allow-same-origin`.

**`Connection-Allowlist`** covers what a content policy does not: WebRTC, name lookups and links. An empty list allows no connection, and WebRTC is blocked unless the header allows it. Chrome has it from version 152. A browser without it passes over it, and the content policy alone then holds. See [Chrome's announcement](https://developer.chrome.com/blog/connection-allowlist-announcement) and [Chrome's guide](https://developer.chrome.com/docs/modern-web-guidance/guides/security/restrict-outbound-connections).

## Answers

A page can say what the user filled in on it, and jdesk can take that to the chat that made the page. It works on any page: a form, a choice between mockups, a checklist. There are two messages, and a page has no other way to reach jdesk.

| Message                                                        | When                        | What jdesk does                                                                    |
| -------------------------------------------------------------- | --------------------------- | ---------------------------------------------------------------------------------- |
| `parent.postMessage({ type: "answers", answers: { … } }, "*")` | Each time an answer changes | Shows them under the page and keeps them                                           |
| `parent.postMessage({ type: "ready" }, "*")`                   | Once, when the page opens   | Posts the last answers back as `{ type: "answers", answers: … }`, if there are any |

```mermaid
sequenceDiagram
  actor User
  participant Page
  participant Interface
  participant Helper
  Page->>Interface: ready
  Interface->>Page: the last answers
  User->>Page: fills something in
  Page->>Interface: answers
  Interface->>Helper: artefact.saveAnswers, half a second after the last change
  User->>Interface: View
  Note over Interface: The exact text, which no longer changes
  User->>Interface: Send
  Interface->>Helper: chat.prompt, as any message of the user
  Interface->>Helper: artefact.saveAnswers, with what was sent
```

**Only the user sends.** Nothing that a page posts sends a message, and "Send" is only in the interface's own dialog. The text on show stays as it is when the page changes its answers. The dialog then says so and offers the newer text.

**The message** names the file and the version, and says that the names are the page's own words. Each answer is one line, with the name and the value as JSON. A character that can't be seen is written out, such as `\u202e`. So are `@` and `$`, as `\u0040` and `\u0024`. Claude Code puts a file in the prompt by itself when the text has `@` and its path, and Codex does the same with a skill for `$` and its name. A `/` or a `!` in an answer runs nothing, because the message starts with its own fixed line.

**What is heard.** Only the window of the frame itself, so not a frame inside the page. The answers are a flat list of names, each with a text, a number, yes or no, or a list of texts. There are at most 200 names and 8 KB as they are sent. Anything else is passed over, and the helper checks the answers again.

**What is kept.** `artefact.answers` has the last answers, over all versions of the file, and `artefact.sent_answers` the last ones that were sent. A new version of a page gets the answers of the one before, and uses the names it knows. With two windows the last save wins. Answers that were not sent are in no summary, handover or search.

**No answers** come from a page with its scripts off, in a tab of its own or in a small picture. A page has nothing to send until it has posted in the frame that is open, so kept answers never go out as those of another version. An archived chat takes none.

A form's `submit` event never fires, because the sandbox has no `allow-forms`.
