# Pumpkin Key Auth

Lets players without a Minecraft account that Mojang can verify join an online-mode Pumpkin server.
Their client proves who they are with a personal Ed25519 key.

- `plugin/`: the Pumpkin plugin. It needs a server with the `player-authentication-failed` event
  (Pumpkin branch [`feat/v0.3-plugin-api`](https://github.com/Pumpkin-MC/Pumpkin/tree/feat/v0.3-plugin-api)).
- [pumpkin-key-auth-fabric](https://github.com/KairuDeibisu/pumpkin-key-auth-fabric): the client mod for Minecraft 26.4.1, in its own repository.

## Build

```bash
cd plugin
cargo build --release --target wasm32-wasip3
```

The plugin needs the `wasm32-wasip3` Rust target. Build the server and the plugin from the same Pumpkin
commit: the server refuses plugins built for a different version of the API. `plugin/Cargo.lock` pins that
commit, and `cargo update -p pumpkin-plugin-api` moves it to the newest one.

## Server

1. Copy `plugin/target/wasm32-wasip3/release/pumpkin_key_auth.wasm` to `plugins/`.
2. Start the server and allow the file permission when it asks. Without an interactive console,
   add this to `pumpkin.toml` instead:

   ```toml
   [plugins.overrides."pumpkin-key-auth"]
   allowed_permissions = ["fs.write.data"]
   ```

Commands: `/keyauth add <name> <key>`, `/keyauth remove <name>`, `/keyauth list`.

`plugins/data/pumpkin-key-auth/config.json`:

- `trust_first_use`: remember unknown keys instead of rejecting them. Anyone with the mod can then
  join, and a banned player can come back with a new key.
- `name_prefix`: put before every name so nobody can take the name of a Mojang account.

## Client

Players need the [Fabric mod](https://github.com/KairuDeibisu/pumpkin-key-auth-fabric). Its README explains how to set up a key.
