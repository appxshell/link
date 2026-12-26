# Reference

What link offers to the programs that embed it, one file per unit. It describes what exists; what is still planned is in
the [design pages](../design/README.md).

| Unit                                    | What it is for                                                                                                                                          | Not for                                                                             |
| --------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| [Host, in Rust](host.md)                | An always-on program that lets devices pair and accepts the ones it trusts: invite, accept, list, rename, revoke (server, daemon, QR code, device list) | Connecting to a host, which is the client's. A host in TSX, which doesn't exist yet |
| [Client, in Rust](client.md)            | An app on another device that joins hosts and connects to them (pair, paste a link, dial, known hosts)                                                  | Accepting devices, which is the host's                                              |
| [Link, in TSX](link.md)                 | An NSH app on another device that joins hosts and sends them requests (`Link.start`, `Link.pair`, open the app from a link)                             | Playing host, or streams that stay open: TSX has neither yet                        |
| [Pairing link and protocol](pairing.md) | The exact link, ticket and messages, for a pairing page or for work on link itself                                                                      | Embedding link: a host makes links and a client reads them                          |
