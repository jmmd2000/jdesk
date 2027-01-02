import { formatComing } from "$lib/chats/times";
import type { QuotaMeter } from "$lib/messages/replies";
import type { Agent } from "$lib/messages/rows";

/** From this much on, a window or a context is near its limit. */
export const nearPercent = 80;

const agentOrder: Agent[] = ["claude", "codex", "antigravity"];

/** Where each vendor shows the plan's usage. Antigravity has no such page: its docs point to the app's own settings. */
export const vendorPages: Record<Agent, { address: string; label: string }> = {
  claude: { address: "https://claude.ai/settings/usage", label: "Usage on claude.ai" },
  codex: { address: "https://chatgpt.com/codex/settings/usage", label: "Usage on chatgpt.com" },
  antigravity: { address: "https://antigravity.google", label: "antigravity.google" },
};

/** One window of a plan, or a pool that is used up. */
export interface PlanLine {
  key: string;
  /** The name of its pool, for a plan whose pools have limits of their own. */
  pool: string | null;
  label: string;
  /** Null when the figure is not known. */
  percent: number | null;
  /** When it resets, or that nothing is left. */
  ending: string;
  /** How much of the window has passed, in percent. A use above it runs out before the reset. */
  passed: number | null;
  isNear: boolean;
  isUsedUp: boolean;
}

export interface Plan {
  agent: Agent;
  lines: PlanLine[];
}

/** Such as "5 hours" for `PT5H`. Null for a length in any other form. */
function windowName(window: string | null): string | null {
  const [, days, hours] = /^P(?:(\d+)D|T(\d+)H)$/.exec(window ?? "") ?? [];
  if (days === "7") return "Week";
  if (days) return days === "1" ? "Day" : `${days} days`;
  if (hours) return hours === "1" ? "1 hour" : `${hours} hours`;
  return null;
}

/** In milliseconds. Null for a length in any other form. */
function windowLength(window: string | null): number | null {
  const [, days, hours] = /^P(?:(\d+)D|T(\d+)H)$/.exec(window ?? "") ?? [];
  if (days) return Number(days) * 24 * 3_600_000;
  return hours ? Number(hours) * 3_600_000 : null;
}

function passedPercent({ window, resets_at }: QuotaMeter, now: number): number | null {
  const length = windowLength(window);
  if (length === null || resets_at === null) return null;
  return Math.min(100, Math.max(0, Math.round((1 - (resets_at - now) / length) * 100)));
}

/** Such as "Fable" for `seven_day_fable`, the pool of one model. Null for the pool of the whole plan. */
function poolName(pool: string): string | null {
  if (pool === "plan") return null;
  const name = pool.replace(/^seven_day_/, "").replaceAll("_", " ");
  return name[0].toUpperCase() + name.slice(1);
}

/** The length of the window. Two of one length are told apart by the vendor's labels, or by their pools when the labels are the same. */
function lineLabel(meter: QuotaMeter, meters: QuotaMeter[]): string {
  const name = windowName(meter.window);
  const sameLength = meters.filter(other => other.window === meter.window);
  if (name === null) return meter.label;
  if (sameLength.length === 1) return name;
  if (sameLength.filter(other => other.label === meter.label).length === 1) return meter.label;
  const pool = poolName(meter.pool);
  return pool === null ? name : `${name}, ${pool}`;
}

/** Whether the plan has more than one pool, each with limits of several lengths. */
function hasPoolsOfLimits(meters: QuotaMeter[]): boolean {
  const pools = Object.values(Object.groupBy(meters, meter => meter.pool));
  return pools.length > 1 && pools.every(pool => new Set(pool?.map(meter => meter.window)).size > 1);
}

/** The pools stay in their order, and the shortest window comes first in each. */
function sortInPools(meters: QuotaMeter[]): QuotaMeter[] {
  const pools = [...new Set(meters.map(meter => meter.pool))];
  return pools.flatMap(pool => meters.filter(meter => meter.pool === pool).toSorted((one, other) => (windowLength(one.window) ?? Infinity) - (windowLength(other.window) ?? Infinity)));
}

function planLines(meters: QuotaMeter[], now: number): PlanLine[] {
  if (!hasPoolsOfLimits(meters)) return meters.flatMap(meter => planLine(meter, meters, null, now));
  return sortInPools(meters).flatMap(meter => {
    const ownPool = meters.filter(other => other.pool === meter.pool);
    return planLine(meter, ownPool, poolName(meter.pool), now);
  });
}

function planLine(meter: QuotaMeter, meters: QuotaMeter[], pool: string | null, now: number): PlanLine[] {
  const line = { key: `${meter.pool} ${meter.meter}`, pool, label: lineLabel(meter, meters), percent: null, ending: "", passed: null, isNear: false, isUsedUp: false };
  // The window ended after the vendor reported it, so its figure is of the window before.
  if (meter.resets_at !== null && meter.resets_at <= now) return [{ ...line, ending: "Reset" }];
  const isUsedUp = meter.state === "exhausted" && meter.used_percent === null;
  if (isUsedUp) return [{ ...line, ending: "Used up", isNear: true, isUsedUp }];
  if (meter.used_percent === null) return [];
  const ending = meter.resets_at === null ? "" : `Resets ${formatComing(meter.resets_at, now)}`;
  return [{ ...line, percent: Math.round(meter.used_percent), ending, passed: passedPercent(meter, now), isNear: meter.used_percent >= nearPercent }];
}

/** Each agent's windows. A pool with no figure is left out unless it is used up. */
export function listPlans(quota: QuotaMeter[], now: number): Plan[] {
  return agentOrder
    .map(agent => {
      const meters = quota.filter(meter => meter.agent === agent);
      return { agent, lines: planLines(meters, now) };
    })
    .filter(plan => plan.lines.length > 0);
}

/** The plans that are open at first: those that the chat and its subagents use. All of them are when no chat says which. */
export function openAgents(chatAgent: Agent | null, laneAgents: (Agent | null)[]): Agent[] {
  const used = [chatAgent, ...laneAgents];
  return used.some(agent => agent !== null) ? agentOrder.filter(agent => used.includes(agent)) : agentOrder;
}

/** The line that says the most about a closed plan: the one with the highest percentage. */
export function highestLine({ lines }: Plan): PlanLine {
  return lines.reduce((highest, line) => ((line.percent ?? -1) > (highest.percent ?? -1) ? line : highest));
}

/** The age of the oldest figure, so that none is older than the panel says. */
export function oldestReport(quota: QuotaMeter[]): number | null {
  return quota.length === 0 ? null : Math.min(...quota.map(meter => meter.seen_at));
}
