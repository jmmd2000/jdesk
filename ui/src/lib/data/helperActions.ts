import { timeStart, type SearchFilters } from "$lib/search/filters";
import type {
  Background,
  AgentChoice,
  AgentSetup,
  ChatServers,
  FolderFiles,
  FolderInspection,
  FoundServer,
  FoundText,
  HandoverPreview,
  McpServer,
  ProjectSummaryState,
  SavedSettings,
  ServerImage,
  Settings,
  SummaryWork,
  UpdateCost,
  Usage,
} from "$lib/messages/replies";
import type { Agent, Answers, Attachment, QuestionAnswer, SavedLayout } from "$lib/messages/rows";
import type { PickedModel } from "$lib/chats/models";
import { pageSource } from "$lib/pageLog/pageSource";
import type { HelperClient } from "./helperClient";

export interface NewMessage {
  text: string;
  attachments: Attachment[];
}

/** `prompt_id` is the same each time one message is sent, so the helper can leave out a repeat. */
interface SentMessage extends NewMessage {
  prompt_id: string;
}

/** The model, the effort and the mode are null for the agent's own default. */
interface ChatChoices {
  folder: string;
  agent: Agent;
  model: string | null;
  effort: string | null;
  mode: string | null;
}

interface NewChat extends SentMessage, ChatChoices {
  /** The summary of a project to send with the first message, or null for none. */
  summary_id: string | null;
}

/** What the person using the app can ask the helper to do. Each one fails with a `RequestError` or a `ConnectionLostError`. */
export class HelperActions {
  constructor(private readonly client: HelperClient) {}

  async listAgents(): Promise<AgentChoice[]> {
    const reply = await this.client.request("agents.list", {});
    return reply.agents;
  }

  /** Has an agent open a session with no message. The list of agents then says whether it is signed in. */
  async checkAgent(agent: Agent): Promise<void> {
    await this.client.request("agents.check", { agent });
  }

  /** A text about this jdesk with its logs, for someone who looks into a problem. It can take half a minute. */
  async readReport(): Promise<string> {
    const reply = await this.client.request("report.get", { source: pageSource });
    return reply.text;
  }

  async readSettings(): Promise<SavedSettings> {
    return this.client.request("settings.get", {});
  }

  async saveSettings(settings: Settings): Promise<void> {
    await this.client.request("settings.set", { settings });
  }

  /** The MCP servers of a chat, with how often and in which turns it has called them. */
  async readChatServers(chatID: string): Promise<ChatServers> {
    return this.client.request("chat.servers", { chat_id: chatID });
  }

  /** Has the backups go to another folder, once the helper has checked it. Returns the old folder when it is another one. */
  async setBackupFolder(folder: string | null): Promise<string | null> {
    const reply = await this.client.request("backup.setFolder", { folder });
    return reply.old_folder;
  }

  /** Has a backup made. The settings say when it runs and what went wrong. */
  async backUp(): Promise<void> {
    await this.client.request("backup.run", {});
  }

  async readBackground(): Promise<Background> {
    return await this.client.request("background.get", {});
  }

  /** Returns how it is then, which can take half a minute. */
  async turnBackground(isOn: boolean): Promise<Background> {
    return await this.client.request("background.set", { is_on: isOn });
  }

  /** The other Windows accounts that can open the backup folder, or null when that can't be told. */
  async readBackupAccess(): Promise<string[] | null> {
    const reply = await this.client.request("backup.access", {});
    return reply.others;
  }

  /** Tells which chat the user looks at, so no alert comes for it. Null for none. */
  async tellLookedAt(chatID: string | null): Promise<void> {
    await this.client.request("screen.set", { chat_id: chatID });
  }

  async listServers(): Promise<McpServer[]> {
    const reply = await this.client.request("servers.list", {});
    return reply.servers;
  }

  /** Adds a server, or replaces the one with its ID. A secret with a null value keeps its text. */
  async saveServer(server: McpServer): Promise<void> {
    await this.client.request("servers.save", { server });
  }

  async removeServer(serverID: string): Promise<void> {
    await this.client.request("servers.remove", { server_id: serverID });
  }

  /** The servers in the agents' own configs. */
  async findServers(): Promise<FoundServer[]> {
    const reply = await this.client.request("servers.found", {});
    return reply.servers;
  }

