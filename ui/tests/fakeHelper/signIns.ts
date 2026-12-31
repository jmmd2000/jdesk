import { randomBytes } from "node:crypto";

/** The real helper makes a new token for each sign-in. This one works any number of times. */
export const startPath = "/start?token=fake";

/** The browsers that are signed in: a page secret for each cookie. */
export class FakeSignIns {
  private readonly cookieName: string;
  private readonly secrets = new Map<string, string>();

  constructor(port: number) {
    this.cookieName = `jdesk_${port}`;
  }

  /** Returns the headers that sign a browser in and lead it to the interface, or null for a wrong token. */
  start(address: string): Record<string, string> | null {
    if (address !== startPath) return null;
    const [cookie, secret] = [randomBytes(32).toString("hex"), randomBytes(32).toString("hex")];
    this.secrets.set(cookie, secret);
    return { "set-cookie": `${this.cookieName}=${cookie}; HttpOnly; SameSite=Strict; Path=/`, location: `/#page_secret=${secret}` };
  }

  hasCookie(cookies: string | undefined): boolean {
    return this.findSecret(cookies) !== undefined;
  }

  hasSecret(cookies: string | undefined, secret: unknown): boolean {
    return typeof secret === "string" && this.findSecret(cookies) === secret;
  }

  private findSecret(cookies = ""): string | undefined {
    const cookie = cookies
      .split("; ")
      .find(pair => pair.startsWith(`${this.cookieName}=`))
      ?.slice(this.cookieName.length + 1);
    return this.secrets.get(cookie ?? "");
  }
}
