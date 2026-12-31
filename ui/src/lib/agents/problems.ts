import type { AgentChoice } from "$lib/messages/replies";

type Problem = NonNullable<AgentChoice["problem"]>;

/** Why an agent can't be started, in a few words. */
export function describeAgentProblem(problem: Problem): string {
  switch (problem.kind) {
    case "not_installed":
      return "Not installed";
    case "too_old":
      return `Needs ${problem.needed_version} or newer`;
    case "no_node":
      return "Node not found";
    case "no_adapter":
      return "Adapter not installed";
  }
}

/** What puts it right, in a terminal. Null when no command does. */
export function commandFor(problem: Problem): string | null {
  switch (problem.kind) {
    case "not_installed":
      return problem.install_command;
    case "too_old":
      return problem.update_command;
    case "no_node":
    case "no_adapter":
      return null;
  }
}
