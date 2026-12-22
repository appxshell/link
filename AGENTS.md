# link.xshell

link.xshell: App X Shell's device-to-device connections, built on iroh (link.xshell.app): direct connections first, a
relay as fallback, self-hostable. It is a platform-layer package that apps embed, not an app.

Before changing anything, load the organization's skills: `bunx skills add appxshell/skills` (and `bunx skills add longbridge/nsh` for NSH work). They teach how to work at each stage. The rules (branches, commits, pull requests, languages, releases, names) are written only in [CONTRIBUTING](https://github.com/appxshell/.github/blob/main/CONTRIBUTING.md); this file adds only what is particular to this repository.

## Commands

None yet: this repository holds only the plan. When code arrives, `make check` and `make test` follow `codebase-setup`,
and this section lists them.

## Working here

- Names: the public name is link.xshell, the repository appxshell/link, the NSH package `xshell-link`, the relay
  program Link Relay. Never write "Link Shell": link has no app of its own (see `brand/naming.md` in
  appxshell/xshell.app).
- Roles: say host (the always-on service on a computer that embeds link, such as DSH's host service) and client (the
  app on another device that connects to it). There is no standalone link program.
- Each app's own protocol runs over link's streams, and every stream carries the peer device's identity; link does
  not proxy HTTP.

## Constraints

- The package, a host built on it, and Link Relay are things people will run or host themselves: no telemetry, and nothing that only works against our relay.
- "App X Shell" and its logo are not licensed under Apache-2.0 (see `NOTICE`).

## Where to read

- [README.md](README.md)
