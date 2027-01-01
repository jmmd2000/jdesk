import { describe, expect, test } from "vitest";
import type { AgentChoice } from "$lib/messages/replies";
import type { Agent } from "$lib/messages/rows";
import { favouriteKey, modelGroups, modelName, splitFavourites, withSession } from "./models";

function agentChoice(agent: Agent, models: Record<string, string>, columns: Partial<AgentChoice> = {}): AgentChoice {
  const options = { models: Object.entries(models).map(([value, name]) => ({ value, name })), efforts: [], modes: [] };
  return {
    agent,
    is_available: true,
    problem: null,
    plan: null,
    version: null,
    tested_version: null,
    is_signed_in: null,
    sign_in_command: null,
    options,
    commands: [],
    model: null,
    effort: null,
    mode: null,
    ...columns,
  };
}

const claude = agentChoice("claude", { opus: "Opus", shared: "Sonnet" });
const antigravity = agentChoice("antigravity", { gemini: "Gemini", shared: "Sonnet" });

function outline(...parameters: Parameters<typeof modelGroups>): string[] {
  return modelGroups(...parameters).map(({ agent, note, models }) => `${agent} (${note ?? ""}): ${models.map(model => model.name + (model.isChosen ? "*" : "")).join(", ")}`);
}

describe("the groups of models", () => {
  test("a model that two agents offer is in both, and chosen only under the agent that runs it", () => {
    expect(outline([claude, antigravity], { agent: "antigravity", model: "shared" }, false)).toEqual(["claude (): Opus, Sonnet", "antigravity (): Gemini, Sonnet*"]);
  });

  test("a chat that has started is handed over to any other agent", () => {
    expect(outline([claude, antigravity], { agent: "claude", model: "opus" }, true)).toEqual(["claude (): Opus*, Sonnet", "antigravity (Hands over): Gemini, Sonnet"]);
  });

  test("an agent with no list yet offers its default, and one that isn't installed offers nothing", () => {
    const agents = [agentChoice("codex", {}), { ...antigravity, is_available: false, problem: { kind: "not_installed" as const, install_command: "install it" } }];
    expect(outline(agents, { agent: "codex", model: null }, false)).toEqual(["codex (): Default model*", "antigravity (Not installed): "]);
  });
});

test("models are sorted by family, with the newest version first and the default before them all", () => {
  const names = ["Opus 5.6", "Fable 5.2", "Opus 5", "Default (recommended)", "Opus 5.10", "Haiku 4.5", "Fable"];
  const mixed = agentChoice("claude", Object.fromEntries(names.map(name => [name.startsWith("Default") ? "default" : name, name])));
  const [group] = modelGroups([mixed], { agent: "claude", model: null }, false);
  expect(group.models.map(model => model.name)).toEqual(["Default (recommended)", "Fable 5.2", "Fable", "Haiku 4.5", "Opus 5.10", "Opus 5.6", "Opus 5"]);
});

test("a favourite leaves its own group, and only under the agent it was marked for", () => {
  const groups = modelGroups([claude, antigravity], { agent: "claude", model: "opus" }, true);
  const split = splitFavourites(groups, new Set([favouriteKey("antigravity", "shared"), favouriteKey("claude", "gone")]));
  expect(split.favourites.map(({ agent, note, model }) => [agent, note, model.name])).toEqual([["antigravity", "Hands over", "Sonnet"]]);
  expect(split.groups.map(group => group.models.map(model => model.name))).toEqual([["Opus", "Sonnet"], ["Gemini"]]);
  const all = splitFavourites(groups, new Set(["opus", "shared"].map(model => favouriteKey("claude", model))));
  expect(all.groups.map(group => group.agent)).toEqual(["antigravity"]);
});

test("a model is named by its own agent, and by its value when it is no longer offered", () => {
  const renamed = agentChoice("codex", { shared: "Another name" });
  expect(modelName([renamed, claude], { agent: "claude", model: "shared" })).toBe("Sonnet");
  expect(modelName([renamed, claude], { agent: "claude", model: "opus-old" })).toBe("opus-old");
});

test("a chat's own session wins over what its agent offered last", () => {
  const { options } = agentChoice("claude", { haiku: "Haiku" });
  const names = (agents: AgentChoice[]) => withSession(agents, "claude", options).map(choice => [choice.agent, choice.options.models[0].name]);
  expect(names([claude, antigravity])).toEqual([
    ["claude", "Haiku"],
    ["antigravity", "Gemini"],
  ]);
  expect(names([])).toEqual([["claude", "Haiku"]]);
});

test("an empty session model list leaves the agent's models available", () => {
  const { options } = agentChoice("claude", {});
  const [choice] = withSession([claude], "claude", options);
  expect(choice.options.models).toEqual(claude.options.models);
});
