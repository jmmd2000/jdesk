import fc from "fast-check";
import { describe, expect, test } from "vitest";
import type { MessageRow, TableRow } from "$lib/messages/rows";
import { chatRow } from "$lib/messages/testRows";
import { RowStore } from "./rowStore";

function messageRow(columns: Partial<MessageRow> = {}): TableRow {
  return {
    table: "message",
    row: { id: "message-1", change: 1, turn_id: "turn-1", chat_id: "chat-1", position: 1, role: "agent", subagent_id: null, attachments: [], text: "", final: false, ...columns },
  };
}

function storeWithChat(before: number | null = null): RowStore {
  const store = new RowStore();
  store.setHistory("chat-1", { status: "ready", before });
  return store;
}

function textOf(store: RowStore): string | undefined {
  return store.chatRows("chat-1").messages[0]?.text;
}

describe("rows", () => {
  test("the newest copy of each row is kept, whatever order the copies arrive in", () => {
    const copy = fc.record({ id: fc.constantFrom("a", "b", "c"), change: fc.integer({ min: 1, max: 20 }) });
    fc.assert(
      fc.property(fc.array(copy, { maxLength: 30 }), copies => {
        const store = storeWithChat();
        store.apply(copies.map(({ id, change }) => messageRow({ id, change, text: `${id} at ${change}` })));
        const held = store.chatRows("chat-1").messages.map(message => message.text);
        const newest = ["a", "b", "c"].flatMap(id => {
          const changes = copies.filter(candidate => candidate.id === id).map(candidate => candidate.change);
          return changes.length === 0 ? [] : [`${id} at ${Math.max(...changes)}`];
        });
        expect(held.toSorted()).toEqual(newest);
      })
    );
  });

  test("only a session that jdesk runs has times", () => {
    const store = storeWithChat();
    const turn = { change: 1, position: 1, kind: "prompt", status: "ended", stalled: false, error: null, started_at: 1 } as const;
    const segment = {
      change: 1,
      chat_id: "chat-1",
      position: 1,
      agent: "claude",
      fork_of: null,
      read_short: false,
      messages_only: false,
      hidden: false,
      options: null,
      commands: null,
      started_at: 1,
    } as const;
    for (const source of ["live", "read", "load"] as const) {
      store.apply([
        { table: "segment", row: { ...segment, id: source, source } },
        { table: "turn", row: { ...turn, id: `turn of ${source}`, segment_id: source } },
      ]);
    }
    expect(["live", "read", "load"].map(source => store.hasTimes(`turn of ${source}`))).toEqual([true, false, false]);
  });

  test("messages of a chat that is not opened are not held", () => {
    const store = storeWithChat();
    store.apply([messageRow({ chat_id: "chat-2" })]);
    store.setHistory("chat-2", { status: "ready", before: null });
    expect(store.chatRows("chat-2").messages).toEqual([]);
  });

  test("a changed row before the loaded pages waits until its page is loaded", () => {
    const store = storeWithChat(50);
    store.apply([messageRow({ id: "old", position: 10 }), messageRow({ id: "new", position: 50 })]);
    expect(store.chatRows("chat-1").messages.map(message => message.id)).toEqual(["new"]);
    store.setHistory("chat-1", { status: "ready", before: 1 });
    expect(store.chatRows("chat-1").messages.map(message => message.id)).toEqual(["old", "new"]);
  });

  test("a change to a file from before the loaded pages is listed, and stays out of the thread", () => {
    const store = storeWithChat(50);
    const diff = { path: "/srv/garden/plan.md", added: 1, removed: 0, diff_hash: "a".repeat(64) };
    const toolCall = {
      ...{
        id: "call-1",
        change: 1,
        turn_id: "turn-1",
        chat_id: "chat-1",
        position: 10,
        agent_tool_id: "call",
        subagent_id: null,
        subagent_title: null,
        kind: "edit",
        title: "Edit",
        status: "completed",
      },
      ...{ locations: [], diffs: [diff], long_running: false, started_at: 0, ended_at: 1 },
    };
    store.apply([
      { table: "tool_call", row: toolCall },
      { table: "tool_call", row: { ...toolCall, id: "call-2", status: "failed" } },
    ]);
    expect(store.changingCalls("chat-1").map(row => row.id)).toEqual(["call-1"]);
    expect(store.chatRows("chat-1").toolCalls).toEqual([]);
  });

  test("dropping a chat's rows leaves its own row and the other chats", () => {
    const store = storeWithChat();
    store.setHistory("chat-2", { status: "ready", before: null });
    const segment = {
      change: 1,
      position: 0,
      agent: "codex",
      source: "live",
      fork_of: null,
      read_short: false,
      messages_only: false,
      hidden: false,
      options: null,
      commands: null,
      started_at: 0,
    } as const;
    const turn = { change: 1, position: 1, kind: "prompt", status: "ended", stalled: false, error: null, started_at: 0 } as const;
    store.apply([
      { table: "chat", row: chatRow() },
      { table: "segment", row: { ...segment, id: "segment-1", chat_id: "chat-1" } },
      { table: "segment", row: { ...segment, id: "segment-2", chat_id: "chat-2" } },
      { table: "turn", row: { ...turn, id: "turn-1", segment_id: "segment-1" } },
      { table: "turn", row: { ...turn, id: "turn-2", segment_id: "segment-2" } },
      messageRow({ id: "one" }),
      messageRow({ id: "two", chat_id: "chat-2" }),
    ]);
    store.dropChatRows("chat-1");
    expect(store.findChat("chat-1")).toBeDefined();
    expect(store.findHistory("chat-1")).toBeUndefined();
    expect(store.chatRows("chat-1").messages).toEqual([]);
    expect(store.chatRows("chat-1").segments).toEqual([]);
    expect([...store.chatRows("chat-2").turns.keys()]).toEqual(["turn-2"]);
    expect(store.chatRows("chat-2").messages.map(message => message.id)).toEqual(["two"]);
  });
});

