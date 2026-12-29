#![recursion_limit = "256"]

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use bot_runtime::{CommandRegistry, ModuleSet, RegistryBuilder, build_registry};
use contracts::board::MAX_PAGE;
use contracts::{BoardProvider, ScopeKind};
use leaderboard::custom_id::{LbId, LbNav, LbScope};
use secrecy::SecretString;
use serde_json::Value;
use serenity::all::{
    ApplicationId,
    CreateCommand,
    GenericChannelId,
    GuildId,
    Permissions,
    UserId,
};
use songbird::Songbird;
use sqlx::postgres::PgPoolOptions;
use zayden_app::applications::{AppKind, Slot};
use zayden_app::config::BotConfig;
use zayden_app::modules::{ModuleStates, find, validate};
use zayden_app::state::AppState;
use zayden_core::fragment::{check_limits, fragment_path};
use zayden_core::{Capabilities, Guard, IdMatch, Identity, ModuleCtx, StaffLevel};

const GUILD: GuildId = GuildId::new(1_234_567_890);

const FRAGMENTS: &[&str] = &[
    "admin arcade",
    "admin discover",
    "admin honeypot",
    "admin market",
    "admin milestones add",
    "admin milestones list",
    "admin milestones remove",
    "admin qotd",
    "admin roles",
    "admin trivia",
    "admin verify manual",
    "admin verify panel",
    "economy craft",
    "economy daily",
    "economy dig",
    "economy gift",
    "economy goals",
    "economy inventory",
    "economy lotto",
    "economy mine",
    "economy prestige",
    "economy send",
    "economy work",
    "fun 8ball",
    "fun bored",
    "fun choose",
    "fun emote",
    "fun fortune",
    "fun joke",
    "fun pressf",
    "fun random",
    "fun rate",
    "fun reverse",
    "fun ship",
    "fun spin",
    "me links",
    "me privacy",
    "me profile",
    "me rank",
    "me stars",
    "me wallet",
    "me xp",
    "moderator infraction",
    "moderator logs",
    "moderator market block",
    "moderator market close",
    "moderator market unblock",
    "moderator market void",
    "moderator restrict",
    "moderator rules",
    "play arcade hangman",
    "play arcade scramble",
    "play casino blackjack",
    "play casino coinflip",
    "play casino higherorlower",
    "play casino roll",
    "play casino rps",
    "play casino tictactoe",
    "play jellyfin guess",
    "play party mostlikely",
    "play party nhie",
    "play party tod",
    "play party trivia",
    "play party wyr",
    "top arcade",
    "top chess",
    "top counting",
    "top deadlock",
    "top gambling",
    "top jellyfin",
    "top levels",
    "top me",
    "top trivia",
];

const COMMANDS: &[&str] = &[
    "Report GIF",
    "admin",
    "animal",
    "chess",
    "counting",
    "counting-config",
    "custom_msg",
    "deadlock",
    "destiny2",
    "economy",
    "family",
    "fetch_suggestions",
    "freegames",
    "fun",
    "give_star",
    "good",
    "jellyfin",
    "lfg",
    "link",
    "marathon",
    "me",
    "moderator",
    "music",
    "palworld",
    "play",
    "server",
    "shop",
    "ticket",
    "top",
    "unlink",
    "voice",
    "watch",
];

const REMOVED: &[&str] = &[
    "8ball",
    "arcade",
    "arcade-config",
    "blackjack",
    "bored",
    "choose",
    "coinflip",
    "counting leaderboard",
    "craft",
    "daily",
    "dig",
    "discover-config",
    "emote",
    "fortune",
    "gift",
    "goals",
    "hangman",
    "higherorlower",
    "honeypot",
    "infraction",
    "inventory",
    "jellyfin guess",
    "joke",
    "leaderboard",
    "levels",
    "link status",
    "logs",
    "lotto",
    "manverify",
    "mine",
    "mostlikely",
    "nhie",
    "panel",
    "pressf",
    "prestige",
    "profile",
    "qotd",
    "random",
    "rank",
    "rate",
    "reaction_role",
    "reverse",
    "roll",
    "rps",
    "rules",
    "scramble",
    "send",
    "ship",
    "spin",
    "stars",
    "tictactoe",
    "tod",
    "trivia",
    "trivia-config",
    "watch privacy",
    "watch trivia",
    "work",
    "wyr",
    "xp",
];

