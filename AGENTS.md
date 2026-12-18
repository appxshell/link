# Link Shell

Link Shell: App X Shell's cross-device connectivity layer, built on iroh (link.xshell.app): direct connections first, a relay as fallback, self-hostable.

Before changing anything, load the organization's skills: `npx skills add appxshell/skills` (and `npx skills add longbridge/nsh` for NSH work). They cover setup, docs, commits and pull requests, releases, and App X Shell names and brand. The same rules for people are in [CONTRIBUTING](https://github.com/appxshell/.github/blob/main/CONTRIBUTING.md).

## Commands

None yet: this repository holds only the plan. When code arrives, `make check` and `make test` follow `codebase-setup`,
and this section lists them.

## Working here

- README.md and README.zh.md change together; `docs/social-preview.png` stays in both.
- Pull requests only, English commits, branch names `<type>/<topic>`.

## Constraints

- A node, a relay, or the client library is something people will host themselves: no telemetry, and nothing that only works against our relay.
- "App X Shell" and its logo are not licensed under Apache-2.0 (see `NOTICE`).

## Where to read

- [README.md](README.md)
