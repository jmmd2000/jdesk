import type { FakeChat } from "./chats.ts";

// Made-up chats whose replies hold diagrams and documents.

const minute = 60_000;

export const drawnChatIDs = { diagrams: "signal-path" };

const signalPath = `The keeper's phone rings only when the queue has given up. This is the path of one alert:

\`\`\`mermaid
flowchart LR
  A[Tide table] --> B{High tide?}
  B -->|yes| C[Queue]
  B -->|no| A
  C --> D[Sender]
  D -->|sent| E[(Log)]
  D -->|failed| F{Third try?}
  F -->|no| C
  F -->|yes| G[Keeper's phone]
\`\`\`

And who talks to whom:

\`\`\`mermaid
sequenceDiagram
  Schedule->>Queue: Alert for 06:40
  Queue->>Sender: First try
  Sender-->>Queue: No answer
  Queue->>Sender: Second try, 2 s later
  Sender-->>Queue: Sent
\`\`\`

\`\`\`mermaid
pie title Alerts in December
  "Sent at once" : 41
  "Second try" : 6
  "Gave up" : 1
\`\`\`

\`\`\`typescript
// Wait before trying again.
function retryAfter(attempt: number) {
  return attempt < 3 ? "retry" : "stop";
}
\`\`\`

A draft for the handbook:

\`\`\`\`markdown
# When an alert fails

1. Read the last line of the **log**.
2. Send it again with \`npm run send\`.

| Try | Wait |
| --- | --- |
| 2 | 2 s |
| 3 | 8 s |

\`\`\`typescript
// Wait before trying again.
function retryAfter(attempt: number) {
  return attempt < 3 ? "retry" : "stop";
}
\`\`\`

\`\`\`\``;

const faulty = `This one has a fault:

\`\`\`mermaid
flowchart LR
  A[Bell] -->
\`\`\`

And this one tries to do more than draw:

\`\`\`mermaid
%%{init: {"themeVariables": {"lineColor": "url(https://example.com/seen.png)"}}}%%
flowchart LR
  A["<img src=x onerror=alert(1)>"] --> B[Bell]
  click B "javascript:alert(1)"
  style B fill:#3a5a9a
\`\`\``;

export const drawnChats: FakeChat[] = [
  {
    ...{ id: drawnChatIDs.diagrams, title: "Signal path", project: "lighthouse", age: 70 * minute, isUnread: true },
    segments: [
      {
        agent: "claude",
        age: 75 * minute,
        turns: [
          { prompt: "Draw a faulty diagram.", steps: [{ reply: faulty }] },
          { prompt: "Draw the path of an alert.", steps: [{ reply: signalPath }] },
        ],
      },
    ],
  },
];