const BOARDS: &[&str] = &[
    "arcade.hangman",
    "arcade.pie",
    "arcade.scramble",
    "counting.current",
    "counting.high",
    "counting.total",
    "counting.users",
    "deadlock.squad",
    "discover.chess",
    "gambling.coins",
    "gambling.eggplants",
    "gambling.gems",
    "gambling.higherlower",
    "gambling.lottotickets",
    "jellyfin.all",
    "jellyfin.guess",
    "levels.voice",
    "levels.xp",
    "party.trivia",
];

/// An id of each button and menu, and who may use it. For `InHandler`, make sure the
/// handler really checks.
const COMPONENTS: &[(&str, Guard)] = &[
    ("accounts_unlink:steam", Guard::Anyone),
    ("accounts_unlink_cancel", Guard::Anyone),
    ("adopt_accept", Guard::InHandler),
    ("adopt_decline", Guard::InHandler),
    ("arcade:hm:0000000000000001:0000:0000000:q", Guard::InHandler),
    ("arcade:pie:a:0000000000000001", Guard::Anyone),
    ("blackjack_hit", Guard::Invoker),
    ("discover:", Guard::Anyone),
    ("hol_higher", Guard::Invoker),
    ("hosting_cancel:1", Guard::InHandler),
    ("hosting_confirm:1", Guard::InHandler),
    ("hosting_order:game", Guard::Anyone),
    ("jellyfin_link_cancel:1", Guard::InHandler),
    ("lb:", Guard::Anyone),
    ("lfg_alternative", Guard::Anyone),
    ("lfg_copy", Guard::InHandler),
    ("lfg_delete", Guard::InHandler),
    ("lfg_edit", Guard::InHandler),
    ("lfg_join", Guard::Anyone),
    ("lfg_kick", Guard::InHandler),
    ("lfg_kick_menu", Guard::InHandler),
    ("lfg_leave", Guard::Anyone),
    ("lfg_settings", Guard::InHandler),
    ("lfg_tags_add", Guard::InHandler),
    ("lfg_tags_remove", Guard::InHandler),
    ("market_close:1", Guard::InHandler),
    ("market_confirm:1", Guard::InHandler),
    ("market_edit:1", Guard::InHandler),
    ("market_history", Guard::Anyone),
    ("market_interested", Guard::Anyone),
    ("market_media:sell", Guard::Anyone),
    ("market_mine", Guard::Anyone),
    ("market_new:sell", Guard::Anyone),
    ("market_not_me:1", Guard::InHandler),
    ("market_pick", Guard::InHandler),
    ("market_renew:1", Guard::InHandler),
    ("market_report", Guard::Anyone),
    ("market_sold:1", Guard::InHandler),
    ("market_tag_pick:1", Guard::InHandler),
    ("market_tags:1", Guard::InHandler),
    ("market_waiting", Guard::InHandler),
    ("marry_accept", Guard::InHandler),
    ("marry_decline", Guard::InHandler),
    ("modlogs:", Guard::InHandler),
    ("music_control:skip", Guard::InHandler),
    ("music_queue_page:1", Guard::Anyone),
    ("party:emote:report", Guard::Anyone),
    ("party:f:0000000000000001", Guard::Anyone),
    ("party:ml:0000000000000001:join", Guard::Anyone),
    ("party:ml:0000000000000001:start", Guard::InHandler),
    ("party:ml:0000000000000001:vote", Guard::Anyone),
    ("party:nhie:0000000000000001:have", Guard::Anyone),
    ("party:nhie:next", Guard::Anyone),
    ("party:spin:again", Guard::Anyone),
    ("party:tod:random", Guard::Anyone),
    ("party:tod:skip:dare", Guard::Anyone),
    ("party:tod:truth", Guard::Anyone),
    ("party:trivia:0000000000000001:0", Guard::Anyone),
    (
        "party:trivia:0000000000000001:mark:0000000000000001:c",
        Guard::Staff(StaffLevel::Manager),
    ),
    ("party:trivia:0000000000000001:next", Guard::InHandler),
    ("party:trivia:0000000000000001:open", Guard::Anyone),
    ("party:trivia:0000000000000001:reveal", Guard::InHandler),
    ("party:wyr:0000000000000001:a", Guard::Anyone),
    ("party:wyr:next", Guard::Anyone),
    ("prestige_cancel", Guard::Invoker),
    ("prestige_confirm", Guard::Invoker),
    ("profile_privacy", Guard::Anyone),
    ("shop_next", Guard::Anyone),
    ("suggestions_accept", Guard::Staff(StaffLevel::Moderator)),
    ("suggestions_reject", Guard::Staff(StaffLevel::Moderator)),
    ("support_close", Guard::InHandler),
    ("support_faq", Guard::Anyone),
    ("support_solved", Guard::InHandler),
    ("support_still_open", Guard::InHandler),
    ("support_ticket", Guard::Anyone),
    ("ticket_create", Guard::Anyone),
    ("ttt_00", Guard::InHandler),
    ("ttt_accept", Guard::Anyone),
    ("ttt_cancel", Guard::Invoker),
    ("verify", Guard::Anyone),
    ("voice_bitrate", Guard::Anyone),
    ("voice_claim", Guard::InHandler),
    ("voice_delete", Guard::InHandler),
    ("voice_kick", Guard::Anyone),
    ("voice_kick_menu", Guard::InHandler),
    ("voice_limit", Guard::Anyone),
    ("voice_password", Guard::Anyone),
    ("voice_privacy", Guard::Anyone),
    ("voice_privacy_menu", Guard::InHandler),
    ("voice_region", Guard::Anyone),
    ("voice_region_menu", Guard::InHandler),
    ("voice_rename", Guard::Anyone),
    ("voice_transfer", Guard::Anyone),
    ("voice_transfer_menu", Guard::InHandler),
    ("voice_trust", Guard::Anyone),
    ("voice_trust_menu", Guard::InHandler),
    ("watch_guess_open:1", Guard::Anyone),
    ("watch_party_cancel:1", Guard::InHandler),
    ("watch_party_join:1", Guard::Anyone),
    ("watch_party_leave:1", Guard::Anyone),
];

