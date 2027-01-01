import type { Agent, OutsideSessionRow } from "../../src/lib/messages/rows.ts";
import { ApiError } from "./apiError.ts";
import { chatFolder, saveChat, saveSegment, type FakeChat } from "./chats.ts";
import { laterChat, newerPattern, outsideChatIDs, outsideChats, stormLines, unopenedChats } from "./outsideChats.ts";
import type { FakeRecord } from "./record.ts";

// The sessions that the made-up agents list, and what happens when one is opened, followed or continued.

/** Long enough to be seen. */
const readDelay = 700;
const followInterval = 2_000;
const minute = 60_000;

/** The time for some work of an agent. */
function wait(milliseconds: number): Promise<void> {
  return new Promise(resolve => setTimeout(resolve, milliseconds));
}

export class FakeOutside {
  private readonly record: FakeRecord;
  private readonly checkTrust: (folder: string, agent: Agent) => void;
  /** Sessions that are not chats yet, by the ID of the session. */
  private readonly unopened = new Map<string, FakeChat>();
  private followTimer: ReturnType<typeof setInterval> | undefined;
  private writtenLines = 0;
  private hasRefreshed = false;
  /** How often "Mooring rope" is still open in a program that works when a message is sent. */
  private refusals = 2;
  /** "Mooring rope" is open in a program that does nothing. A message about the frost finds it so. */
  private hasIdleHolder = false;
  private isHolderClosed = false;

  constructor(record: FakeRecord, checkTrust: (folder: string, agent: Agent) => void) {
    this.record = record;
    this.checkTrust = checkTrust;
    const now = Date.now();
    for (const chat of outsideChats) this.saveSession(chat, now, { chat_id: chat.id });
    // Its agent has gone on with the chat since jdesk loaded it.
    this.saveSession({ ...outsideChats[3], age: 40 * minute }, now, { chat_id: outsideChatIDs.sailPattern, updated_after_load: now - outsideChats[3].age });
    for (const chat of unopenedChats) this.listUnopened(chat, now);
  }

  async refresh(): Promise<{ failed: Agent[] }> {
    await wait(readDelay);
    if (!this.hasRefreshed) this.listUnopened(laterChat, Date.now());
    this.hasRefreshed = true;
    return { failed: [] };
  }

  async read(sessionID: string): Promise<{ chat_id: string }> {
    const session = this.record.list("outside_session").find(row => row.id === sessionID);
    if (!session) throw new ApiError("session_gone");
    this.checkTrust(session.folder, session.agent);
    await wait(readDelay);
    const chat = this.unopened.get(sessionID);
    const chatID = session.chat_id ?? chat?.id ?? "";
    if (chat && session.chat_id === null) saveChat(this.record, chat, Date.now());
    else this.replaceCopy(chatID);
    this.record.save({ table: "outside_session", row: { ...session, chat_id: chatID, updated_after_load: session.updated_at } });
    return { chat_id: chatID };
  }

  archive(sessionID: string): void {
    const session = this.record.list("outside_session").find(row => row.id === sessionID);
    const chat = this.unopened.get(sessionID);
    if (!session || !chat) throw new ApiError("session_gone");
    saveChat(this.record, chat, Date.now());
    this.record.updateChat(chat.id, { archived_at: Date.now() });
    this.record.save({ table: "outside_session", row: { ...session, chat_id: chat.id, updated_after_load: 0 } });
  }

  /** The newer copy goes after the old one, which is hidden. */
  private replaceCopy(chatID: string): void {
    const old = this.record.findSegment(chatID);
    const place = { index: old.position + 1, position: this.record.nextPosition(chatID), now: Date.now() };
    this.record.save({ table: "segment", row: { ...old, hidden: true } });
    saveSegment(this.record, { id: chatID, project: this.record.findChat(chatID).project_id }, newerPattern, place);
    this.record.updateChat(chatID, { last_activity_at: Date.now() - 40 * minute });
  }

