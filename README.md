# Link Shell

English | [简体中文](README.zh.md)

![Link Shell](docs/social-preview.png)

The cross-device connectivity layer of App X Shell, built on iroh: direct connections first, relay as fallback, and you can host it yourself. The goal: as long as one server or computer is online, all your devices can reach each other. Website: link.xshell.app.

## Planned pieces

- Node: runs on a server or a computer
- Client library: for each shell to connect through, with a connection management UI
- Relay: deployment config for the public relay lives in `deploy/`, and you can host your own

## Phase 1 goal

A phone and a browser reach `dsh web` on a computer through the relay.

## License

Apache-2.0.
