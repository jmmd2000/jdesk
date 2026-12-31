import {
  agentsListReply,
  artefactOpenReply,
  chatPreviewHandoverReply,
  chatStartReply,
  doneReply,
  folderFilesReply,
  folderInspectReply,
  outsideReadReply,
  outsideRefreshReply,
  searchFindReply,
  setupGetReply,
  usageGetReply,
  type AgentChoice,
  type AgentSetup,
  type FolderFiles,
  type FolderInspection,
  type FoundText,
  type HandoverPreview,
  type Usage,
} from "$lib/messages/replies";
import type { Agent, Attachment, QuestionAnswer, SavedLayout } from "$lib/messages/rows";
import type { PickedModel } from "$lib/chats/models";
import type { HelperClient } from "./helperClient";

const chatsPerSearch = 30;

export interface NewMessage {
  text: string;
  attachments: Attachment[];
}

/** `prompt_id` is the same each time one message is sent, so the helper can leave out a repeat. */
interface SentMessage extends NewMessage {
  prompt_id: string;
}

interface NewChat extends SentMessage {
  folder: string;
  agent: Agent;
  /** The model, the effort and the mode are null for the agent's own default. */
  model: string | null;
  effort: string | null;
  mode: string | null;
  /** The note to send with the first message. */
  note_id: string | null;
}

/** What the person using the app can ask the helper to do. Each one fails with a `RequestError` or a `ConnectionLostError`. */
export class HelperActions {
  constructor(private readonly client: HelperClient) {}

  async listAgents(): Promise<AgentChoice[]> {
    const reply = await this.client.request("agents.list", {}, agentsListReply);
    return reply.agents;
  }

  /** Starts a chat with its first message and returns the chat's ID. */
  async startChat(chat: NewChat): Promise<string> {
    const reply = await this.client.request("chat.start", chat, chatStartReply);
    return reply.chat_id;
  }

  async sendPrompt(chatID: string, message: SentMessage): Promise<void> {
    await this.client.request("chat.prompt", { chat_id: chatID, ...message }, doneReply);
  }

  async removePrompt(chatID: string, promptID: string): Promise<void> {
    await this.client.request("chat.removePrompt", { chat_id: chatID, prompt_id: promptID }, doneReply);
  }

  async releaseQueue(chatID: string): Promise<void> {
    await this.client.request("chat.releaseQueue", { chat_id: chatID }, doneReply);
  }

  /** Stops one turn, so a click that comes late can't stop the next one. Null stops what a turn left running in the background. */
  async cancelTurn(chatID: string, turnID: string | null): Promise<void> {
    await this.client.request("chat.cancel", { chat_id: chatID, turn_id: turnID }, doneReply);
  }

  async setOption(chatID: string, option: "model" | "effort" | "mode", value: string): Promise<void> {
    await this.client.request("chat.setOption", { chat_id: chatID, option, value }, doneReply);
  }

  /** Asks what a handover to another agent's model would send. Nothing is sent. */
  async previewHandover(chatID: string, { agent, model }: PickedModel): Promise<HandoverPreview> {
    return this.client.request("chat.previewHandover", { chat_id: chatID, agent, model }, chatPreviewHandoverReply);
  }

  /** Hands the chat over. The text of the preview goes out with the next message. */
  async handOver(chatID: string, { agent, model }: PickedModel, previewID: string): Promise<void> {
    await this.client.request("chat.handover", { chat_id: chatID, agent, model, preview_id: previewID }, doneReply);
  }

  /** Asks the chat's agent for a note. It arrives as a row when the agent has written it. */
  async writeNote(chatID: string): Promise<void> {
    await this.client.request("note.write", { chat_id: chatID }, doneReply);
  }

  /** Looks for text in the messages of every chat, archived ones included. */
  async findText(text: string): Promise<FoundText> {
    return this.client.request("search.find", { text, limit: chatsPerSearch }, searchFindReply);
  }

  /** Archives a chat, or brings it back. */
  async setArchived(chatID: string, isArchived: boolean): Promise<void> {
    await this.client.request("chat.archive", { chat_id: chatID, archived: isArchived }, doneReply);
  }

  /** Deletes a chat for good, with the chats that its turns started. */
  async deleteChat(chatID: string): Promise<void> {
    await this.client.request("chat.delete", { chat_id: chatID }, doneReply);
  }

  /** Asks every agent for its sessions again. Returns the agents that didn't answer. */
  async refreshOutside(): Promise<Agent[]> {
    const reply = await this.client.request("outside.refresh", {}, outsideRefreshReply);
    return reply.failed;
  }

  /** Brings a session from outside in, or brings it in again when it changed. Returns the ID of its chat. */
  async readOutside(sessionID: string): Promise<string> {
    const reply = await this.client.request("outside.read", { id: sessionID }, outsideReadReply);
    return reply.chat_id;
  }

  /** Keeps the one chat that is on screen in step with its session outside. Null stops it. */
  async followOutside(chatID: string | null): Promise<void> {
    await this.client.request("outside.follow", { chat_id: chatID }, doneReply);
  }

  /** Continues a chat from outside in a copy that jdesk runs. */
  async forkOutside(chatID: string): Promise<void> {
    await this.client.request("outside.fork", { chat_id: chatID }, doneReply);
  }

  async markSeen(chatID: string, change: number): Promise<void> {
    await this.client.request("chat.seen", { chat_id: chatID, change }, doneReply);
  }

  async answerApproval(approvalID: string, optionID: string): Promise<void> {
    await this.client.request("approval.answer", { id: approvalID, option_id: optionID }, doneReply);
  }

  async answerQuestion(questionID: string, answer: QuestionAnswer): Promise<void> {
    await this.client.request("question.answer", { id: questionID, answer }, doneReply);
  }

  async listFiles(folder: string): Promise<FolderFiles> {
    return this.client.request("folder.files", { folder }, folderFilesReply);
  }

  async inspectFolder(folder: string, agent: Agent): Promise<FolderInspection> {
    return this.client.request("folder.inspect", { folder, agent }, folderInspectReply);
  }

  async trustFolder(inspection: FolderInspection, agent: Agent): Promise<void> {
    await this.client.request("folder.trust", { folder: inspection.folder, agent, listed: inspection.listed }, doneReply);
  }

  /** The plans of every agent, and what one chat has used. */
  async readUsage(chatID: string | null): Promise<Usage> {
    return this.client.request("usage.get", { chat_id: chatID }, usageGetReply);
  }

  /** Asks for an address that shows one version of a page. It works once, and has scripts on or off as the artefact is set now. */
  async openArtefact(artefactID: string, position: number): Promise<string> {
    const reply = await this.client.request("artefact.open", { artefact_id: artefactID, position }, artefactOpenReply);
    return reply.address;
  }

  /** Allows scripts in every version of one artefact, or turns them off again. */
  async setScripts(artefactID: string, isAllowed: boolean): Promise<void> {
    await this.client.request("artefact.setScripts", { artefact_id: artefactID, allowed: isAllowed }, doneReply);
  }

  /** Reads what each agent works with. Nothing is changed. */
  async readSetup(): Promise<AgentSetup[]> {
    const reply = await this.client.request("setup.get", {}, setupGetReply);
    return reply.agents;
  }

  async saveLayout(layout: SavedLayout): Promise<void> {
    await this.client.request("layout.set", { layout }, doneReply);
  }
}
