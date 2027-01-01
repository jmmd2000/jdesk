import type { ApprovalRow, Attachment, MessageRow, QuestionAnswer, QuestionRow, ToolCallRow, TurnRow } from "../../src/lib/messages/rows.ts";
import { approvalOptions } from "./agents.ts";
import { ApiError } from "./apiError.ts";
import { findRequests, type ApprovalRequest } from "./approvalRequests.ts";
import { baitChatID } from "./chats.ts";
import { takeText } from "./handover.ts";
import type { FakeRecord } from "./record.ts";

// Made-up agents that answer. What a prompt says decides what its turn does:
// "command" asks for approval, "choose" asks a question, "wait" runs until it is stopped, and "fail" ends badly. A slash command and the files of a message are named in the reply.

const wordInterval = 60;
/** How long an agent takes to start its next step. */
const stepDelay = 1_500;
/** The whole row of a growing reply is sent once for this many words. */
const wordsPerSave = 3;
/** Long enough to be seen. A real agent stops in under a second. */
const cancelDelay = 3_000;

const calendarForm = {
  type: "object",
  properties: {
    question_0: {
      type: "string",
      title: "Calendar",
      oneOf: [
        { const: "North wall", title: "North wall", description: "Prunes a week later." },
        { const: "South wall", title: "South wall", description: "Prunes at the first thaw." },
      ],
    },
    question_0_custom: { type: "string", title: "Other", description: "Type your own answer, or add a note to the option you chose above (optional)." },
  },
};

/** Two of the choices have one value. */
const repeatingForm = { type: "object", properties: { question_0: { type: "string", title: "Calendar", enum: ["North wall", "North wall"] } } };

type Stream = (message: { id: string; offset: number; text: string }) => void;

/** Runs the turns of the made-up chats, with the queue rules of the real helper. */
export class FakeTurns {
  private readonly record: FakeRecord;
  private readonly stream: Stream;
  /** The timer that types a chat's reply. */
  private readonly typing = new Map<string, ReturnType<typeof setInterval>>();
  private readonly submitted = new Map<string, string>();
  private count = 0;

  constructor(record: FakeRecord, stream: Stream) {
    this.record = record;
    this.stream = stream;
  }

  newID(name: string): string {
    this.count += 1;
    return `${name}-${this.count}`;
  }

  /** The chat that a message with this ID went to. */
  findSubmitted(promptID: string | null | undefined): string | undefined {
    return this.submitted.get(promptID ?? "");
  }

  /** Puts a message in the queue. One that comes again with the same ID is left out. */
  submit(chatID: string, prompt: { promptID?: string | null; text: string; attachments: Attachment[]; intoTurn?: boolean | null }): void {
    const { text, attachments } = prompt;
    const promptID = prompt.promptID ?? this.newID("prompt");
    if (this.submitted.has(promptID)) return;
    this.submitted.set(promptID, chatID);
    const { queue, state } = this.record.findChat(chatID);
    const goesIn = prompt.intoTurn === true && state !== "idle" && state !== "stopping" && !text.startsWith("/");
    this.record.updateChat(chatID, { queue: [...queue, { id: promptID, text, attachments, goes_in: goesIn }], last_activity_at: Date.now() });
    if (goesIn) setTimeout(() => this.takeMessages(chatID), stepDelay);
    this.sendNext(chatID);
  }

  /** The agent starts its next step, and puts what it was given before that in the thread. */
  private takeMessages(chatID: string): void {
    const turnID = this.record.findRunningTurn(chatID)?.id;
    if (turnID === undefined) return;
    const { queue } = this.record.findChat(chatID);
    const taken = queue.filter(prompt => prompt.goes_in);
    if (taken.length === 0) return;
    this.record.updateChat(chatID, { queue: queue.filter(prompt => !prompt.goes_in) });
    for (const { id, text, attachments } of taken) this.saveMessage(chatID, turnID, { id, role: "user", text, attachments });
  }

