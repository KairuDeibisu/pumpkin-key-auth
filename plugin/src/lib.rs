//! Lets offline accounts join an online-mode Pumpkin server with an approved key.

mod auth;
mod store;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
};

use pumpkin_plugin_api::{
    Context, EventHandler, EventPriority, EventRef, Plugin, PluginMetadata, Result, Server,
    TextComponent,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
        StringType,
    },
    commands::CommandHandler,
    events::PlayerAuthenticationFailedEvent,
    events_wit::{LoginDecision, LoginIdentity, LoginQuery},
    permission::{Permission, PermissionDefault, PermissionLevel},
    register_plugin,
    uuid::Uuid,
};
use store::Store;

const PERMISSION: &str = "pumpkin-key-auth:command.keyauth";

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
            permissions: vec!["fs.write.data".into()],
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
                match self.decide(&login.player_name, data, &login.server_hash) {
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
    fn decide(
        &self,
        claimed_name: &str,
        answer: &[u8],
        server_hash: &str,
    ) -> Result<LoginIdentity> {
        let key = auth::verify(answer, server_hash).ok_or("Your key could not be verified")?;
        let mut store = lock(&self.0);
        if store.player_name(&key).is_none() {
            let key = hex::encode(key);
            if !store.config.trust_first_use {
                tracing::info!("{claimed_name} tried to join with the unapproved key {key}");
                return Err(format!(
                    "Your key is not approved yet. Ask an admin to run:\n/keyauth add <name> {key}"
                ));
            }
            store.add(claimed_name, &key)?;
            tracing::info!("Remembered the key {key} for {claimed_name}");
        }
        let name = store.player_name(&key).ok_or("Your key is not approved")?;
        let (high, low) = auth::player_uuid(&key);
        Ok(LoginIdentity {
            id: Uuid { high, low },
            name,
        })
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
    fn run(&self, args: &ConsumedArgs) -> Result<String> {
        let word = |name: &str| match args.get_value(name) {
            Arg::Simple(value) => Ok(value),
            _ => Err(format!("Missing {name}")),
        };
        let mut store = lock(&self.store);
        match self.action {
            Action::List => {
                let players: Vec<_> = store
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
                store.add(&name, &word("key")?)?;
                Ok(format!("{}{name} can join now", store.config.name_prefix))
            }
            Action::Remove => {
                let name = word("name")?;
                store.remove(&name)?;
                Ok(format!("{name} can no longer join"))
            }
        }
    }
}

impl CommandHandler for KeyCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        match self.run(&args) {
            Ok(message) => {
                sender.send_message(TextComponent::text(&message));
                Ok(1)
            }
            Err(message) => Err(CommandError::CommandFailed(TextComponent::text(&message))),
        }
    }
}

register_plugin!(KeyAuth);
