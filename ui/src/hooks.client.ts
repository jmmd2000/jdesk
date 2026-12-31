import { keepPageSecret } from "$lib/data/signIn";

export function init(): void {
  keepPageSecret();
}