  removePrompt(chatID: string, promptID: string): void {
    const held = this.record.findChat(chatID).queue;
    const queue = held.filter(prompt => prompt.id !== promptID);
    if (queue.length === held.length) throw new ApiError("not_queued");
    this.record.updateChat(chatID, { queue, queue_held: this.record.findChat(chatID).queue_held && queue.length > 0 });
  }

  releaseQueue(chatID: string): void {
    this.record.updateChat(chatID, { queue_held: false });
    this.sendNext(chatID);
  }

  /** Puts a whole message at the end of a chat. */
  private saveMessage(chatID: string, turnID: string, message: Pick<MessageRow, "role" | "text"> & { id?: string; attachments?: Attachment[] }): void {
    const { id = turnID, role, text, attachments = [] } = message;
    const row = { id: `${id}-${role}`, turn_id: turnID, chat_id: chatID, position: this.record.nextPosition(chatID), role, subagent_id: null, text, attachments, final: true };
    this.record.save({ table: "message", row });
  }

  /** A turn has to be named. None of the made-up agents leaves work in the background, which null stands for. */
  cancel(chatID: string, turnID: string | null): void {
    const chat = this.record.findChat(chatID);
    if (this.record.findRunningTurn(chatID)?.id !== turnID || chat.state === "idle" || chat.state === "stopping") throw new ApiError("not_running");
    clearInterval(this.typing.get(chatID));
    this.closeRequests(chatID);
    this.record.updateChat(chatID, { state: "stopping" });
    setTimeout(() => this.closeTurn(chatID, { status: "cancelled" }), cancelDelay);
  }

  answerApproval(id: string, optionID: string): void {
    const approval = this.record.list("approval").find(row => row.id === id);
    if (!approval || approval.answered_at !== null) throw new ApiError("already_answered");
    // Another window answers this chat's approval just before the one that asks.
    const isLate = approval.chat_id === baitChatID;
    this.record.save({ table: "approval", row: { ...approval, answered_at: Date.now(), answer: isLate ? "allow-once" : optionID } });
    const isWaiting = this.record.list("approval").some(row => row.turn_id === approval.turn_id && row.answered_at === null);
    if (!isWaiting) this.carryOn(approval, "That is done, and nothing else needed changing.");
    if (isLate) throw new ApiError("already_answered");
  }

  answerQuestion(id: string, answer: QuestionAnswer): void {
    const question = this.record.list("question").find(row => row.id === id);
    if (!question || question.answered_at !== null) throw new ApiError("already_answered");
    this.record.save({ table: "question", row: { ...question, answered_at: Date.now(), answer } });
    this.carryOn(question, answer.action === "accept" ? "Thanks. I'll go with that." : "Then I'll leave both calendars as they are.");
  }

  /** Types a reply a word at a time. */
  type(chatID: string, text: string, whenDone: () => void): void {
    const id = this.newID("reply");
    const turnID = this.record.findRunningTurn(chatID)?.id ?? "";
    const row: Omit<MessageRow, "change" | "text" | "final"> = { id, turn_id: turnID, chat_id: chatID, position: this.record.nextPosition(chatID), role: "agent", subagent_id: null, attachments: [] };
    const words = text.split(/(?<=\s)/);
    let typed = "";
    let count = 0;
    this.record.save({ table: "message", row: { ...row, text: "", final: false } });
    const timer = setInterval(() => {
      const word = words[count];
      this.stream({ id, offset: typed.length, text: word });
      typed += word;
      count += 1;
      const isLast = count === words.length;
      if (isLast || count % wordsPerSave === 0) this.record.save({ table: "message", row: { ...row, text: typed, final: isLast } });
      if (!isLast) return;
      clearInterval(timer);
      this.record.updateChat(chatID, { activity: text.split("\n")[0] });
      whenDone();
    }, wordInterval);
    this.typing.set(chatID, timer);
  }

