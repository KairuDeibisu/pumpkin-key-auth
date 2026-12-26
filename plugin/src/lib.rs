//! Lets offline accounts join an online-mode Pumpkin server with an approved key.

mod auth;
mod mojang;
mod skin;
mod store;

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::{Duration, Instant},
};

use pumpkin_plugin_api::{
    Context, EventHandler, EventPriority, EventRef, Plugin, PluginMetadata, Result, Server,
    TextComponent,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
        StringType,
    },
    commands::CommandHandler,
    events::{PlayerAuthenticationFailedEvent, PlayerLoginEvent},
    events_wit::{LoginDecision, LoginIdentity, LoginQuery},
    host::player::PlayerSkin,
    permission::{Permission, PermissionDefault, PermissionLevel},
    register_plugin,
    scheduler::schedule_delayed_task,
    uuid::Uuid,
};
use store::Store;

const PERMISSION: &str = "pumpkin-key-auth:command.keyauth";
const SKIN_PERMISSION: &str = "pumpkin-key-auth:command.skin";
/// Mojang limits how often a server may ask.
const SKIN_COOLDOWN: Duration = Duration::from_secs(10);

type SharedStore = Arc<Mutex<Store>>;

fn lock(store: &SharedStore) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

struct KeyAuth {
    store: OnceLock<SharedStore>,
}

impl Plugin for KeyAuth {
    fn new() -> Self {
        Self {
            store: OnceLock::new(),
        }
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "pumpkin-key-auth".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: Vec::new(),
            description: "Lets offline accounts join with an approved key".into(),
            dependencies: Vec::new(),
            permissions: vec!["fs.write.data".into(), "http.outbound".into()],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        let store = Store::load(PathBuf::from(context.get_data_folder()))?;
        if store.config.trust_first_use {
            tracing::warn!("trust_first_use is on: anyone with the mod can join");
        }
        let store = Arc::new(Mutex::new(store));
        let _ = self.store.set(Arc::clone(&store));

        context.register_event_handler::<PlayerAuthenticationFailedEvent, _>(
            Login(Arc::clone(&store)),
            EventPriority::Normal,
            true,
        );

        // Blocking, so the skin is there before anyone sees the player.
        context.register_event_handler::<PlayerLoginEvent, _>(
            ApplySkin(Arc::clone(&store)),
            EventPriority::Normal,
            true,
        );

        context.register_permission(&Permission {
            node: PERMISSION.into(),
            description: "Manage the keys that may join".into(),
            default: PermissionDefault::Op(PermissionLevel::Three),
            children: Vec::new(),
        })?;
        let word = || ArgumentType::String(StringType::SingleWord);
        let handler = |action| KeyCommand {
            action,
            store: Arc::clone(&store),
        };
        let command = Command::new(&["keyauth".into()], "Manage the keys that may join")
            .then(CommandNode::literal("list").execute(handler(Action::List)))
            .then(
                CommandNode::literal("add").then(
                    CommandNode::argument("name", &word())
                        .then(CommandNode::argument("key", &word()).execute(handler(Action::Add))),
                ),
            )
            .then(
                CommandNode::literal("remove")
                    .then(CommandNode::argument("name", &word()).execute(handler(Action::Remove))),
            );
        context.register_command(command, PERMISSION.into()).await;

        context.register_permission(&Permission {
            node: SKIN_PERMISSION.into(),
            description: "Change your own skin".into(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        })?;
        let last_fetch = Arc::default();
        let handler = |action| SkinCommand {
            action,
            store: Arc::clone(&store),
            last_fetch: Arc::clone(&last_fetch),
        };
        let command =
            Command::new(&["skin".into()], "Change your skin")
                .then(CommandNode::literal("set").then(
                    CommandNode::argument("username", &word()).execute(handler(SkinAction::Set)),
                ))
                .then(CommandNode::literal("clear").execute(handler(SkinAction::Clear)));
        context
            .register_command(command, SKIN_PERMISSION.into())
            .await;
        Ok(())
    }
}

struct Login(SharedStore);

impl EventHandler<PlayerAuthenticationFailedEvent> for Login {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerAuthenticationFailedEvent>) {
        let Ok(mut login) = event.get() else { return };
        match &login.answer {
            None if matches!(login.decision, LoginDecision::Deny) => {
                login.decision = LoginDecision::Query(LoginQuery {
                    channel: auth::CHANNEL.into(),
                    data: Vec::new(),
                });
            }
            Some(answer) if answer.channel == auth::CHANNEL => {
                // Without the mod there is no data, and the usual message stays.
                let Some(data) = &answer.data else { return };
                match self
                    .decide(&login.player_name, data, &login.server_hash)
                    .await
                {
                    Ok(identity) => login.decision = LoginDecision::Accept(identity),
                    Err(message) => login.kick_message = TextComponent::text(&message),
                }
            }
            _ => return,
        }
        if event.set(login).is_err() {
            tracing::error!("The login decision was refused");
        }
    }
}

