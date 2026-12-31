import type { Shape } from "./messageShapes";
import type { Colour, Picture } from "./picture";

/** What a loading state draws with. */
export interface Scene {
  picture: Picture;
  shapes: Shape[];
  mark: MarkDot[];
  /** Where the words of the loaded messages are, in dots. Empty until the messages are there. */
  words: Place[];
  colours: Record<"text" | "bubble" | "words", Colour>;
  /** The colour of the chat's agent. */
  hue: Colour;
}

export interface Place {
  x: number;
  y: number;
}

/** A dot of an agent's logo, from the logo's middle. */
export interface MarkDot extends Place {
  colour: Colour;
}

/** The time of a frame, in milliseconds. */
export interface Moment {
  /** Since the dots came in. */
  shown: number;
  /** Since the messages are there, or null while they load. */
  arrived: number | null;
}

/** How much of the messages shows. */
export interface Reveal {
  opacity: number;
  /** The messages above this row of dots are hidden. */
  top?: number;
}

export interface LoadingEffect {
  /** How long the messages take to arrive, in milliseconds. */
  length: number;
  draw: (scene: Scene, moment: Moment) => Reveal;
}
