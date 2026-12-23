import { expect, open, test } from "nsh/test";

test("the app starts with xshell-link linked", async () => {
  const app = await open("./App.tsx");
  expect(app.shows("xshell-link is linked")).toBe(true);
});
