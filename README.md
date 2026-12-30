# Cale

Cale is a self-hosted web interface to manage Docker containers and Compose stacks, with a focus on reliable redeployments. Written in Rust and SvelteKit.

## Run

```sh
docker compose up -d
```

Then open http://localhost:4280. There is no authentication yet, so keep it on localhost.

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

The frontend is embedded in the binary. Use `--listen` or `CALE_LISTEN` to change the address.
