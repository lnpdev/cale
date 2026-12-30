# Cale

Cale is a self-hosted web interface to manage Docker containers and Compose stacks, with a focus on reliable redeployments. Written in Rust and SvelteKit.

## Run

```sh
docker compose up -d
```

Then open http://localhost:4280. Creating an account needs a setup code, printed in the logs when you open the registration page:

```sh
docker compose logs cale
```

If you forget your password, get a new one with:

```sh
docker compose exec cale cale reset-password <username>
```

Accounts and the deployment history live in the `cale-data` volume. The `.env` files in the history are encrypted with `secret.key`, stored next to the database: back up both. Stacks created from Cale are written to `/opt/stacks` on the host.

To edit and redeploy stacks that live elsewhere, mount their folder in `compose.yaml` too, at the same path inside the container.

## Development

Requires Rust and Bun.

```sh
bun run dev
```

This starts the Rust server and Vite together. Open the URL printed by Vite, it proxies `/api` to the server on `127.0.0.1:4280`.

Cale shows the containers of your own machine, so Docker has to be running. `bun run demo:up` starts two small stacks that cover every state (running, unhealthy, restarting, failed, stopped), and `bun run demo:down` removes them.

## Build from source

```sh
bun run build
./target/release/cale server
```

The frontend is embedded in the binary. Use `--listen` or `CALE_LISTEN` to change the address, and `--data-dir` or `CALE_DATA_DIR` to change where the database is stored (`./data` by default). New stacks go to a `stacks` folder next to it, unless `--stacks-dir` or `CALE_STACKS_DIR` says otherwise.
