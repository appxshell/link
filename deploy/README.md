# Host your own relay

English | [简体中文](README.zh.md)

A relay introduces two devices and passes on their encrypted data when no direct path opens. With one of your own,
nobody else's server sees which of your devices connect and when. It takes a small Linux server, a domain name and two
files from this folder: `compose.yaml` and `relay.toml`. The program is upstream
[`iroh-relay`](https://github.com/n0-computer/iroh/tree/main/iroh-relay); there is no relay code of ours. Link Relay,
the public one we are going to run, will use the same two files. A third, `discovery.toml`, adds [a discovery
service](#add-a-discovery-service), for apps that pair by short code.

link doesn't send push notifications. Hosting your own relay changes only the relay used for connections, and doesn't
affect an app's own push notifications.

> [!NOTE]
> These steps were walked on one Linux machine, with a test certificate authority in place of Let's Encrypt. The relay's
> have since been followed on a public server too, with Let's Encrypt, and so has the way for [when port 443 is
> taken](#when-port-443-is-taken), with Caddy's certificate. The discovery service got its certificate from a file there:
> it takes one from Let's Encrypt alone, which couldn't be tried.

## What you need

- **A Linux server** with a public IPv4 address and [Docker](https://docs.docker.com/engine/install/) with its Compose
  plugin, on x86-64 or ARM64. The smallest one will do: with a few devices the relay takes a few megabytes of memory.
  What counts is traffic, and only what doesn't go direct.
- **A domain name** for the relay, such as `relay.example.com`, whose DNS you can change.
- **Three open ports**, in the server's own firewall and in the provider's if it has one:

| Port     | What for                                                                                                            |
| -------- | ------------------------------------------------------------------------------------------------------------------- |
| TCP 443  | The relay itself, and getting its certificate                                                                       |
| UDP 7842 | Telling a device its public address. Without it devices still connect, but more of their traffic stays on the relay |
| TCP 80   | Lets a device notice that a network, such as a hotel's, wants it to sign in first. Devices connect without it       |

If another program already has port 443, see [below](#when-port-443-is-taken).

## Set it up

1. **Point the name at the server**: an A record with its IPv4 address, and an AAAA record only if the server has IPv6.
   Leave out any CDN or proxy, since the relay has to answer on the name itself. Do this and the ports first: after
   five failures Let's Encrypt makes you wait.

2. **Get the two files**, on the server, in a folder of their own:

   ```sh
   mkdir link-relay && cd link-relay
   curl -fsSLO https://raw.githubusercontent.com/appxshell/link/main/deploy/compose.yaml
   curl -fsSLO https://raw.githubusercontent.com/appxshell/link/main/deploy/relay.toml
   ```

3. **Fill in `relay.toml`**: your domain name as `hostname`, and your email address as `contact`, which goes to Let's
   Encrypt with the request for a certificate. If the server has no IPv6, also take the `#` off `http_bind_addr`.

4. **Start it.** The relay requests its certificate at once and renews it by itself. By starting it you accept
   [Let's Encrypt's terms](https://letsencrypt.org/repository/).

   ```sh
   docker compose up -d
   ```

5. **Check it**, after half a minute, from another computer:

   ```sh
   curl https://relay.example.com/healthz
   ```

   ```json
   { "status": "ok", "version": "1.7.0", "git_hash": "unknown" }
   ```

## Use it

Only the host needs to be told: give the relay's address, `https://relay.example.com`, to the app's always-on program,
where that app keeps its relay setting. Its devices learn the relay from the host when they pair.

To see it work with nothing else, start the [sample host](../examples/host/README.md) with `--relay
https://relay.example.com` and pair a device that is on another network, such as a phone on mobile data. Then ask the
relay, on the server:

```sh
curl -s http://127.0.0.1:9090/metrics | grep -E '^relayserver_(accepts|qad_connections|bytes_sent)_total'
```

`accepts` counts the devices that connected, `bytes_sent` what it passed on. If `qad_connections` stays at 0, UDP 7842
is closed somewhere.

**Devices that are already paired** know only the old relay. So that none has to pair again, let the host announce the
new one before it changes over: for the sample host that is `--next-relay`, and for a program of your own [Moving to
another relay](../docs/reference/host.md#moving-to-another-relay).

## Add a discovery service

You need one only for an app that pairs by [short code](../docs/design/short-code.md), twelve digits to type when a
pairing link can be neither scanned nor pasted. The host leaves word there of where to find it, and the other device
looks it up. Links pair without it. The program is upstream
[`iroh-dns-server`](https://github.com/n0-computer/iroh/tree/main/iroh-dns-server), and as small as the relay.

It wants TCP port 443 as the relay does, so on the relay's server it takes **a second public IPv4 address**, which many
providers rent out, and a second domain name, such as `dns.example.com`.

1. **Point the new name at the second address**, with an A record alone, and open TCP 443 there.

2. **Keep the relay to the first address.** Take the `#` off `http_bind_addr` in `relay.toml` and put that address in
   place of `0.0.0.0`. The relay's other ports follow it. It then has no IPv6, so remove its name's AAAA record if there
   is one.

   If the provider translates addresses, `ip -4 address` shows others than the public ones. Then use those, here and in
   the next step.

3. **Get the third file**, in the same folder, and fill in its first part: `domains`, `letsencrypt_contact`, and the
   second address as `bind_addr`.

   ```sh
   curl -fsSLO https://raw.githubusercontent.com/appxshell/link/main/deploy/discovery.toml
   ```

4. **Start it.** The first line makes it one of the things that `docker compose` looks after in this folder. The relay
   has to let go of the second address first. As with the relay, you accept Let's Encrypt's terms.

   ```sh
   echo COMPOSE_PROFILES=discovery >> .env
   docker compose restart relay
   docker compose up -d
   ```

5. **Check it** from another computer, as you did the relay: `curl https://dns.example.com/healthz`.

Then give `https://dns.example.com` to the app **on both sides**, the always-on program and the devices, where it keeps
its discovery setting: a code is found only by a device that asks the same service. For the sample host that is
`--discovery`. The host needs a relay too, and one that admits everyone, since a code is typed by a device that no list
has yet.

**On a server of its own** the service needs no second address: get `compose.yaml` and `discovery.toml` alone, put
`0.0.0.0` as `bind_addr`, write the same line to `.env`, and start it with `docker compose up -d discovery`.

## Who can use it

The relay is open to everyone who knows its address, unless you say otherwise. They can't read anything or get into your
devices, only use up your traffic, and each connection may send 2 MiB a second at most. To change that, edit
`[limits.client.rx]`.

To admit only your own devices, list the identities of the host and of every device, on a line above `[tls]`:

```toml
access.allowlist = ["8a88e3dd…", "ca93ac17…"]
```

That needs an app that shows people these identities; the samples here don't. A new device has to be on the list before
it can pair through the relay. `iroh-relay` can also ask for a shared token, but link has no way yet to give a device
the token of its host's relay, so don't use that.

The discovery service can't be closed. One address may write there once every 4 seconds, and everyone may read.

## What they see and keep

The relay sees both devices' IP addresses and identities, when they connect and how much they send, never what they say.
On disk it keeps its certificate and the account it got it with. Its log holds errors, and its numbers on port 9090 can
be read only on the server.

The discovery service sees the IP address of whoever makes or types a short code, and when. It keeps what hosts leave
there for a week: an identity made for that one code, and the address of the host's relay. The host's own identity, its
name and the secret digits never get there. Anyone can read what it keeps. Its log holds errors, and its numbers on port
9117 can be read only on the server. If you run it for other people, your app's privacy note should say so.

## Look after it

| To                                      | Do                                                                                                                                    |
| --------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| Change `relay.toml` or `discovery.toml` | Edit it, then `docker compose restart`. Devices reconnect by themselves                                                               |
| Update                                  | Download `compose.yaml` again when an app moves to a newer link, then `docker compose up -d`. It names the versions link is made with |
| See what's wrong                        | `docker compose logs`                                                                                                                 |
| Stop and remove it                      | `docker compose down`. Add `--volumes` to delete the certificates too                                                                 |

### When it doesn't work

| What you see                                                    | Why, and what to do                                                                                                                                                                                                                               |
| --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Address family not supported by protocol` in the log           | The server has no IPv6. Take the `#` off `http_bind_addr` in `relay.toml`                                                                                                                                                                         |
| `Address in use` in the log                                     | Another program has port 80 or 443. See the next section. If the relay and the discovery service are in each other's way, give [each its own address](#add-a-discovery-service)                                                                   |
| `Address not available` in the log                              | The server doesn't have the address in `http_bind_addr` or `bind_addr`. `ip -4 address` shows those it has                                                                                                                                        |
| `Order(BadAuth(…` in the log, and `curl` can't connect securely | Let's Encrypt didn't reach the relay on the name. Check the DNS record, then that port 443 is open from outside. The relay tries again by itself. After five failures in an hour Let's Encrypt refuses more, and then allows one every 12 minutes |
| `healthz` answers, but devices stay relayed                     | UDP 7842 is closed, or their networks allow no direct path, as some offices and mobile networks don't                                                                                                                                             |

### When port 443 is taken

Give the relay another port, and a certificate that something else on the server gets and renews, such as Certbot.
Replace `relay.toml` down to `cert_dir` with:

```toml
enable_quic_addr_discovery = true
metrics_bind_addr = "127.0.0.1:9090"
http_bind_addr = "[::]:8080"

[tls]
hostname = "relay.example.com"
https_bind_addr = "[::]:8443"
cert_mode = "Reloading"
manual_cert_path = "/letsencrypt/live/relay.example.com/fullchain.pem"
manual_key_path = "/letsencrypt/live/relay.example.com/privkey.pem"
```

These are Certbot's paths. Let the relay read its folder with a file of your own beside `compose.yaml`, which an update
then leaves alone, `compose.override.yaml`:

```yaml
services:
  relay:
    volumes:
      - /etc/letsencrypt:/letsencrypt:ro
```

If Caddy has port 443, it already gets a certificate for each name in its configuration. Only its own user can read them,
so the relay has to run as that user: put the numbers that `id caddy` shows in place of `987:989`.

```yaml
services:
  relay:
    user: "987:989"
    volumes:
      - /var/lib/caddy/.local/share/caddy/certificates/acme-v02.api.letsencrypt.org-directory/relay.example.com:/caddy:ro
```

The paths in `relay.toml` are then `/caddy/relay.example.com.crt` and `/caddy/relay.example.com.key`.

The certificate must come from a public authority: link accepts no other. The relay reads it again once a day. Open TCP
8443 in place of 443, and give apps
`https://relay.example.com:8443`. Networks that let only the usual ports through, as some offices do, will block it, so
a server where 443 is free is better.

## Why it is set up this way

The reasons are in [the relay's design page](../docs/design/relay.md).
