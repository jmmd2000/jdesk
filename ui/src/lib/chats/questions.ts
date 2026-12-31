import type { QuestionRow } from "$lib/messages/rows";

/** What a question was answered with, on one line. */
export function answerText({ answer }: QuestionRow): { label: string; isAccepted: boolean } {
  if (answer === null || answer === "cancelled") return { label: "Cancelled", isAccepted: false };
  if (answer.action === "decline") return { label: "Declined", isAccepted: false };
  return { label: Object.values(answer.content).flat().map(String).join(", "), isAccepted: true };
}
