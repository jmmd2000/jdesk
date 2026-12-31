// See https://svelte.dev/docs/kit/types#app.d.ts
declare global {
  namespace App {}

  interface Window {
    /** Ends the watch of the script in `app.html`. */
    startWatch?: AbortController;
  }
}

export {};
