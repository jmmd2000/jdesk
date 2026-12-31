import { SvelteSet } from "svelte/reactivity";
import { chatStates, finishedChats, type ChatStates } from "$lib/chats/finished";
import type { ChatRow } from "$lib/messages/rows";

/** As long as the animation in `ChatLink`. */
const litTime = 1_600;

/** Lights up the row of a chat once when its turn ends out of view. */
class FinishedTurns {
  private readonly litIDs = new SvelteSet<string>();
  private states: ChatStates = new Map();

  isLit(chatID: string): boolean {
    return this.litIDs.has(chatID);
  }

  /** Takes the chats as they are now, each time that one has changed. */
  follow(chats: ChatRow[], openID: string | undefined): void {
    const now = chatStates(chats);
    for (const id of finishedChats(this.states, now, openID)) {
      this.litIDs.add(id);
      setTimeout(() => this.litIDs.delete(id), litTime);
    }
    this.states = now;
  }
}

export const finishedTurns = new FinishedTurns();