const MODALS: &[(&str, Guard)] = &[
    ("create_ticket", Guard::Anyone),
    ("discover:", Guard::Anyone),
    ("hosting_spec:game", Guard::Anyone),
    ("lfg_create", Guard::Anyone),
    ("lfg_edit", Guard::InHandler),
    ("market_details:sell", Guard::Anyone),
    ("market_edit:1", Guard::InHandler),
    ("market_media:sell", Guard::Anyone),
    ("market_report", Guard::Anyone),
    ("market_sold:1", Guard::InHandler),
    ("palworld_save_upload", Guard::Anyone),
    ("party:trivia:0000000000000001:answer", Guard::Anyone),
    ("party:triviaadd", Guard::Staff(StaffLevel::Manager)),
    ("suggestions_accept", Guard::Staff(StaffLevel::Moderator)),
    ("suggestions_reject", Guard::Staff(StaffLevel::Moderator)),
    ("voice_bitrate", Guard::InHandler),
    ("voice_limit", Guard::InHandler),
    ("voice_password", Guard::InHandler),
    ("voice_rename", Guard::InHandler),
    ("watch_guess_modal:1", Guard::Anyone),
];

/// Words that may follow a command with subcommands without naming one.
const PROSE: &[&str] = &[
    "and", "answer", "are", "has", "makes", "opens", "plays", "posts", "sends",
    "set", "shows",
];

