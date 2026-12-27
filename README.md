# Pumpkin Key Auth

Key-based two-factor authentication for [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) Minecraft servers, with support for primary authentication of offline accounts.

Running a server? See [how to install the plugin](SERVER.md).

> [!IMPORTANT]
> Two-factor authentication for Minecraft accounts is planned for a future update.
> Currently, key-based authentication is available for offline players.

Normally Mojang tells a server who you are. Pumpkin Key Auth adds another way to prove your identity using a **key**.

Your key comes in two parts, and you only need to remember one rule: **share the public one, never the private one.**

## What it doesn't do

Offline account support operates on the same principle as a standard offline-mode Minecraft server, but adds cryptographic authentication instead of trusting a player's username alone.

The plugin does not bypass any DRM systems, unlock paid accounts, distribute Minecraft, or modify the launcher's game ownership checks. It only handles player authentication on servers running the plugin.