impl Login {
    async fn decide(
        &self,
        claimed_name: &str,
        answer: &[u8],
        server_hash: &str,
    ) -> Result<LoginIdentity> {
        let key = auth::verify(answer, server_hash).ok_or("Your key could not be verified")?;
        let (is_new, trust_first_use) = {
            let store = lock(&self.0);
            (store.username(&key).is_none(), store.config.trust_first_use)
        };
        if is_new {
            let key_text = hex::encode(key);
            if !trust_first_use {
                tracing::info!("{claimed_name} tried to join with the unapproved key {key_text}");
                return Err(format!(
                    "Your key is not approved yet. Ask an admin to run:\n/keyauth add {claimed_name} {key_text}"
                ));
            }
            lock(&self.0).check(claimed_name, &key)?;
            mojang::check_name_is_free(claimed_name).await?;
            lock(&self.0).add(claimed_name, &key)?;
            tracing::info!("Remembered the key {key_text} for {claimed_name}");
        }
        let store = lock(&self.0);
        let username = store.username(&key).ok_or("Your key is not approved")?;
        // Minecraft usernames ignore case.
        if !username.eq_ignore_ascii_case(claimed_name) {
            tracing::info!("{claimed_name} tried to join with the key of {username}");
            return Err(format!(
                "Your key belongs to the username {username}. Join with that username"
            ));
        }
        let name = store.game_name(username);
        let (high, low) = auth::player_uuid(&key);
        Ok(LoginIdentity {
            id: Uuid { high, low },
            name,
        })
    }
}

/// `/whitelist add` cannot do this before the player's first join: Mojang does not know the name.
fn whitelist(server: &Server, game_name: &str, key: &auth::PublicKey) {
    let (high, low) = auth::player_uuid(key);
    let whitelist = server.get_whitelist_manager();
    // An entry from before the key was bound to another username has the old name.
    let _ = whitelist.remove_player(Uuid { high, low });
    if !whitelist.add_player(game_name, Uuid { high, low }) {
        tracing::warn!("{game_name} was not added to the whitelist");
    }
}

fn approve(
    server: &Server,
    store: &SharedStore,
    name: &str,
    key: &auth::PublicKey,
) -> Result<String> {
    let mut store = lock(store);
    store.add(name, key)?;
    let game_name = store.game_name(name);
    whitelist(server, &game_name, key);
    Ok(format!("{name} can join now as {game_name}"))
}

/// Answers a command that has already returned. The console reads the log.
fn reply(server: &Server, player: Option<Uuid>, message: &str) {
    match player {
        Some(id) => {
            if let Some(player) = server.get_player_by_uuid(id) {
                player.send_system_message(TextComponent::text(message), false);
            }
        }
        None => tracing::info!("{message}"),
    }
}

enum Action {
    List,
    Add,
    Remove,
}

struct KeyCommand {
    action: Action,
    store: SharedStore,
}

