import { expect, test } from "vitest";
import { readAskedPlace } from "./askedPlace";

test("only the Desk and a chat can be asked for", () => {
  expect(readAskedPlace("#open=/desk")).toEqual({ chatID: null });
  expect(readAskedPlace("#open=/chat/0f3a-11")).toEqual({ chatID: "0f3a-11" });
  for (const fragment of ["", "#", "#page_secret=0a", "#open=", "#open=/", "#open=/chat/", "#open=/chat/..", "#open=/chat/a/b", "#open=//example.com", "#open=/settings"]) {
    expect(readAskedPlace(fragment)).toBeNull();
  }
});
