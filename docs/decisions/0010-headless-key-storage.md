# 0010 Where a headless host keeps its key

2026-12-22. Accepted.

## Context

Headless Linux and Docker usually have no keychain, and the host must start with nobody there to type a passphrase.

## Decision

If there is a keychain, the key goes there. If not, it goes in a file only the user can read, and the host refuses to
start when others could read it. The key can also come from systemd credentials or a Docker secret. Encrypting the file
comes later.

## Why

It is what SSH servers do with their host keys, and the people who run servers know it. Whoever can read the file can
pose as the host, but not decrypt past traffic. In Docker the folder must be on a persistent volume, or a new container
is a new host.

## Turned down

- An encrypted file from the start: its key would have to sit beside it for the host to start alone.
- Refusing to run without a keychain: rules out Docker and most servers.
