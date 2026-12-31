/** A list of callbacks to run after something changes. */
export class Listeners {
  private readonly callbacks = new Set<() => void>();

  /** Returns a function that takes the callback off the list. */
  add(callback: () => void): () => void {
    this.callbacks.add(callback);
    return () => this.callbacks.delete(callback);
  }

  notify(): void {
    for (const callback of this.callbacks) callback();
  }
}