  /** Switches a server that `agent` has on or off for every agent. */
  async shareServer(server: string, agent: Agent, isOn: boolean): Promise<void> {
    await this.client.request("servers.share", { server, agent, is_on: isOn });
  }

  async listServerImages(): Promise<ServerImage[]> {
    const reply = await this.client.request("servers.images", {});
    return reply.images;
  }

  /** Gives the servers of this name an image that was uploaded. Null takes theirs away. */
  async setServerImage(server: string, hash: string | null): Promise<void> {
    await this.client.request("servers.setImage", { server, hash });
  }

  /** Starts the agent of a new chat while its first message is typed. `startChat` with the same choices then uses it. */
  async prepareChat(choices: ChatChoices): Promise<void> {
    await this.client.request("chat.prepare", choices);
  }

  /** Starts the agent of a chat that sleeps while a message is typed. */
  async wakeChat(chatID: string): Promise<void> {
    await this.client.request("chat.wake", { chat_id: chatID });
  }

  /** Starts a chat with its first message and returns the chat's ID. */
  async startChat(chat: NewChat): Promise<string> {
    const reply = await this.client.request("chat.start", chat);
    return reply.chat_id;
  }

  /** With `into_turn` it goes into the turn that runs, if the agent takes it. */
  async sendPrompt(chatID: string, message: SentMessage & { into_turn: boolean }): Promise<void> {
    await this.client.request("chat.prompt", { chat_id: chatID, ...message });
  }

  async removePrompt(chatID: string, promptID: string): Promise<void> {
    await this.client.request("chat.removePrompt", { chat_id: chatID, prompt_id: promptID });
  }

  async releaseQueue(chatID: string): Promise<void> {
    await this.client.request("chat.releaseQueue", { chat_id: chatID });
  }

  /** Stops one turn, so a click that comes late can't stop the next one. Null stops what a turn left running in the background. */
  async cancelTurn(chatID: string, turnID: string | null): Promise<void> {
    await this.client.request("chat.cancel", { chat_id: chatID, turn_id: turnID });
  }

  async setOption(chatID: string, option: "model" | "effort" | "mode", value: string): Promise<void> {
    await this.client.request("chat.setOption", { chat_id: chatID, option, value });
  }

  /** Asks what a handover to another agent's model would send. Nothing is sent. */
  async previewHandover(chatID: string, { agent, model }: PickedModel): Promise<HandoverPreview> {
    return this.client.request("chat.previewHandover", { chat_id: chatID, agent, model });
  }

  /** Hands the chat over. The text of the preview goes out with the next message. */
  async handOver(chatID: string, { agent, model }: PickedModel, previewID: string): Promise<void> {
    await this.client.request("chat.handover", { chat_id: chatID, agent, model, preview_id: previewID });
  }

  /** Has the summary model sum up a chat, in the background. The summary arrives as a row. */
  async writeSummary(chatID: string): Promise<void> {
    await this.client.request("summary.write", { chat_id: chatID });
  }

  async readSummaryWork(): Promise<SummaryWork> {
    return this.client.request("summary.work", {});
  }

  async readProjectSummary(projectID: string): Promise<ProjectSummaryState> {
    return this.client.request("project.summary", { project_id: projectID });
  }

  /** What an update of the project's summary would take. Nothing is sent. */
  async readUpdateCost(projectID: string): Promise<UpdateCost> {
    return this.client.request("project.updateCost", { project_id: projectID });
  }

  /** Sums up the chats of a project that have a new turn, and then the project, in the background. */
  async updateProjectSummary(projectID: string): Promise<void> {
    await this.client.request("project.updateSummary", { project_id: projectID });
  }

  /** Looks for text in the messages of every chat, archived ones included. An empty text finds the last message of each. */
  async findText(text: string, { projectID, agent, time }: SearchFilters, limit: number): Promise<FoundText> {
    return this.client.request("search.find", { text, limit, project_id: projectID, agent, since: timeStart(time, Date.now()) });
  }

  /** Gives a chat a title of the user's own. An empty one goes back to the agent's. */
  async renameChat(chatID: string, title: string): Promise<void> {
    await this.client.request("chat.rename", { chat_id: chatID, title });
  }

