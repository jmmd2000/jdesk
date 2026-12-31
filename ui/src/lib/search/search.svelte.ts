import { newestVersion } from "$lib/artefacts/display";
import { listEntries, matchTitles, type ListEntry } from "$lib/chats/listEntries";
import { clock } from "$lib/clock.svelte";
import { describeProblem } from "$lib/data/problems";
import type { Artefact } from "$lib/data/rowStore";
import { helper } from "$lib/helper.svelte";
import type { FoundText, SearchResult } from "$lib/messages/replies";
import type { ChatRow } from "$lib/messages/rows";
import { isKept, noFilters, type ResultKind, type SearchFilters, type SearchKind, type WantedSearch } from "./filters";

export type ResultRow =
  { kind: "chats"; id: string; entry: ListEntry } | { kind: "artefacts"; id: string; artefact: Artefact; chat: ChatRow } | { kind: "messages"; id: string; chat: ChatRow; result: SearchResult };

export interface ResultSection {
  kind: ResultKind;
  rows: ResultRow[];
  /** How many there are, with those that are not in `rows`. */
  total: number;
}

const recentChats = 14;
const rowsPerStep = 30;
/** How many rows of each kind there are when every kind is shown. */
const rowsOfAll: Record<ResultKind, number> = { chats: 4, artefacts: 3, messages: 20 };

/** What is looked for, and what was found. The chats and the artefacts are filtered here, and the helper finds the messages. */
export class Search {
  text = $state("");
  kind = $state<SearchKind>("all");
  filters = $state.raw<SearchFilters>(noFilters);
  /** How many rows a list of one kind has. */
  rowLimit = $state(rowsPerStep);
  private chosenID = $state<string | null>(null);

  /** Null until the first answer. The last answer stays while the next one is on its way. */
  private found = $state.raw<FoundText | null>(null);
  /** The text and the filters that `found` is for. */
  private foundFor = $state.raw<{ text: string; filters: SearchFilters } | null>(null);
  problem = $state<string | null>(null);

  private readonly minute = $derived(clock.minute);
  readonly wantedText = $derived(this.text.trim());
  /** Whether the helper can search in the messages. */
  readonly hasMessages = $derived(helper.offers("search"));
  readonly shownKind: SearchKind = $derived(this.kind === "messages" && helper.status === "ready" && !this.hasMessages ? "all" : this.kind);
  /** With no text, only the list of messages needs an answer. */
  readonly needsMessages = $derived(this.hasMessages && (this.wantedText !== "" || this.shownKind === "messages"));

  private readonly chats: ResultRow[] = $derived.by(() => {
    const entries = matchTitles(listEntries(helper.rows.listChats(), helper.rows.listUnopenedSessions()), this.wantedText);
    return entries
      .filter(({ projectID, agents, lastActivityAt }) => isKept({ projectID, agents, at: lastActivityAt }, this.filters, this.minute))
      .map(entry => ({ kind: "chats", id: `chat-${entry.id}`, entry }));
  });

  private readonly artefacts: ResultRow[] = $derived.by(() => {
    if (helper.rows.galleryStatus !== "ready") return [];
    const wanted = this.wantedText.toLowerCase();
    return helper.rows.listArtefacts().flatMap((artefact): ResultRow[] => {
      const chat = helper.rows.findChat(artefact.row.chat_id);
      if (!chat || !artefact.row.path.toLowerCase().includes(wanted)) return [];
      const at = newestVersion(artefact).seen_at;
      if (!isKept({ projectID: chat.project_id, agents: chat.agents, at }, this.filters, this.minute)) return [];
      return [{ kind: "artefacts", id: `artefact-${artefact.row.id}`, artefact, chat }];
    });
  });

  private readonly messages: ResultRow[] = $derived.by(() => {
    if (!this.needsMessages) return [];
    return (this.found?.results ?? []).flatMap((result): ResultRow[] => {
      const chat = helper.rows.findChat(result.chat_id);
      return chat ? [{ kind: "messages", id: `message-${result.hit.message_id}`, chat, result }] : [];
    });
  });

  private readonly areArtefactsRead = $derived(helper.rows.galleryStatus === "ready" || helper.rows.galleryStatus === "failed");
  private readonly areMessagesRead = $derived(!this.needsMessages || this.found !== null || this.problem !== null);
  /** Whether nothing more is on its way for the first time. */
  readonly isLoaded = $derived(helper.status === "ready" && this.areArtefactsRead && this.areMessagesRead);

  private readonly totals: Record<ResultKind, number | null> = $derived({
    chats: this.chats.length,
    messages: this.needsMessages && this.found ? this.found.total : null,
    artefacts: helper.rows.galleryStatus === "ready" ? this.artefacts.length : null,
  });

  /** How many of each kind match. They come together, so that none moves another. Null while nothing is typed. */
  readonly counts = $derived(this.wantedText !== "" && this.isLoaded ? this.totals : null);

  readonly sections: ResultSection[] = $derived.by(() => {
    const section = (kind: ResultKind, rows: ResultRow[], limit: number): ResultSection => ({ kind, rows: rows.slice(0, limit), total: this.totals[kind] ?? 0 });
    const found = { chats: this.chats, artefacts: this.artefacts, messages: this.messages };
    if (this.shownKind !== "all") return [section(this.shownKind, found[this.shownKind], this.rowLimit)];
    if (this.wantedText === "") return [section("chats", this.chats, recentChats)];
    const sections = [section("chats", this.chats, rowsOfAll.chats), section("artefacts", this.artefacts, rowsOfAll.artefacts)];
    // They wait for the artefacts, which would push them down.
    if (this.areArtefactsRead) sections.push(section("messages", this.messages, rowsOfAll.messages));
    return sections;
  });

  private readonly rows = $derived(this.sections.flatMap(section => section.rows));
  readonly hasRows = $derived(this.rows.length > 0);

  /** The row that Enter opens: the first one, until another is chosen. With no text there is none at first. */
  readonly chosen: ResultRow | undefined = $derived(this.rows.find(row => row.id === this.chosenID) ?? (this.wantedText === "" ? undefined : this.rows[0]));
  /** False while the chosen row can still be another one, because the messages for this text are on their way. */
  readonly isChosenSettled = $derived.by(() => {
    if (!this.needsMessages || this.problem !== null || (this.chosen && this.chosen.kind !== "messages")) return true;
    return this.foundFor?.text === this.wantedText && this.foundFor.filters === this.filters;
  });

  change(wanted: Partial<WantedSearch>): void {
    Object.assign(this, wanted);
    this.rowLimit = rowsPerStep;
    this.chosenID = null;
  }

  showMore(): void {
    this.rowLimit += rowsPerStep;
  }

  moveChosen(step: 1 | -1): void {
    const current = this.rows.findIndex(row => row === this.chosen);
    const next = Math.min(Math.max(current + step, 0), this.rows.length - 1);
    this.chosenID = this.rows[next]?.id ?? null;
  }

  async findMessages(text: string, filters: SearchFilters, limit: number): Promise<void> {
    const isWanted = () => this.wantedText === text && this.filters === filters && this.rowLimit === limit;
    try {
      const found = await helper.actions.findText(text, filters, limit);
      if (!isWanted()) return;
      this.found = found;
      this.foundFor = { text, filters };
      this.problem = null;
    } catch (error) {
      if (!isWanted()) return;
      this.found = null;
      this.foundFor = null;
      this.problem = `The messages weren't searched. ${describeProblem(error)}.`;
    }
  }
}
