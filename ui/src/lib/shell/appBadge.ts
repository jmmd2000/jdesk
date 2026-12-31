/** Puts a number on the installed app's taskbar icon, or takes it off at zero. Not every browser can. */
export function showAppBadge(count: number): void {
  if (!("setAppBadge" in navigator)) return;
  // A page that is not installed has no icon, and some browsers refuse then.
  navigator.setAppBadge(count).catch(() => undefined);
}
