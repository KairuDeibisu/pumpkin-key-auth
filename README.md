# Pumpkin Key Auth

Lets players without a Minecraft account that Mojang can verify join an online-mode Pumpkin server.
Their client proves who they are with a personal Ed25519 key.

- `plugin/`: the Pumpkin plugin. It needs a server with the `player-authentication-failed` event
  (Pumpkin branch [`feat/v0.3-plugin-api`](https://github.com/Pumpkin-MC/Pumpkin/tree/feat/v0.3-plugin-api)).
- `fabric-mod/`: the client mod for Minecraft 26.4.1. It needs Fabric API.

## Build

```bash
(cd plugin && cargo build --release --target wasm32-wasip3)
(cd fabric-mod && ./gradlew build) # needs JDK 25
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

Put the mod and Fabric API in `mods/`. The first time the title screen shows, you choose a passphrase
of at least 8 characters. It encrypts your private key in `config/pumpkin-key-auth/identity.key`
(PBKDF2 and AES-256-GCM), and you enter it each time you start the game. A key from an older version
of the mod is kept and encrypted the same way.

Next you see 24 words. Write them down: they are your private key as a BIP-39 phrase, and the only way
back in if you forget the passphrase or lose the file. The passphrase does not protect the words, so
anyone who has them can join as you.

The settings in Mod Menu (optional) copy your public key, show the words, export them to a file, and
restore a key from either. Restoring asks for a new passphrase and keeps the replaced key as
`identity-replaced-<time>.key`, still encrypted with its old one. The public key is also in the kick
message of a server that does not know it yet.
