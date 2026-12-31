import { MediaQuery } from "svelte/reactivity";

export type Theme = "system" | "light" | "dark";

/** The start script in `app.html` reads it too, before the first paint. */
const storageKey = "theme";

const isSystemDark = new MediaQuery("prefers-color-scheme: dark");

function readStored(): Theme {
  const stored = localStorage.getItem(storageKey);
  return stored === "light" || stored === "dark" ? stored : "system";
}

/** The colours of the interface. This browser keeps the choice. */
class ThemeChoice {
  current = $state(readStored());

  get isDark(): boolean {
    return this.current === "system" ? isSystemDark.current : this.current === "dark";
  }

  pick(theme: Theme): void {
    this.current = theme;
    if (theme === "system") {
      localStorage.removeItem(storageKey);
      delete document.documentElement.dataset.theme;
    } else {
      localStorage.setItem(storageKey, theme);
      document.documentElement.dataset.theme = theme;
    }
  }
}

export const themeChoice = new ThemeChoice();
