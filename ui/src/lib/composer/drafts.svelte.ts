import { z } from "zod";
import { showUnseen } from "$lib/chats/approvals";
import { checkFile, sizeLimit, type FileCheck } from "$lib/chats/attachments";
import { uploadContent } from "$lib/data/content";
import { describeProblem } from "$lib/data/problems";
import { attachment, type Attachment } from "$lib/messages/rows";

const keptDraft = z.object({
  text: z.string(),
  attachments: z.array(attachment),
  lastTry: z.object({ contents: z.string(), promptID: z.string() }).nullable(),
});
type KeptDraft = z.infer<typeof keptDraft>;

/** What a message box holds before it is sent. */
export class Draft {
  text = $state("");
  attachments = $state.raw<Attachment[]>([]);
  private filesOnTheirWay = $state(0);
  private lastTry: KeptDraft["lastTry"] = null;

  static restore({ text, attachments, lastTry }: KeptDraft): Draft {
    const draft = new Draft();
    draft.text = text;
    draft.attachments = attachments;
    draft.lastTry = lastTry;
    return draft;
  }

  toJSON(): KeptDraft {
    return { text: this.text, attachments: this.attachments, lastTry: this.lastTry };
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
