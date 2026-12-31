import { expect, test } from "vitest";
import type { AgentChoice, NewChatSettings } from "$lib/messages/replies";
import { startingChoice } from "./startingChoice";

const option = (value: string) => ({ value, name: value });

function agent(name: AgentChoice["agent"], modes: string[], isAvailable = true): AgentChoice {
  return {
    ...{ agent: name, is_available: isAvailable, problem: null, plan: null, version: null, tested_version: null, is_signed_in: true, sign_in_command: null },
    ...{ options: { models: [option("small"), option("large")], efforts: [option("low"), option("high")], modes: modes.map(option) }, commands: [] },
    ...{ model: "small", effort: "low", mode: modes[0] },
  };
}

const agents = [agent("claude", ["default", "bypassPermissions"]), agent("codex", ["read-only", "agent-full-access"]), agent("antigravity", ["default", "auto"])];
const settings: NewChatSettings = { model: { agent: "codex", model: "large" }, effort: "high", mode: "full" };
const noPicks = { model: null, effort: null, mode: null };

test("with nothing picked in the settings, a chat starts as the last one did, and asks first", () => {
  const usual: NewChatSettings = { model: null, effort: null, mode: "ask" };
  const expected = { agent: "antigravity", model: "small", effort: "low", mode: "default" };
  expect(startingChoice(agents, "antigravity", usual, noPicks)).toEqual(expected);
  expect(startingChoice(agents, "antigravity", undefined, noPicks)).toEqual(expected);
});

test("the settings come before the last chat, and a pick before the settings", () => {
  expect(startingChoice(agents, "claude", settings, noPicks)).toEqual({ agent: "codex", model: "large", effort: "high", mode: "agent-full-access" });
  // The effort level belongs to the model of the settings.
  const picked = { ...noPicks, model: { agent: "claude", model: "small" } } as const;
  expect(startingChoice(agents, "codex", settings, picked)).toEqual({ agent: "claude", model: "small", effort: "low", mode: "bypassPermissions" });
});

test("a mode that the agent doesn't have becomes the one that asks first", () => {
  const picked = { ...noPicks, model: { agent: "antigravity", model: "small" } } as const;
  expect(startingChoice(agents, "claude", settings, picked).mode).toBe("default");
});

test("a model whose agent is not there is passed over", () => {
  const without = agents.map(choice => ({ ...choice, is_available: choice.agent !== "codex" }));
  expect(startingChoice(without, "claude", settings, noPicks)).toMatchObject({ agent: "claude", model: "small", effort: "low" });
});
