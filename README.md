# spytheserver

Watch CPU, memory and swap on your Linux servers from one web page.

An **agent** on each server sends signed stats to a **client** every 2 seconds. The client serves the dashboard. Agents only send, so the servers need no open ports.

```
server: agent ──UDP 9000──▶ client ◀──HTTP 8080── your browser
```

## Build

Needs Linux and Rust 1.85 or newer.

```sh
cargo build --release
```

This produces `target/release/client` and `target/release/agent`. Copy `agent` to each server.

## Set up

On the machine that will show the dashboard, add a server and start the client:

```sh
client add web-1
client 0.0.0.0:9000
```

`add` prints a token. On that server, register with it and start the agent:

```sh
agent register --url <client-address>:9000 --token <token>
agent
```

Open <http://127.0.0.1:8080> on the client machine.

To try it all on one machine, start the client with no arguments and register with `127.0.0.1:9000`.

## Commands

| Command | What it does |
|---|---|
| `client [udp_addr] [web_addr]` | Receive stats and serve the dashboard. Defaults: `127.0.0.1:9000`, `127.0.0.1:8080`. |
| `client add <name>` | Add a server and print its token. |
| `client remove <name>` | Remove a server. Its packets are ignored from then on. |
| `agent register --url <client:port> --token <token>` | Save where to send and how to sign. |
| `agent` | Send stats. |

Config lives in `~/.config/spytheserver/`, for the user who ran the command.

## Security

- Packets are signed with HMAC-SHA256. The client drops unknown agents, bad signatures and replayed packets.
- Stats are **not encrypted**. Across an untrusted network, use a VPN such as WireGuard.
- A token is a secret. Send it to a server over SSH or another private channel.
- The dashboard has **no login**. Keep it on `127.0.0.1`.

## When a server does not show up

- **"Never reported":** check that the client listens on `0.0.0.0:9000`, not only `127.0.0.1`, and that the firewall allows UDP 9000.
- **"check the clocks on both machines"** in the client output: the two clocks differ by more than 60 seconds.

## Limits

- No installable package or service file yet, so you start the agent yourself.
- CPU history lives in the browser tab and resets on reload.

## Development

```sh
cargo test
cargo run --bin client
cargo run --bin agent
```