struct Bot {
    modules: ModuleSet,
    caps: Arc<Capabilities>,
    registry: Arc<CommandRegistry>,
}

/// The keys some modules refuse to start without hold placeholders.
fn config() -> BotConfig {
    BotConfig {
        discord_token: SecretString::from("test-bot-token"),
        bungie_api_key: Some(SecretString::from("test-bungie-key")),
        ai_provider_key: Some(SecretString::from("test-ai-key")),
        google_api_key: Some(SecretString::from("test-google-key")),
        discord_client_secret: None,
        spotify: None,
        ai_api_endpoint: String::new(),
        ai_model: String::new(),
        ai_model_structured: String::new(),
        ai_model_pro: String::new(),
        bot_owner: 0,
        zayden_guild: 0,
        llamad2_guild: 0,
        zayden_id: 0,
        maria_id: None,
        auto_leave: false,
        error_log_webhook: None,
        normal_log_webhook: None,
        cf_proxy_url: None,
        deadlock_api_key: None,
        youtube_cookies: None,
        palworld_paldex_url: None,
        palworld_palcalc_url: None,
        palworld_save_dir: None,
        palworld_uploads_dir: PathBuf::new(),
        pelican: None,
        jellyfin: None,
        hosting: None,
        redirect_uri: String::new(),
        dashboard_url: String::new(),
        bind_addr: String::new(),
        invite_url: None,
        upgrade_url: None,
        kofi_verification_token: None,
        patreon: None,
        youtube: None,
        discord_sku_pro: None,
        discord_sku_ultra: None,
        radio_stations: Arc::from(Vec::new()),
    }
}

async fn bot() -> Result<Bot, Box<dyn Error>> {
    let config = config();
    let pool = PgPoolOptions::new().connect_lazy("postgres://localhost/unused")?;
    let app = Arc::new(AppState::new(pool, &config));
    let me = Identity {
        application_id: ApplicationId::new(1),
        user_id: UserId::new(1),
        slot: Slot::Zayden,
        kind: AppKind::Default,
    };
    let cx = ModuleCtx { app: &app, config: &config, me };

    let list = zayden::module_list(&cx, &Songbird::serenity()).await;
    let modules = ModuleSet::new(list.finish()?.modules)?;
    let caps = modules.capabilities(Arc::clone(&app));
    let registry = build_registry(&modules, &caps)?;

    let ids = modules.ids();
    let linked = ids.iter().map(String::as_str).collect::<Vec<_>>();
    validate(&linked, &registry.commands_by_module())?;

    Ok(Bot { modules, caps, registry })
}