  /** Another program writes to "Storm log" for as long as it is on screen. */
  follow(chatID: string | null): void {
    clearInterval(this.followTimer);
    if (chatID === outsideChatIDs.stormLog) this.followTimer = setInterval(() => this.writeStormLine(chatID), followInterval);
  }

  private writeStormLine(chatID: string): void {
    const line = stormLines[this.writtenLines];
    if (!line) return;
    this.writtenLines += 1;
    const turnID = `${chatID}-written-${this.writtenLines}`;
    const position = this.record.nextPosition(chatID);
    const now = Date.now();
    const message = { turn_id: turnID, chat_id: chatID, subagent_id: null, attachments: [], final: true };
    this.record.save({ table: "turn", row: { id: turnID, segment_id: this.record.findSegment(chatID).id, position, kind: "prompt", status: "ended", stalled: false, error: null, started_at: now } });
    this.record.save({ table: "message", row: { ...message, id: `${turnID}-prompt`, position, role: "user", text: line.prompt } });
    this.record.save({ table: "message", row: { ...message, id: `${turnID}-reply`, position: position + 1, role: "agent", text: line.reply } });
    this.record.updateChat(chatID, { last_activity_at: now });
  }

  /** A chat from outside goes on in its own session, once no other program has that open. */
  goOn(chatID: string, text: string): void {
    const chat = this.record.findChat(chatID);
    if (!chat.is_shared) return;
    if (chatID === outsideChatIDs.mooringRope && this.isOpenElsewhere(text)) throw new ApiError("open_elsewhere");
    const previous = this.record.findSegment(chatID);
    if (previous.source === "live") return;
    const position = previous.position + 1;
    this.record.save({ table: "segment", row: { ...previous, id: `${chatID}-segment-${position}`, position, source: "live", read_short: false, started_at: Date.now() } });
    this.record.updateChat(chatID, { source: "live" });
  }

  /** Whether "Mooring rope" is open in another program when this message is sent. */
  private isOpenElsewhere(text: string): boolean {
    if (text.includes("frost")) {
      this.hasIdleHolder = !this.isHolderClosed;
      return this.hasIdleHolder;
    }
    if (this.refusals === 0) return false;
    this.refusals -= 1;
    return true;
  }

  findHolder(chatID: string): string | null {
    return chatID === outsideChatIDs.mooringRope && this.hasIdleHolder ? "holder" : null;
  }

  async closeHolder(chatID: string): Promise<void> {
    if (this.findHolder(chatID) === null) throw new ApiError("open_elsewhere");
    await wait(readDelay);
    this.hasIdleHolder = false;
    this.isHolderClosed = true;
  }

  /** Continues a chat in a new session of the same agent. */
  async fork(chatID: string): Promise<void> {
    const { folder } = this.record.findChat(chatID);
    const previous = this.record.findSegment(chatID);
    this.checkTrust(folder, previous.agent);
    await wait(readDelay);
    const position = previous.position + 1;
    this.record.save({
      table: "segment",
      row: { ...previous, id: `${chatID}-segment-${position}`, position, source: "live", fork_of: `session-${chatID}`, read_short: false, started_at: Date.now() },
    });
    this.record.updateChat(chatID, { source: "live", is_shared: false, last_activity_at: Date.now() });
  }

  private listUnopened(chat: FakeChat, now: number): void {
    this.unopened.set(`session-${chat.id}`, chat);
    this.saveSession(chat, now, {});
  }

  private saveSession(chat: FakeChat, now: number, columns: Partial<OutsideSessionRow>): void {
    this.record.save({
      table: "outside_session",
      row: {
        ...{ id: `session-${chat.id}`, agent: chat.segments[0].agent, project_id: chat.project, folder: chatFolder(chat), title: chat.title },
        ...{ updated_at: now - chat.age, updated_after_load: null, chat_id: null, hidden: false, ...columns },
      },
    });
  }
}
