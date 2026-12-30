# Cale

Cale is a self-hosted web interface to manage Docker containers and Compose stacks, with a focus on reliable redeployments. Written in Rust and SvelteKit.

- Create stacks, edit their compose and `.env` files, start, stop and remove them.
- Redeploy, then wait until the containers are healthy or keep running before calling it a success.
- Pull new images and redeploy, then remove the old ones if they can still be pulled again for a rollback.
- Keep the files and exact images of each deployment, and roll back to any that worked.
- See the volumes a stack left behind, and delete them.
- Follow the logs of deployments and containers.

## Install

Requires Docker with Compose, on an x86-64 Linux machine. In a new `cale` folder:

```sh
curl -O https://raw.githubusercontent.com/lnpdev/cale/main/compose.yaml
docker compose up -d
```

Then open http://localhost:4280.

If Docker runs on another machine, such as a VM, Cale has to accept connections from your network. Create a `.env` file next to `compose.yaml` with the address of the VM, then run `docker compose up -d` again:

```sh
CALE_BIND=192.168.1.20
```

Cale is then at `http://192.168.1.20:4280`. This is plain HTTP, so only do it on a network you trust. To reach Cale from the internet, keep the default and put an HTTPS reverse proxy in front.

Creating an account needs a setup code, printed in the logs when you open the registration page:

```sh
docker compose logs cale
```

To update Cale:

```sh
docker compose pull
docker compose up -d
```

If you forget your password, get a new one with:

```sh
docker compose exec cale cale reset-password <username>
```

Accounts and the deployment history live in the `cale-data` volume. The `.env` files in the history are encrypted with `secret.key`, stored next to the database: back up both. Stacks created from Cale are written to `/opt/stacks` on the host.

Cale lists every stack already running on the machine. To edit and redeploy those that live outside of `/opt/stacks`, mount their folder in `compose.yaml` too, at the same path inside the container. For stacks in `/home/me/docker`:

```yaml
    volumes:
      - /home/me/docker:/home/me/docker
```

## Development

Requires Rust and Bun.

```sh
bun run dev
```

This starts the Rust server and Vite together. Open the URL printed by Vite, it proxies `/api` to the server on `127.0.0.1:4280`.

Cale shows the containers of your own machine, so Docker has to be running. `bun run demo:up` starts two small stacks that cover every state (running, unhealthy, restarting, failed, stopped), and `bun run demo:down` removes them.

Pushing a tag such as `v0.1.0` runs the tests, then publishes the Docker image with this version.

## Build from source

To build the Docker image, then run it with the same `compose.yaml`:

```sh
docker build -t ghcr.io/lnpdev/cale .
docker compose up -d
```

Without Docker:

```sh
bun run build
./target/release/cale server
```

The frontend is embedded in the binary. Use `--listen` or `CALE_LISTEN` to change the address, and `--data-dir` or `CALE_DATA_DIR` to change where the database is stored (`./data` by default). New stacks go to a `stacks` folder next to it, unless `--stacks-dir` or `CALE_STACKS_DIR` says otherwise.

## License

[AGPL-3.0](LICENSE)
