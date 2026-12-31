/** Each small picture of a page is a page that runs, so only a few are there at once. */
export const mostPictures = 6;

/** The small pictures in view that ask for a page, in the order they asked. The first ones have it, and the next gets it when one of them leaves. */
class LivePictures {
  private asking = $state.raw<string[]>([]);

  ask(key: string): void {
    this.asking = [...this.asking, key];
  }

  leave(key: string): void {
    this.asking = this.asking.filter(other => other !== key);
  }

  isLive(key: string): boolean {
    return this.asking.slice(0, mostPictures).includes(key);
  }
}

export const livePictures = new LivePictures();
