// The sample client: the smallest NSH app on xshell-link-nsh. It pairs with hosts by their pairing codes and sends them
// messages, as the first milestone (docs/specs/2026-12-22-first-connection.md) asks. README.md says how to run it.

import { mount } from "nsh";
import { NavStack } from "nsh/base";
import { Window } from "nsh/desktop";
import { applyPreferences } from "xshell-ui";

import { start } from "./src/connection";
import { Home } from "./src/Home";
import { HostPage } from "./src/HostPage";
import { pages } from "./src/navigation";

applyPreferences();
void start();

mount(() => (
  <Window id="main">
    {() => (
      <NavStack class="flex-1" state={pages}>
        {({ host }) => (host === undefined ? <Home /> : <HostPage id={host} />)}
      </NavStack>
    )}
  </Window>
));
