import { asset } from "$app/paths";

/** Puts a dot on the icon of the browser's tab, or takes it off. */
export function showTabIcon(hasDot: boolean): void {
  const link = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
  if (link) link.href = asset(hasDot ? "/icon-waiting.svg" : "/icon.svg");
}