  /** Sends the first message that waits, if the chat is free and the queue is not held. */
  private sendNext(chatID: string): void {
    const chat = this.record.findChat(chatID);
    const [prompt, ...rest] = chat.queue;
    if (!prompt || chat.state !== "idle" || chat.queue_held) return;
    const now = Date.now();
    // An agent names its chat once it has the first prompt.
    const title = chat.title ?? prompt.text.slice(0, 60);
    this.record.updateChat(chatID, { title, queue: rest, state: "working", turn_started_at: now, last_activity_at: now });
    const place = { segment_id: this.record.findSegment(chatID).id, position: this.record.nextPosition(chatID) };
    this.record.save({ table: "turn", row: { ...place, id: prompt.id, kind: "prompt", status: "running", stalled: false, error: null, started_at: now } });
    const handover = takeText(chatID);
    if (handover !== undefined) this.saveMessage(chatID, prompt.id, { role: "handover", text: handover });
    this.saveMessage(chatID, prompt.id, { role: "user", text: prompt.text, attachments: prompt.attachments });
    const names = prompt.attachments.map(attachment => `\`${attachment.name}\``);
    if (names.length > 0) this.type(chatID, `I have read ${names.join(" and ")}.`, () => this.closeTurn(chatID, { status: "ended" }));
    else this.play(chatID, prompt.id, prompt.text.toLowerCase());
  }

  private play(chatID: string, turnID: string, text: string): void {
    if (text === "check twenty tide readings.") return this.playReadings(chatID, turnID);
    if (text.startsWith("/")) return this.type(chatID, `The command \`${text.split(" ")[0]}\` is done.`, () => this.closeTurn(chatID, { status: "ended" }));
    const requests = findRequests(text);
    if (requests.length > 0) return this.type(chatID, "I need to run that first.", () => requests.forEach(request => this.askApproval(chatID, turnID, request)));
    if (text.includes("repeat")) return this.type(chatID, "There are two calendars.", () => this.askQuestion(chatID, turnID, repeatingForm));
    if (text.includes("choose")) return this.type(chatID, "There are two calendars.", () => this.askQuestion(chatID, turnID));
    if (text.includes("wait")) return this.type(chatID, "I'll watch the tide until you stop me.", () => this.startCall(chatID, turnID, "watch-tide --station 4"));
    if (text.includes("fail")) return this.type(chatID, "Starting now.", () => this.closeTurn(chatID, { status: "failed", error: "The agent's plan limit was reached. It resets at 19:00." }));
    this.type(chatID, "Done. The lamp is trimmed, the log is written and the bell is ready.", () => this.closeTurn(chatID, { status: "ended" }));
  }

  /** A turn with calls, thoughts and changing activity in two lanes. */
  private playReadings(chatID: string, turnID: string): void {
    const lanes = ["Check the tide chart", "Check the harbour log"].map((title, index) => ({
      id: this.newID("lane"),
      chat_id: chatID,
      turn_id: turnID,
      position: this.record.nextPosition(chatID) + index,
      agent_tool_id: null,
      parent_subagent_id: null,
      title,
      kind: null,
      model: null,
      effort: null,
      state: "running",
      stop_reason: null,
      prompt_start: "Read the last entry.",
      answer_start: null,
      started_at: Date.now(),
      ended_at: null,
    }));
    const after = (delay: number, step: () => void) =>
      setTimeout(() => {
        if (this.record.findRunningTurn(chatID)?.id === turnID) step();
      }, delay);

    for (let index = 0; index < 20; index += 1) {
      const start = 180 * (index + 1);
      after(start, () => {
        if (index === 0 || index === 10) {
          this.saveMessage(chatID, turnID, { id: this.newID("thought"), role: "thought", text: "Compare this with the previous reading." });
        }
        if (index === 2) {
          for (const row of lanes) this.record.save({ table: "subagent", row });
        }
        if (index === 6) this.record.save({ table: "subagent", row: { ...lanes[0], prompt_start: null } });
        if (index === 9) this.record.save({ table: "subagent", row: lanes[0] });
        if (index === 18) {
          for (const row of lanes) this.record.save({ table: "subagent", row: { ...row, state: "idle", ended_at: Date.now() } });
        }
        this.startCall(chatID, turnID, `Read tide reading ${index + 1}`);
      });
      after(start + 90, () => this.endCalls(turnID));
    }

    after(3_900, () => this.saveMessage(chatID, turnID, { role: "agent", text: "Readings complete." }));
    after(4_300, () => this.closeTurn(chatID, { status: "ended" }));
  }

