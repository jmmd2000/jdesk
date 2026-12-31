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
