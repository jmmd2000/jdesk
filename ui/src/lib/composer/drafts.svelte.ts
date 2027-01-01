import { z } from "zod";
import { showUnseen } from "$lib/chats/approvals";
import { checkFile, sizeLimit, type FileCheck } from "$lib/chats/attachments";
import { uploadContent } from "$lib/data/content";
import type { NewMessage } from "$lib/data/helperActions";
import { describeProblem } from "$lib/data/problems";
import { attachment, type Attachment } from "$lib/messages/rows";

const attempt = z.object({ id: z.string(), text: z.string(), attachments: z.array(attachment) });
type Attempt = z.infer<typeof attempt>;

const keptDraft = z.object({
  text: z.string(),
  attachments: z.array(attachment),
  lastTry: z.object({ contents: z.string(), promptID: z.string() }).nullable(),
  sending: attempt.nullish(),
  uncertain: attempt.nullish(),
});
type KeptDraft = z.infer<typeof keptDraft>;

/** What a message box holds before it is sent. */
export class Draft {
  text = $state("");
  attachments = $state.raw<Attachment[]>([]);
  private filesOnTheirWay = $state(0);
  sending = $state.raw<Attempt | null>(null);
  uncertain = $state.raw<Attempt | null>(null);
  private lastTry: KeptDraft["lastTry"] = null;

  static restore({ text, attachments, lastTry, sending, uncertain }: KeptDraft): Draft {
    const draft = new Draft();
    draft.text = text;
    draft.attachments = attachments;
    draft.lastTry = lastTry;
    draft.uncertain = uncertain ?? null;
    if (sending) draft.putBack(sending, true);
    return draft;
  }

  toJSON(): KeptDraft {
    return { text: this.text, attachments: this.attachments, lastTry: this.lastTry, sending: this.sending, uncertain: this.uncertain };
  }

  /** A message can't be sent yet, because it would go without a file that was just added. */
  get isAdding(): boolean {
    return this.filesOnTheirWay > 0;
  }

  /** The ID that goes with a message, so the helper takes it once however often it is sent. A message that was changed is another one. */
  promptID(message: object): string {
    const contents = JSON.stringify(message);
    if (this.lastTry?.contents !== contents) this.lastTry = { contents, promptID: crypto.randomUUID() };
    return this.lastTry.promptID;
  }

  /** The message was sent, so the same words are a new message from now on. */
  forgetPromptID(): void {
    this.lastTry = null;
  }

  /** A retry sends just the unconfirmed message. Text added since stays in the box. */
  beginSending(message: NewMessage): Attempt {
    const earlier = this.uncertain;
    const retry = earlier && this.hasMessage(earlier) ? earlier : null;
    const sending = retry ?? { ...message, id: this.promptID(message) };
    if (retry) this.takeMessage(retry);
    else {
      this.text = "";
      this.attachments = [];
    }
    this.uncertain = null;
    this.sending = sending;
    return sending;
  }

  /** Restores the sent part ahead of any new text. A lost reply leaves the ID available for a retry. */
  putBack(message: Attempt, isUncertain: boolean): void {
    this.sending = null;
    this.uncertain = isUncertain ? message : null;
    this.text = [message.text, this.text].filter(Boolean).join("\n\n");
    this.attachments = [...message.attachments, ...this.attachments.filter(file => !hasAttachment(message, file))];
  }

  refuse(message: Attempt): void {
    if (this.sending?.id === message.id) this.putBack(message, false);
    else if (this.uncertain?.id === message.id) this.uncertain = null;
  }

  /** The queue or the thread can confirm a send whose reply the tab never saw. */
  confirm(promptID: string): void {
    if (this.sending?.id === promptID) this.sending = null;
    if (this.uncertain?.id !== promptID) return;
    if (this.hasMessage(this.uncertain)) this.takeMessage(this.uncertain);
    this.uncertain = null;
  }

  private hasMessage(message: Attempt): boolean {
    const text = this.text.trim();
    const hasText = message.text === "" || text === message.text || text.startsWith(`${message.text}\n\n`);
    return hasText && message.attachments.every(file => hasAttachment(this, file));
  }

  private takeMessage(message: Attempt): void {
    if (message.text !== "") {
      this.text = this.text.trimStart().slice(message.text.length).replace(/^\n\n/, "");
    }
    this.attachments = this.attachments.filter(file => !hasAttachment(message, file));
  }

  /** Adds the files that can be sent. Returns what is wrong with the others, or null. */
  async addFiles(files: File[]): Promise<string | null> {
    this.filesOnTheirWay += files.length;
    const problems: string[] = [];
    for (const file of files) {
      const problem = await this.addFile(file);
      if (problem) problems.push(`${showUnseen(file.name)} ${problem}.`);
      this.filesOnTheirWay -= 1;
    }
    return problems.length > 0 ? problems.join(" ") : null;
  }

  remove(removed: Attachment[]): void {
    this.attachments = this.attachments.filter(attachment => !removed.includes(attachment));
  }

  private async addFile(file: File): Promise<string | null> {
    const bytes = await readBytes(file);
    if (bytes === null) return "can't be read";
    const check: FileCheck = checkFile(bytes);
    if (check.problem !== null) return check.problem;
    try {
      const hash = await uploadContent(bytes);
      const isHeld = this.attachments.some(attachment => attachment.hash === hash && attachment.name === file.name);
      if (!isHeld) this.attachments = [...this.attachments, { hash, name: file.name, mime_type: check.mimeType, size: bytes.length }];
      return null;
    } catch (error) {
      return `was not added. ${describeProblem(error)}`;
    }
  }
}

function hasAttachment(message: NewMessage, file: Attachment): boolean {
  return message.attachments.some(attachment => attachment.hash === file.hash && attachment.name === file.name);
}

/** Reads no more than it takes to see that a file is too large. Null for a folder, or a file that is gone. */
async function readBytes(file: File): Promise<Uint8Array<ArrayBuffer> | null> {
  try {
    return new Uint8Array(await file.slice(0, sizeLimit + 1).arrayBuffer());
  } catch {
    return null;
  }
}

const drafts: Record<string, Draft> = {};

/** The draft of one message box. It is still there after a look at another chat. */
export function draftFor(key: string): Draft {
  drafts[key] ??= new Draft();
  return drafts[key];
}

/** Whether a file is on its way to a message box. It is lost when the page is loaded again. */
export function isAddingFiles(): boolean {
  return Object.values(drafts).some(draft => draft.isAdding);
}

const storageKey = "drafts";

/** Brings back the drafts from before the page was loaded again, and keeps them for the next time. The tab holds them until it closes. */
export function keepDrafts(): void {
  const kept = z.record(z.string(), keptDraft).safeParse(JSON.parse(sessionStorage.getItem(storageKey) ?? "{}"));
  for (const [key, draft] of Object.entries(kept.data ?? {})) drafts[key] = Draft.restore(draft);
  addEventListener("pagehide", () => sessionStorage.setItem(storageKey, JSON.stringify(drafts)));
}