test("an older layout doesn't replace a newer one, whichever way it arrives", () => {
  const dock = { is_open: true, panels: [], width: null };
  const row = (change: number) => ({ id: "layout", change, layout: { docks: { left: dock, right: dock, bottom: dock }, folded: [], hidden: [], projects: [], artefact_width: null } });
  const store = new RowStore();
  store.apply([{ table: "layout", row: row(9) }]);
  store.setLayout(row(4));
  store.apply([{ table: "layout", row: row(5) }]);
  store.setLayout(null);
  expect(store.layout?.change).toBe(9);
});

describe("approvals", () => {
  const approval = {
    ...{ id: "approval-1", change: 7, turn_id: "turn-1", chat_id: "chat-1", position: 2, tool_call_id: null, subagent_title: null },
    ...{ asked_at: 0, answered_at: null, kind: "execute", title: "ls", command: "ls", locations: [], options: [], answer: null, extra: {} },
  };

  test("one that waits is held for a chat that is not opened, until it is answered", () => {
    const store = new RowStore();
    store.apply([{ table: "approval", row: approval }]);
    expect(store.openRequests("chat-1").map(request => request.row.id)).toEqual(["approval-1"]);
    store.apply([{ table: "approval", row: { ...approval, change: 8, answered_at: 1, answer: "allow" } }]);
    expect(store.openRequests("chat-1")).toEqual([]);
  });

  test("a chat's latest change leaves out its own row, which changes each time it is marked as seen", () => {
    const store = storeWithChat();
    store.apply([messageRow({ change: 5 }), { table: "approval", row: approval }, { table: "chat", row: chatRow({ change: 20 }) }]);
    expect(store.latestChange("chat-1")).toBe(7);
  });
});

describe("a reply being written", () => {
  test("new text is added at its offset", () => {
    const store = storeWithChat();
    store.apply([messageRow({ text: "The queue" })]);
    store.applyStream({ id: "message-1", offset: 9, text: " is in" });
    expect(textOf(store)).toBe("The queue is in");
  });

  test("text that is held already never shortens the reply", () => {
    const store = storeWithChat();
    store.apply([messageRow({ text: "The queue is in" })]);
    store.applyStream({ id: "message-1", offset: 3, text: " queue" });
    expect(textOf(store)).toBe("The queue is in");
  });

  test("text that starts past the end of the copy held leaves no gap", () => {
    const store = storeWithChat();
    store.apply([messageRow({ text: "The" })]);
    store.applyStream({ id: "message-1", offset: 9, text: " is in" });
    expect(textOf(store)).toBe("The");
  });

  test("a finished reply takes no more text", () => {
    const store = storeWithChat();
    store.apply([messageRow({ text: "Done", final: true })]);
    store.applyStream({ id: "message-1", offset: 4, text: " and more" });
    expect(textOf(store)).toBe("Done");
  });
});
