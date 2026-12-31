// Where the person is: the first screen, and over it the page of one computer.

import { createNavStack } from "nsh/base";
import type { JoinedHost } from "xshell-link-nsh";

/** A page: the first screen, or the `id` of the host whose page it is. */
export type Page = { host?: string };

export const pages = createNavStack<Page>([{}]);

/** Shows the page of a host, over the first screen. */
export const showHost = (host: JoinedHost) => pages.push({ host: host.id });
