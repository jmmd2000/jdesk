import type { ChatServer } from "$lib/messages/replies";

export const stateLabels = { failed: "Didn't start", needs_sign_in: "Needs sign-in" } as const satisfies Record<NonNullable<ChatServer["state"]>, string>;