fn json(commands: &[CreateCommand<'_>]) -> Vec<Value> {
    commands.iter().map(|c| serde_json::to_value(c).unwrap_or_default()).collect()
}

fn name(node: &Value) -> &str {
    node.get("name").and_then(Value::as_str).unwrap_or_default()
}

/// Every command, subcommand group and subcommand, space-joined.
fn paths(commands: &[CreateCommand<'_>]) -> BTreeSet<String> {
    fn walk(node: &Value, path: String, found: &mut BTreeSet<String>) {
        let options = node.get("options").and_then(Value::as_array);
        for option in options.into_iter().flatten() {
            if matches!(option.get("type").and_then(Value::as_u64), Some(1 | 2)) {
                walk(option, format!("{path} {}", name(option)), found);
            }
        }
        found.insert(path);
    }

    let mut found = BTreeSet::new();
    for command in json(commands) {
        walk(&command, name(&command).to_owned(), &mut found);
    }
    found
}

const fn is_word(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_')
}

fn bare(token: &str) -> &str {
    token.trim_end_matches(|c| !is_word(c))
}

/// Each `/command` in `text`, with the words that follow it up to any punctuation.
fn mentions(text: &str) -> Vec<Vec<&str>> {
    let mut tokens = text.split_whitespace().peekable();
    let mut found = Vec::new();
    while let Some(token) = tokens.next() {
        let Some(mut token) = token.trim_start_matches('(').strip_prefix('/') else {
            continue;
        };
        let mut words = vec![bare(token)];
        while bare(token) == token
            && let Some(next) = tokens.next_if(|next| next.starts_with(is_word))
        {
            token = next;
            words.push(bare(next));
        }
        found.push(words);
    }
    found
}

/// The path a mention names, if no such command or subcommand is registered.
fn unknown_path(words: &[&str], paths: &BTreeSet<String>) -> Option<String> {
    let mut path = String::new();
    for word in words {
        let next = if path.is_empty() {
            (*word).to_owned()
        } else {
            format!("{path} {word}")
        };
        if paths.contains(&next) {
            path = next;
            continue;
        }
        let children = format!("{path} ");
        let prose = !path.is_empty()
            && (PROSE.contains(word)
                || !paths.iter().any(|p| p.starts_with(&children)));
        return (!prose).then_some(next);
    }
    None
}

#[tokio::test]
async fn fragments_follow_the_umbrella_layout() {
    let bot = bot().await.unwrap();
    let mut builder = RegistryBuilder::new();
    bot.modules.register_all(&mut builder).unwrap();
    bot.modules.register_shared(&mut builder, &bot.caps).unwrap();

    let mut found = builder
        .into_parts()
        .fragments
        .iter()
        .map(|fragment| fragment_path(&**fragment))
        .collect::<Vec<_>>();
    found.sort_unstable();

    assert_eq!(found, FRAGMENTS);
    let registered = paths(&bot.registry.all_definitions());
    for path in FRAGMENTS {
        assert!(registered.contains(*path), "/{path} is not in the definitions");
    }
}

#[tokio::test]
async fn top_level_commands_are_the_umbrellas_and_what_stays() {
    let bot = bot().await.unwrap();

    let definitions = json(&bot.registry.all_definitions());
    let mut found = definitions.iter().map(name).collect::<Vec<_>>();
    found.sort_unstable();

    assert_eq!(found, COMMANDS);
}

#[tokio::test]
async fn removed_commands_are_not_registered() {
    let bot = bot().await.unwrap();

    let registered = paths(&bot.registry.all_definitions());
    let found = REMOVED
        .iter()
        .filter(|path| registered.contains(**path))
        .collect::<Vec<_>>();

    assert_eq!(found, Vec::<&&str>::new());
}

#[tokio::test]
async fn default_permissions_are_limited_to_staff_commands() {
    let bot = bot().await.unwrap();

    let found = json(&bot.registry.all_definitions())
        .iter()
        .filter_map(|command| {
            let bits = command.get("default_member_permissions")?;
            if bits.is_null() {
                return None;
            }
            let bits = serde_json::from_value::<Permissions>(bits.clone()).unwrap();
            Some((name(command).to_owned(), bits))
        })
        .collect::<BTreeMap<_, _>>();

    let expected = [
        ("admin", Permissions::MANAGE_GUILD),
        ("counting-config", Permissions::MANAGE_GUILD),
        ("custom_msg", Permissions::ADMINISTRATOR),
        ("fetch_suggestions", Permissions::ADMINISTRATOR),
        ("moderator", Permissions::MODERATE_MEMBERS),
    ]
    .map(|(command, bits)| (command.to_owned(), bits));
    assert_eq!(found, BTreeMap::from(expected));
}

#[tokio::test]
async fn turning_a_module_off_removes_its_commands_within_limits() {
    let bot = bot().await.unwrap();
    let all = paths(&bot.registry.all_definitions());
    let by_module = bot.registry.commands_by_module();
    let toggled = bot
        .modules
        .ids()
        .into_iter()
        .filter(|id| find(id).is_some())
        .collect::<Vec<_>>();
    assert!(toggled.iter().any(|id| id == "gambling"));

    for id in toggled {
        let states = ModuleStates::from([(id.clone(), false)]);
        let definitions = bot.registry.definitions_for(GUILD, &states);
        assert_eq!(check_limits(&definitions), Ok(()), "{id} off");

        let left = paths(&definitions);
        for path in by_module.get(id.as_str()).into_iter().flatten() {
            assert!(all.contains(path.as_ref()), "/{path} is never registered");
            assert!(!left.contains(path.as_ref()), "{id} off still has /{path}");
        }
    }
}

#[tokio::test]
async fn persona_names_only_registered_commands() {
    let bot = bot().await.unwrap();
    let registered = paths(&bot.registry.all_definitions());

    let mentions = mentions(zayden::persona::WORLD);
    let unknown = mentions
        .iter()
        .filter_map(|words| unknown_path(words, &registered))
        .collect::<Vec<_>>();

    assert!(mentions.contains(&vec!["counting", "saves", "buy"]));
    assert_eq!(unknown, Vec::<String>::new());
}

#[tokio::test]
async fn every_board_fits_a_button_id() {
    let bot = bot().await.unwrap();
    let widest = |kind| match kind {
        ScopeKind::Server => LbScope::Server,
        ScopeKind::Channel => LbScope::Channel(GenericChannelId::new(u64::MAX - 1)),
        ScopeKind::Global => LbScope::Global,
    };
    let mut keys = Vec::new();
    let mut unique = HashSet::new();

    for (_, provider) in bot.caps.offered::<dyn BoardProvider>() {
        let mut choices = HashSet::new();
        for board in provider.boards() {
            let key = board.key;
            keys.push(key);
            assert!(unique.insert(key), "{key} is offered twice");
            assert!(choices.insert(board.choice), "{key} repeats a choice");
            assert!(!board.scopes.is_empty(), "{key} has no scope");
            assert!(!board.periods.is_empty(), "{key} has no period");

            for &scope in board.scopes {
                for &period in board.periods {
                    for nav in [LbNav::Prev, LbNav::Next, LbNav::Me] {
                        let id = LbId {
                            key,
                            scope: widest(scope),
                            period,
                            page: MAX_PAGE,
                            nav,
                        };
                        let text = id.to_string();
                        assert!(text.len() <= 100, "{text} is too long");
                        assert_eq!(LbId::parse(&text), Some(id));
                    }
                }
            }
        }
    }
    keys.sort_unstable();

    assert_eq!(keys, BOARDS);
}

fn pattern(id: IdMatch) -> String {
    match id {
        IdMatch::Exact(id) | IdMatch::Prefix(id) => id.into_owned(),
    }
}

#[tokio::test]
async fn every_button_and_modal_has_the_listed_guard() {
    let bot = bot().await.unwrap();
    let mut builder = RegistryBuilder::new();
    bot.modules.register_all(&mut builder).unwrap();
    bot.modules.register_shared(&mut builder, &bot.caps).unwrap();
    let parts = builder.into_parts();

    let mut unlisted = parts
        .components
        .values()
        .map(|component| pattern(component.id_match()))
        .collect::<BTreeSet<_>>();
    for &(id, guard) in COMPONENTS {
        let component = parts.components.lookup(id).expect(id);
        assert_eq!(component.guard(id), guard, "{id}");
        unlisted.remove(&pattern(component.id_match()));
    }
    assert_eq!(unlisted, BTreeSet::new(), "buttons missing from COMPONENTS");

    let mut unlisted = parts
        .modals
        .values()
        .map(|modal| pattern(modal.id_match()))
        .collect::<BTreeSet<_>>();
    for &(id, guard) in MODALS {
        let modal = parts.modals.lookup(id).expect(id);
        assert_eq!(modal.guard(id), guard, "{id}");
        unlisted.remove(&pattern(modal.id_match()));
    }
    assert_eq!(unlisted, BTreeSet::new(), "modals missing from MODALS");
}
