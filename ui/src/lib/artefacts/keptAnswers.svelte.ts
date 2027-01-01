import { helper } from "$lib/helper.svelte";
import type { Answers, ArtefactRow } from "$lib/messages/rows";
import { isSameAnswers } from "./answers";

const saveDelay = 500;

/** The last answers of one artefact, over all its versions. They are saved a moment after they stop changing. */
export class KeptAnswers {
  hasFailed = $state(false);
  private readonly id: string;
  private unsaved: Answers | null = null;
  /** What was just sent, until the artefact's row has it. */
  private justSent = $state.raw<Answers | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(private readonly findRow: () => ArtefactRow) {
    this.id = findRow().id;
  }

  get last(): Answers | null {
    return this.unsaved ?? this.findRow().answers;
  }

  get sent(): Answers | null {
    return this.justSent ?? this.findRow().sent_answers;
  }

  keep(answers: Answers): void {
    if (this.last !== null && isSameAnswers(answers, this.last)) return;
    this.unsaved = answers;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.save(), saveDelay);
  }

  /** Saves what was not saved yet, at once. */
  async save(): Promise<void> {
    clearTimeout(this.timer);
    const answers = this.unsaved;
    if (answers === null) return;
    try {
      await helper.actions.saveAnswers(this.id, { answers });
      if (this.unsaved === answers) this.unsaved = null;
      this.hasFailed = false;
    } catch {
      // The next change tries again.
      this.hasFailed = true;
    }
  }

  async markSent(answers: Answers): Promise<void> {
    this.justSent = answers;
    try {
      await helper.actions.saveAnswers(this.id, { sent: answers });
      if (this.justSent === answers) this.justSent = null;
    } catch {
      this.hasFailed = true;
    }
  }
}
