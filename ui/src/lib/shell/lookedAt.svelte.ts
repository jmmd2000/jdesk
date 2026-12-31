import { createSubscriber } from "svelte/reactivity";
import { page } from "$app/state";

const checkDelay = 1_000;

/**
 * Whether the user is in this window. A page hears nothing when the focus leaves the window from inside a frame, so it looks each second
 * too.
 */
const watchFocus = createSubscriber(update => {
  const timer = setInterval(update, checkDelay);
  window.addEventListener("focus", update);
  window.addEventListener("blur", update);
  document.addEventListener("visibilitychange", update);
  return () => {
    clearInterval(timer);
    window.removeEventListener("focus", update);
    window.removeEventListener("blur", update);
    document.removeEventListener("visibilitychange", update);
  };
});

export const lookedAt = {
  /** The chat that is on screen while the window has the focus. */
  get chatID(): string | null {
    watchFocus();
    const isLooking = document.hasFocus() && document.visibilityState === "visible";
    return isLooking && page.route.id === "/chat/[id]" ? (page.params.id ?? null) : null;
  },
};
