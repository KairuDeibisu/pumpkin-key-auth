# Pumpkin Key Auth

Join a [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) Minecraft server with a key instead of a Minecraft account.

Running a server? See [how to install the plugin](SERVER.md).

Normally Mojang tells a server who you are. A server with this plugin can also let you in with a **key**.
Your key comes in two parts, and you only need to remember one rule: **share the public one, never the
private one.**

## What are the two keys?

Imagine you own a magic stamp. Nobody else in the world has one like it.

| | It's like... | Who can see it? |
|---|---|---|
| **Private key** | The stamp itself | **Only you.** Anyone who has it can pretend to be you. |
| **Public key** | A picture of the mark your stamp makes | **Everyone.** It's safe to share. |

When you join:

1. The server gives you a fresh piece of paper.
2. Your game stamps it with your private key.
3. The server compares the mark with the picture it has. They match, so it must be you!

The stamp never leaves your computer. Having the picture doesn't help anyone copy the stamp, and an old
piece of paper is useless because the server uses a new one every time.

## Set it up (once)

1. **Install the mod.** You need Minecraft 26.4.1 with [Fabric](https://fabricmc.net/use/). Put these in your
   `mods` folder: the [Key Auth mod](https://github.com/KairuDeibisu/pumpkin-key-auth-fabric), Fabric API, and
   Mod Menu (optional, but it gives you the buttons used below).
2. **Start Minecraft and choose a passphrase.** It's the lock on the box you keep your stamp in. Use at least
   8 characters, and don't reuse a password.
3. **Write down your 24 words on paper.** They *are* your private key, written as words. They're the only way
   back in if you forget your passphrase or your computer breaks.
4. **Join the server.** You'll be kicked the first time. That's normal! The message shows your public key.
5. **Send that message to an admin.** Once they approve you, join again and you're in.

From then on, just type your passphrase when Minecraft starts.

## Good to know

- **Your name gets a `+`.** `Alice` shows up as `+Alice`, so nobody mixes you up with a Minecraft account.
- **Your key only works with your username.** If you change your username, ask an admin to approve it again.
- **Pick a username nobody owns.** You can't use the name of a real Minecraft account. If someone buys
  your name later, you still keep it here.
- **Want a skin?** Type `/skin set <username>` to copy the skin of any Minecraft account, or `/skin clear` to
  remove it. Then leave and join again to see it.
- **New computer?** Install the mod there, then open Mod Menu → Pumpkin Key Auth → **Enter phrase** and type
  your 24 words.

## Stay safe

- **Never** share your 24 words, your exported key file or your passphrase. A real admin never needs them.
- An admin only needs your **public key**.
- Did someone see your 24 words? Tell an admin right away, so they can remove your key.

## Something went wrong?

| What you see | What to do |
|---|---|
| "Your key is not approved yet" | Send the message to an admin. |
| "Your key belongs to the username ..." | Join with that username, or ask an admin to change it. |
| "The username ... belongs to a Minecraft account" | Pick another username, then ask an admin to approve that one. |
| "You are not white-listed on this server!" | Ask an admin to run the approve command below again. |
| "Failed to verify username!" | The mod is missing or your key is locked. Restart Minecraft and type your passphrase. |
| Forgot your passphrase | On the unlock screen, click **Forgot it? Use your 24 words**. |

## For admins

| Command | What it does |
|---|---|
| `/keyauth add <username> <public key>` | Lets the player in and adds them to the whitelist |
| `/keyauth remove <username>` | Stops their key from working |
| `/keyauth list` | Shows everyone who is approved |

Before you approve a key, make sure it was really your friend who sent it, for example on a voice call. The
kick message shows the username that person typed, and anyone can type any name.

To install, build or configure the plugin, see [SERVER.md](SERVER.md).
