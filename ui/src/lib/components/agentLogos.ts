// The content policy blocks images that are written into the code, so a logo stays a file.
import claudeLogo from "$lib/assets/agents/claude.svg?no-inline";
import geminiLogo from "$lib/assets/agents/gemini.svg?no-inline";
import gptLogo from "$lib/assets/agents/gpt.svg?no-inline";
import type { Agent } from "$lib/messages/rows";

/** The logo of the models that the agent runs. A plain one has no colour of its own, so it takes the text's. */
export const agentLogos: Record<Agent, { file: string; isPlain: boolean }> = {
  claude: { file: claudeLogo, isPlain: false },
  codex: { file: gptLogo, isPlain: true },
  antigravity: { file: geminiLogo, isPlain: false },
};
