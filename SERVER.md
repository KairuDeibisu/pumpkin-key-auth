# Pumpkin Key Auth: server setup

For players, see the [beginner's guide](README.md).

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
2. Start the server and allow the file and HTTP permissions when it asks. Without an interactive console,
   add this to `pumpkin.toml` instead:

   ```toml
   [plugins.overrides."pumpkin-key-auth"]
   allowed_permissions = ["fs.write.data", "http.outbound"]
   ```

Commands: `/keyauth add <name> <key>`, `/keyauth remove <name>`, `/keyauth list`.

A key is bound to the username it was approved for, so `<name>` must be the player's username. The key is
rejected with any other username, ignoring upper and lower case. To change the username of a key, run
`/keyauth add` again with the new one.

A username that belongs to a Minecraft account cannot be approved: the plugin asks Mojang first, and
approves nobody new while Mojang cannot be reached. This is only checked when a key is approved for a
username the first time, so a player keeps their name if someone registers it later. After `/keyauth remove`
it is checked again.

`/keyauth add` also puts the player on the server's whitelist, under the name and UUID they have in the game.
`/keyauth remove` leaves them there, but their key is no longer accepted. Keys remembered by
`trust_first_use` are not whitelisted.

Players who joined with a key can change their own skin. They see the change after they rejoin:

- `/skin set <username>`: copy the current skin and cape of a Minecraft account. The server gets them from
  Mojang, which is what the HTTP permission is for. Minecraft only shows skins signed by Mojang, so a picture
  or a link does not work.
- `/skin clear`: go back to the default skin.

To turn this off for players, deny them the permission `pumpkin-key-auth:command.skin`.

`plugins/data/pumpkin-key-auth/config.json`:

- `trust_first_use`: remember unknown keys instead of rejecting them. Anyone with the mod can then
  join, and a banned player can come back with a new key.
- `name_prefix`: put before every name so nobody can take the name of a Mojang account. A username that is
  too long with it is cut off in the game.

## Client

Players need the [Fabric mod](https://github.com/KairuDeibisu/pumpkin-key-auth-fabric). Its README explains how to set up a key.