  /** Archives a chat, or brings it back. */
  async setArchived(chatID: string, isArchived: boolean): Promise<void> {
    await this.client.request("chat.archive", { chat_id: chatID, archived: isArchived });
  }

  /** Deletes a chat for good, with the chats that its turns started. */
  async deleteChat(chatID: string): Promise<void> {
    await this.client.request("chat.delete", { chat_id: chatID });
  }

  /** Asks every agent for its sessions again. Returns the agents that didn't answer. */
  async refreshOutside(): Promise<Agent[]> {
    const reply = await this.client.request("outside.refresh", {});
    return reply.failed;
  }

  /** Brings a session from outside in, or brings it in again when it changed. Returns the ID of its chat. */
  async readOutside(sessionID: string): Promise<string> {
    const reply = await this.client.request("outside.read", { id: sessionID });
    return reply.chat_id;
  }

  /** Keeps the one chat that is on screen in step with its session outside. Null stops it. */
  async followOutside(chatID: string | null): Promise<void> {
    await this.client.request("outside.follow", { chat_id: chatID });
  }

  /** Continues a chat from outside in a copy that jdesk runs. */
  async forkOutside(chatID: string): Promise<void> {
    await this.client.request("outside.fork", { chat_id: chatID });
  }

  /** Names the program that has the chat's session open, when it can be closed from here. */
  async findHolder(chatID: string): Promise<string | null> {
    const reply = await this.client.request("outside.holder", { chat_id: chatID });
    return reply.closable;
  }

  /** Closes the program that `findHolder` named, so that the chat can go on here. */
  async closeHolder(chatID: string, holder: string): Promise<void> {
    await this.client.request("outside.close", { chat_id: chatID, holder });
  }

  /** Archives a session from outside that is not a chat yet. It becomes one. */
  async archiveSession(sessionID: string): Promise<void> {
    await this.client.request("outside.archive", { id: sessionID });
  }

  async markSeen(chatID: string, change: number): Promise<void> {
    await this.client.request("chat.seen", { chat_id: chatID, change });
  }

  async answerApproval(approvalID: string, optionID: string): Promise<void> {
    await this.client.request("approval.answer", { id: approvalID, option_id: optionID });
  }

  async answerQuestion(questionID: string, answer: QuestionAnswer): Promise<void> {
    await this.client.request("question.answer", { id: questionID, answer });
  }

  async listFiles(folder: string): Promise<FolderFiles> {
    return this.client.request("folder.files", { folder });
  }

  async inspectFolder(folder: string, agent: Agent): Promise<FolderInspection> {
    return this.client.request("folder.inspect", { folder, agent });
  }

  async trustFolder(inspection: FolderInspection, agent: Agent): Promise<void> {
    await this.client.request("folder.trust", { folder: inspection.folder, agent, listed: inspection.listed });
  }

  /** The plans of every agent, and what one chat has used. */
  async readUsage(chatID: string | null): Promise<Usage> {
    return this.client.request("usage.get", { chat_id: chatID });
  }

  /** Asks for an address that shows one version of a page. It works once, and has scripts on or off as the artefact is set now. */
  async openArtefact(artefactID: string, position: number): Promise<string> {
    const reply = await this.client.request("artefact.open", { artefact_id: artefactID, position });
    return reply.address;
  }

  /** Allows scripts in every version of one artefact, or turns them off again. */
  async setScripts(artefactID: string, isAllowed: boolean): Promise<void> {
    await this.client.request("artefact.setScripts", { artefact_id: artefactID, allowed: isAllowed });
  }

  /** Keeps what the user filled in on a page, or what of it went to the chat. One that is left out stays as it is. */
  async saveAnswers(artefactID: string, { answers, sent }: { answers?: Answers; sent?: Answers }): Promise<void> {
    await this.client.request("artefact.saveAnswers", { artefact_id: artefactID, answers, sent_answers: sent });
  }

  /** Reads what each agent works with. Nothing is changed. */
  async readSetup(): Promise<AgentSetup[]> {
    const reply = await this.client.request("setup.get", {});
    return reply.agents;
  }

  async saveLayout(layout: SavedLayout): Promise<void> {
    await this.client.request("layout.set", { layout });
  }
}
