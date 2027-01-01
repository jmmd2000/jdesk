// See https://svelte.dev/docs/kit/types#app.d.ts
declare global {
  namespace App {}

  interface Window {
    /** The script in `app.html` keeps no more failures once this is true. */
    isPageWatched?: boolean;
  }
}

export {};