impl KeyCommand {
    fn run(&self, sender: &CommandSender, server: &Server, args: &ConsumedArgs) -> Result<String> {
        let word = |name: &str| match args.get_value(name) {
            Arg::Simple(value) => Ok(value),
            _ => Err(format!("Missing {name}")),
        };
        match self.action {
            Action::List => {
                let players: Vec<_> = lock(&self.store)
                    .players()
                    .map(|(key, name)| format!("{name}: {key}"))
                    .collect();
                Ok(if players.is_empty() {
                    "No keys are approved".into()
                } else {
                    players.join("\n")
                })
            }
            Action::Add => {
                let name = word("name")?;
                let key = auth::parse_key(&word("key")?).ok_or("That is not a valid public key")?;
                let already_bound = lock(&self.store).check(&name, &key)?;
                if already_bound {
                    return approve(server, &self.store, &name, &key);
                }
                let store = Arc::clone(&self.store);
                let player = sender.as_player().map(|player| player.get_id());
                // The server waits for commands, so it must not wait for Mojang in one.
                schedule_delayed_task(1, move |server| async move {
                    let result = mojang::check_name_is_free(&name)
                        .await
                        .and_then(|()| approve(&server, &store, &name, &key));
                    reply(&server, player, &result.unwrap_or_else(|error| error));
                });
                Ok("Checking the username with Mojang...".into())
            }
            Action::Remove => {
                let name = word("name")?;
                lock(&self.store).remove(&name)?;
                Ok(format!("{name} can no longer join"))
            }
        }
    }
}

impl CommandHandler for KeyCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        match self.run(&sender, &server, &args) {
            Ok(message) => {
                sender.send_message(TextComponent::text(&message));
                Ok(1)
            }
            Err(message) => Err(CommandError::CommandFailed(TextComponent::text(&message))),
        }
    }
}

struct ApplySkin(SharedStore);

impl EventHandler<PlayerLoginEvent> for ApplySkin {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLoginEvent>) {
        let Ok(login) = event.get() else { return };
        let id = login.player.get_id();
        let store = lock(&self.0);
        let Some(key) = store.key_of((id.high, id.low)) else {
            return;
        };
        if let Some(skin) = store.skin(&key) {
            login.player.set_skin(&PlayerSkin {
                value: skin.value.clone(),
                signature: Some(skin.signature.clone()),
            });
        }
    }
}

enum SkinAction {
    Set,
    Clear,
}

struct SkinCommand {
    action: SkinAction,
    store: SharedStore,
    last_fetch: Arc<Mutex<BTreeMap<auth::PublicKey, Instant>>>,
}

impl SkinCommand {
    fn run(&self, sender: &CommandSender, args: &ConsumedArgs) -> Result<String> {
        let id = sender
            .as_player()
            .ok_or("Only players have a skin")?
            .get_id();
        let key = lock(&self.store)
            .key_of((id.high, id.low))
            .ok_or("Only players who joined with a key can change their skin here")?;
        match self.action {
            SkinAction::Clear => {
                lock(&self.store).set_skin(&key, None)?;
                Ok("Your skin is cleared. Rejoin to see it".into())
            }
            SkinAction::Set => {
                let Arg::Simple(username) = args.get_value("username") else {
                    return Err("Missing username".into());
                };
                if !store::is_username(&username) {
                    return Err("That is not a Minecraft username".into());
                }
                let mut last_fetch = self
                    .last_fetch
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if last_fetch
                    .get(&key)
                    .is_some_and(|last| last.elapsed() < SKIN_COOLDOWN)
                {
                    return Err("Wait a few seconds before you change your skin again".into());
                }
                last_fetch.insert(key, Instant::now());
                let store = Arc::clone(&self.store);
                // The server waits for commands, so it must not wait for Mojang in one.
                schedule_delayed_task(1, move |server| async move {
                    let result = skin::fetch(&username).await.and_then(|skin| {
                        let message =
                            format!("You have the skin of {}. Rejoin to see it", skin.username);
                        lock(&store).set_skin(&key, Some(skin))?;
                        Ok(message)
                    });
                    reply(&server, Some(id), &result.unwrap_or_else(|error| error));
                });
                Ok("Getting the skin...".into())
            }
        }
    }
}

impl CommandHandler for SkinCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        match self.run(&sender, &args) {
            Ok(message) => {
                sender.send_message(TextComponent::text(&message));
                Ok(1)
            }
            Err(message) => Err(CommandError::CommandFailed(TextComponent::text(&message))),
        }
    }
}

register_plugin!(KeyAuth);
