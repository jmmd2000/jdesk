import { SvelteSet } from "svelte/reactivity";

/** The approvals and questions this window answered after another one had. The answer that counted can be the opposite, so the thread keeps saying so. */
export const lateAnswers = new SvelteSet<string>();
