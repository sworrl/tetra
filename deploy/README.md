# Deploying Tetra (Debian 13 LXC)

Target host profile: Debian 13 (trixie), `x86_64`, `2 vCPU`, **`1024 MB` RAM at runtime** (`1536 MB` temporary RAM recommended when compiling `tetra-server` on the container), `8 GB` disk. The increase from 512 MB is required by the `tetra-gravity-head-v1` hydrology atlas warm-up: the first cold `/api/godot/bootstrap` builds four face atlases sequentially (~19 s on 2 vCPU), peaking several hundred MB. Steady state is much lower; the included service allows `MemoryMax=900M`. Give the first cold bootstrap up to ~45 s (the Godot client timeout is set accordingly).

## Setup inside the LXC

1. Install Caddy and SQLite, and create the service user:

```bash
apt update && apt install -y caddy sqlite3
useradd --system --home /var/lib/tetra --create-home tetra
mkdir -p /opt/tetra/web/downloads /etc/tetra
```

2. Build `tetra-server` (for `x86_64-unknown-linux-gnu`) and optional WASM WebUI (`trunk build --release` from `crates/tetra-client`), then copy:
- `tetra-server` -> `/usr/local/bin/tetra-server`
- `web/` (or `dist/`) -> `/opt/tetra/web/`
- `deploy/tetra-server.toml` -> `/etc/tetra/tetra-server.toml`
- `deploy/tetra-server.service` -> `/etc/systemd/system/tetra-server.service`
- `deploy/Caddyfile` -> `/etc/caddy/Caddyfile` (replace domain placeholder with your hostname)

3. Configure `/etc/tetra/tetra-server.env` for private `tetra-admin` access (public `/admin` routes stay disabled):

```ini
TETRA_ADMIN_BIND=10.10.10.25:9090
TETRA_ADMIN_DEVICE_ID=<provisioned-device-id>
TETRA_ADMIN_PUBKEY=<ed25519-pubkey-hex>
```

Provision the local Windows operator vault with:

```bash
TETRA_ADMIN_SSH_HOST=<your-ssh-host> TETRA_ADMIN_REMOTE_ADDR=10.10.10.25:9090 tetra-admin --provision
```

4. Enable and start both services, forward ports `80` and `443` from the host reverse proxy, and verify `https://<your-domain>/health` returns `200` and `/admin` returns `404`.
