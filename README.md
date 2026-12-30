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

All data lives in the `cale-data` volume.

## Development

Requires Rust and Bun.

```sh
bun run dev
```

This starts the Rust server and Vite together. Open the URL printed by Vite, it proxies `/api` to the server on `127.0.0.1:4280`.

## Build from source

```sh
bun run build
./target/release/cale server
```

The frontend is embedded in the binary. Use `--listen` or `CALE_LISTEN` to change the address, and `--data-dir` or `CALE_DATA_DIR` to change where the database is stored (`./data` by default).
