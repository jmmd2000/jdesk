import { z } from "zod";
import { SvelteSet } from "svelte/reactivity";

const storageKey = "favourite_models";

function readStored(): string[] {
  try {
    return z.array(z.string()).parse(JSON.parse(localStorage.getItem(storageKey) ?? "[]"));
  } catch {
    // What another version left there is no list of models.
    return [];
  }
}

/** The models at the top of the picker, by `favouriteKey`. This browser keeps them. */
class FavouriteModels {
  readonly keys = new SvelteSet(readStored());

  toggle(key: string): void {
    if (!this.keys.delete(key)) this.keys.add(key);
    localStorage.setItem(storageKey, JSON.stringify([...this.keys]));
  }
}

export const favouriteModels = new FavouriteModels();
