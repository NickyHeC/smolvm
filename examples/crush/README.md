# Crush in a machine

[Crush](https://github.com/charmbracelet/crush) is Charm's coding agent for the
terminal. This recipe runs it with `--yolo` inside a smol machine: it edits
files and runs commands without asking, and the machine, with its own kernel,
is the boundary instead of Crush's prompts. The API key stays on the host, and
the machine reaches only the model provider.

## Set up

Download Crush on the host and check it against the release's checksums. The
machine is `arm64` on Apple silicon and other ARM hosts, `x86_64` on x86_64
Linux.

```bash
V=1.0.0 ARCH=arm64 DL=$(mktemp -d)
URL=https://github.com/charmbracelet/crush/releases/download/v$V
curl -fsSL --output-dir "$DL" -O "$URL/crush_${V}_Linux_$ARCH.tar.gz" -O "$URL/checksums.txt"
(cd "$DL" && grep " crush_${V}_Linux_$ARCH.tar.gz\$" checksums.txt | shasum -a 256 -c -)
```

From your project directory, create the machine with the project mounted at
`/workspace`. Start it with `OPENAI_API_KEY` set in the host's environment,
then copy Crush in: the machine cannot download it, since it reaches only
`api.openai.com`.

```bash
smolvm machine create --name crush -s path/to/crush.smolfile -v "$PWD:/workspace"
smolvm machine start --name crush
smolvm machine cp "$DL/crush_${V}_Linux_$ARCH.tar.gz" crush:/tmp/crush.tar.gz
smolvm machine exec --name crush -- sh -c "tar xzf /tmp/crush.tar.gz -C /tmp &&
  install -m 755 /tmp/crush_${V}_Linux_$ARCH/crush /usr/local/bin/crush"
```

Crush stays installed across stops. The key is read when `machine start` runs,
so set `OPENAI_API_KEY` again before each start.

## Run

```bash
smolvm machine exec -it --name crush -e COLORTERM=truecolor -- crush --yolo
```

`machine exec` sets `TERM=xterm-256color` and passes no `COLORTERM`, so without
`-e COLORTERM=truecolor` Crush draws in 256 colours. On its first run Crush
asks for a model: choose one under OpenAI, and it uses the bound key without
asking for one.

## What is isolated

- **Your host.** Crush and everything it runs see the machine's own
  filesystem and `/workspace`, nothing else of the host.
- **The key.** The machine's `OPENAI_API_KEY` holds a placeholder
  (`SMOL_PLACEHOLDER_OPENAI_…`). The host swaps in the real key only on HTTPS
  requests to `api.openai.com`, so Crush works while nothing in the machine
  can read the key ([credential substitution](../../docs/credential-substitution.md)).
- **The network.** Any other host is refused: a name does not resolve, and a
  connection to an IP address is refused. Crush's own check for a new version
  (`api.github.com`) is refused too, which it ignores.
  `smolvm machine egress-events --name crush` lists what was refused.

## What is not

- **`/workspace` is your project, read and write.** Crush can change or
  delete anything in it, and writes its sessions to `.crush/` there. Commit
  first, or copy the project in with `smolvm machine cp` instead of mounting it.
- **The provider.** Crush can send anything it reads to `api.openai.com`, and
  use the key there for anything the key allows. A project key with a spend
  limit bounds that.

Package mirrors are outside the allowlist too, so `apk add` finds no packages.
Add the hosts you need to `allow_hosts`, and each is another place data can go.
For another provider, change the binding's name, variable and host and the
`allow_hosts` entry to that provider's (Crush's environment variables are
listed in its docs).

## Two other shapes, not built here

- **Tools in the machine, Crush on the host.** Crush can hide its built-in
  `bash` tool and add a plugin tool whose command is `smolvm machine exec`.
  Only shell commands move into the machine: Crush's file tools still read
  and write the host, and shell state is not kept between calls.
- **Client and server.** `crush server` runs in the machine and the TUI on the
  host connects with `--host`. The server's TCP listener has no
  authentication, so it would be reached only through a port forwarded to the
  host's loopback.

## Measured

On macOS arm64 with smolvm 1.41.2 and Crush 1.0.0, the setup above ran as
written. The first start, with the image pull, took 5 s and a restart under a
second. Over `machine exec -it` the TUI drew in its alternate screen, took
typed prompts, reflowed when the terminal shrank from 120x40 to 100x32, asked
before quitting on `ctrl+c`, and on a second `ctrl+c` exited 0 and restored
the screen. With `gpt-4.1-mini`, Crush edited a file in `/workspace` (the edit
appeared on the host) and ran it. Its fetch of `https://example.com` failed
with `no such host`, and the guest's request to `1.1.1.1` was refused. The
guest held only the placeholder: no file in the machine, its disks or the
session transcript contained the real key.
