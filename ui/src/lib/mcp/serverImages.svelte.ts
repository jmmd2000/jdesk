import { SvelteMap } from "svelte/reactivity";
import { helper } from "$lib/helper.svelte";

/** The images that the user has given to MCP servers. One belongs to the name of a server, wherever the server is from. */
class ServerImages {
  private readonly hashes = new SvelteMap<string, string>();

  async load(): Promise<void> {
    try {
      const images = await helper.actions.listServerImages();
      this.hashes.clear();
      for (const { server, hash } of images) this.hashes.set(server, hash);
    } catch (error) {
      // Each server has its mark still, and the next connection reads them again.
      console.warn("The images of the servers didn't load", error);
    }
  }

  /** The hash of the image, or undefined for a server with none. */
  of(server: string): string | undefined {
    return this.hashes.get(server);
  }
}

export const serverImages = new ServerImages();
