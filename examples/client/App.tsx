// The sample client: the smallest NSH app on xshell-link. It joins hosts with a pairing link and sends them messages, as
// the first milestone (docs/specs/2026-12-22-first-connection.md) asks. README.md says how to run it.

import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { applyPreferences, windowProps } from "xshell-ui";

import { start } from "./src/connection";
import { Home } from "./src/Home";

applyPreferences();
void start();

mount(() => (
  <Window id="main" {...windowProps()}>
    {Home}
  </Window>
));