  private startCall(chatID: string, turnID: string, title: string): ToolCallRow["id"] {
    const id = this.newID("call");
    this.record.save({
      table: "tool_call",
      row: {
        ...{ id, turn_id: turnID, chat_id: chatID, position: this.record.nextPosition(chatID), agent_tool_id: `agent-${id}` },
        ...{ subagent_id: null, subagent_title: null, kind: "execute", title, status: "in_progress" },
        ...{ locations: [], diffs: [], long_running: false, started_at: Date.now(), ended_at: null },
      },
    });
    this.record.updateChat(chatID, { activity: title });
    return id;
  }

  private askApproval(chatID: string, turnID: string, { command, options, askedAt = Date.now() }: ApprovalRequest): void {
    const toolCallID = this.startCall(chatID, turnID, command);
    const { agent } = this.record.findChat(chatID);
    this.record.save({
      table: "approval",
      row: {
        ...{ id: this.newID("approval"), turn_id: turnID, chat_id: chatID, position: this.record.nextPosition(chatID), tool_call_id: toolCallID, subagent_title: null },
        ...{ kind: "execute", title: command, command, locations: [], options: options ?? approvalOptions[agent ?? "claude"], asked_at: askedAt, answered_at: null, answer: null, extra: {} },
      },
    });
    this.record.updateChat(chatID, { state: "approval" });
  }

  private askQuestion(chatID: string, turnID: string, form: QuestionRow["options"] = calendarForm): void {
    this.record.save({
      table: "question",
      row: {
        ...{ id: this.newID("question"), turn_id: turnID, chat_id: chatID, position: this.record.nextPosition(chatID), tool_call_id: null, subagent_title: null },
        ...{ message: "Which calendar is right?", options: form, asked_at: Date.now(), answered_at: null, answer: null },
      },
    });
    this.record.updateChat(chatID, { state: "question" });
  }

  private carryOn(request: ApprovalRow | QuestionRow, reply: string): void {
    this.endCalls(request.turn_id);
    this.record.updateChat(request.chat_id, { state: "working" });
    this.type(request.chat_id, reply, () => this.closeTurn(request.chat_id, { status: "ended" }));
  }

  private endCalls(turnID: string): void {
    for (const call of this.record.list("tool_call")) {
      if (call.turn_id === turnID && call.ended_at === null) this.record.save({ table: "tool_call", row: { ...call, status: "completed", ended_at: Date.now() } });
    }
  }

  private closeRequests(chatID: string): void {
    const closed = { answered_at: Date.now(), answer: "cancelled" } as const;
    for (const approval of this.record.list("approval")) {
      if (approval.chat_id === chatID && approval.answered_at === null) this.record.save({ table: "approval", row: { ...approval, ...closed } });
    }
    for (const question of this.record.list("question")) {
      if (question.chat_id === chatID && question.answered_at === null) this.record.save({ table: "question", row: { ...question, ...closed } });
    }
  }

  private closeTurn(chatID: string, ending: { status: TurnRow["status"]; error?: string }): void {
    const turn = this.record.findRunningTurn(chatID);
    if (!turn) return;
    if (ending.status === "ended") this.takeMessages(chatID);
    this.endCalls(turn.id);
    this.record.save({ table: "turn", row: { ...turn, status: ending.status, error: ending.error ?? null } });
    const queue = this.record.findChat(chatID).queue.map(prompt => ({ ...prompt, goes_in: false }));
    this.record.updateChat(chatID, { queue, state: "idle", turn_started_at: null, last_activity_at: Date.now(), queue_held: ending.status !== "ended" && queue.length > 0 });
    this.sendNext(chatID);
  }
}
