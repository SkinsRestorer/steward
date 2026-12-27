use std::collections::HashSet;

use anyhow::{Context as _, Result, ensure};
use poise::serenity_prelude as serenity;
use regex::Regex;

use crate::releases::LatestRelease;

#[derive(Clone, Copy, Debug)]
pub struct CommandField {
    pub name: &'static str,
    pub value: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct StaticCommand {
    pub name: &'static str,
    /// The /help section that lists this command. Must be one of `HelpConfig::groups`.
    pub group: &'static str,
    pub description: &'static str,
    pub title: &'static str,
    pub body: &'static str,
    pub url: Option<&'static str>,
    pub fields: &'static [CommandField],
}

#[derive(Clone, Copy, Debug)]
pub struct AiConfig {
    pub application_guardrail: &'static str,
    pub docs_context_urls: &'static [&'static str],
    /// When set, the model can read single documentation pages whose URL
    /// starts with this prefix, for example pages listed in an llms.txt index.
    pub docs_page_prefix: Option<&'static str>,
    /// Links the model may post. Each entry is a host, which also covers its
    /// subdomains, or a host and path prefix such as `github.com/SkinsRestorer`.
    /// Other links are removed from AI replies.
    pub allowed_links: &'static [&'static str],
    pub model: &'static str,
    pub prompt_injection_patterns: &'static [&'static str],
    pub response_disclaimer: &'static str,
    pub system_prompt: &'static str,
    pub web_search_max_tokens: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct ChatbotConfig {
    pub ai: &'static AiConfig,
    pub channel_name_prefixes: &'static [&'static str],
    pub generation_error_message: &'static str,
    pub max_response_length: usize,
    pub prompt_injection_error_message: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct PasteCheck {
    pub pattern: &'static str,
    pub raw_url: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct TextCheck {
    pub needle: &'static str,
    pub title: &'static str,
    pub content: &'static str,
    pub tips: &'static [&'static str],
    pub link: Option<&'static str>,
}

impl TextCheck {
    /// Include the labels and code fence in the same limits as the rendered reply.
    pub fn fields(&self) -> impl Iterator<Item = (String, String)> {
        let cause = ("Caused By".to_owned(), format!("```{}```", self.needle));
        let tips = self.tips.iter().enumerate().map(|(index, tip)| {
            (
                format!("Tip #{}", index.saturating_add(1)),
                (*tip).to_owned(),
            )
        });
        let more = self
            .link
            .map(|url| ("Read More".to_owned(), url.to_owned()));
        std::iter::once(cause).chain(tips).chain(more)
    }

    fn embed_length(&self) -> usize {
        let length = char_count(self.title).saturating_add(char_count(self.content));
        self.fields().fold(length, |total, (name, value)| {
            total
                .saturating_add(char_count(&name))
                .saturating_add(char_count(&value))
        })
    }

    pub fn footer_limit(&self) -> usize {
        MAX_EMBED_TOTAL_CHARS
            .saturating_sub(self.embed_length())
            .min(MAX_EMBED_FOOTER_CHARS)
    }
}

/// Returns a summary embed for a product's debug dump, or `None` when the text is
/// not such a dump.
pub type DumpAnalyzer = fn(&str, Option<&LatestRelease>) -> Option<serenity::CreateEmbed>;

#[derive(Clone, Copy, Debug)]
pub struct ChecksConfig {
    pub paste_checks: &'static [PasteCheck],
    pub release_url: Option<&'static str>,
    pub text_checks: &'static [TextCheck],
    /// Turns a pasted debug dump into a summary embed. `None` disables dump analysis.
    pub dump_analyzer: Option<DumpAnalyzer>,
}

#[derive(Clone, Copy, Debug)]
pub struct AutouploadConfig {
    pub user_agent: &'static str,
    pub future_uploads_message: fn(&str, &str) -> String,
    pub failed_upload_message: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct HelpConfig {
    /// /help sections, in display order.
    pub groups: &'static [&'static str],
    pub description: &'static str,
    pub embed_title: &'static str,
    pub embed_description: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct LatestConfig {
    pub description: &'static str,
    pub release_url: &'static str,
    pub title: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct ResolvedConfig {
    pub already_resolved_message: &'static str,
    pub description: &'static str,
    pub success_message: &'static str,
    pub tag_id: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct SupportContextConfig {
    pub description: &'static str,
    pub title: &'static str,
    pub url: Option<&'static str>,
}

#[derive(Clone, Copy, Debug)]
pub struct CommandsConfig {
    pub responses: &'static [StaticCommand],
    pub help: HelpConfig,
    pub latest: Option<LatestConfig>,
    pub resolved: ResolvedConfig,
    pub support_context: SupportContextConfig,
}

#[derive(Clone, Copy, Debug)]
pub struct NoPingConfig {
    pub exempt_role_ids: &'static [u64],
    pub staff_role_ids: &'static [u64],
    pub warning_message: fn(serenity::UserId) -> String,
}

#[derive(Clone, Copy, Debug)]
pub struct HoneypotConfig {
    pub channel_names: &'static [&'static str],
    pub delete_message_days: u8,
    pub exempt_role_ids: &'static [u64],
}

#[derive(Clone, Copy, Debug)]
pub struct ThreadStarterConfig {
    /// Forums whose new posts get the support and priority-support message.
    pub forum_ids: &'static [serenity::ChannelId],
    pub support_title: &'static str,
    pub support_description: &'static str,
    pub docs_url: &'static str,
    /// One line under the support text that points to paid priority support.
    pub priority_note: &'static str,
    pub pricing_url: &'static str,
    pub priority_support_url: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub enum ReplyTrigger {
    /// The message, lowercased and reduced to ASCII letters, digits, and `_`,
    /// contains this text.
    NormalizedContains(&'static str),
    /// One word of the message, split on everything except ASCII letters and
    /// digits, equals this text, ignoring case. Unlike `NormalizedContains`,
    /// `tlauncher` does not match `ATLauncher`.
    Word(&'static str),
    /// The message starts with this server command, case-insensitively, and
    /// has exactly one argument. People sometimes type server commands in
    /// Discord by mistake.
    ServerCommand(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct MessageReply {
    pub trigger: ReplyTrigger,
    pub title: &'static str,
    pub description: &'static str,
    pub thumbnail_url: Option<&'static str>,
}

#[derive(Clone, Copy, Debug)]
pub struct BotDefinition {
    pub id: &'static str,
    /// Servers where the bot works. Anyone can invite a public bot, so the bot
    /// ignores messages, threads, and commands from every other server.
    pub guild_ids: &'static [serenity::GuildId],
    pub name: &'static str,
    pub token_env: &'static str,
    pub application_id: u64,
    pub accent_color: u32,
    pub logs_dir: &'static str,
    pub presence: &'static str,
    // Each optional feature is off when its config is `None`.
    pub autoupload: Option<AutouploadConfig>,
    pub chatbot: ChatbotConfig,
    pub checks: ChecksConfig,
    pub commands: CommandsConfig,
    pub no_ping: Option<NoPingConfig>,
    pub honeypot: Option<HoneypotConfig>,
    pub thread_starter: Option<ThreadStarterConfig>,
    /// Canned replies to common mistakes in messages.
    pub message_replies: &'static [MessageReply],
}

// Discord limits that static bot copy must respect.
const MAX_COMMAND_NAME_CHARS: usize = 32;
const MAX_COMMAND_DESCRIPTION_CHARS: usize = 100;
const MAX_EMBED_TITLE_CHARS: usize = 256;
const MAX_EMBED_DESCRIPTION_CHARS: usize = 4_096;
const MAX_EMBED_FIELDS: usize = 25;
const MAX_EMBED_FIELD_NAME_CHARS: usize = 256;
const MAX_EMBED_FIELD_VALUE_CHARS: usize = 1_024;
/// Discord also caps the combined text of an embed's title, description, and fields.
const MAX_EMBED_TOTAL_CHARS: usize = 6_000;
const MAX_EMBED_FOOTER_CHARS: usize = 2_048;
const MAX_SELECT_OPTIONS: usize = 25;
const MAX_MESSAGE_CHARS: usize = 2_000;
/// Chatbot replies start with `<@user_id> `, and a user ID has up to 20 digits.
const MAX_REPLY_MENTION_CHARS: usize = 24;
const MAX_BAN_MESSAGE_DAYS: u8 = 7;
const RESERVED_COMMAND_NAMES: &[&str] = &["help", "latest", "resolved"];

/// Channels where no bot sends anything. Threads inside them are muted too.
const MUTED_CHANNEL_IDS: &[serenity::ChannelId] =
    &[serenity::ChannelId::new(1_074_289_338_927_550_544)];

/// Whether bots must stay silent in a channel, or in a thread whose parent is
/// `parent_id`.
pub fn is_muted_channel(
    channel_id: serenity::ChannelId,
    parent_id: Option<serenity::ChannelId>,
) -> bool {
    MUTED_CHANNEL_IDS.contains(&channel_id)
        || parent_id.is_some_and(|parent_id| MUTED_CHANNEL_IDS.contains(&parent_id))
}

impl BotDefinition {
    /// Whether the bot may act in this server. Direct messages have no server.
    pub fn allows_guild(&self, guild_id: Option<serenity::GuildId>) -> bool {
        guild_id.is_none_or(|guild_id| self.guild_ids.contains(&guild_id))
    }

    /// Checks the static definition against Discord's limits, so a bad edit
    /// fails at startup instead of at command registration or the first reply.
    pub fn validate(&self) -> Result<()> {
        ensure!(self.application_id != 0, "application_id must not be 0");
        ensure!(
            !self.guild_ids.is_empty(),
            "guild_ids must list at least one server"
        );
        ensure!(
            !self.chatbot.ai.system_prompt.trim().is_empty(),
            "the AI system prompt must not be empty"
        );
        ensure!(
            self.commands.resolved.tag_id != 0,
            "the resolved tag ID must not be 0"
        );
        if let Some(honeypot) = self.honeypot {
            ensure!(
                honeypot.delete_message_days <= MAX_BAN_MESSAGE_DAYS,
                "honeypot cleanup exceeds Discord's seven-day limit"
            );
        }

        self.validate_commands()?;
        self.validate_copy()?;
        self.validate_reply_triggers()?;
        self.validate_chatbot_replies()?;
        self.validate_docs_page_prefix()?;
        for entry in self.chatbot.ai.allowed_links {
            ensure!(
                !entry.contains("://") && reqwest::Url::parse(&format!("https://{entry}")).is_ok(),
                "allowed link `{entry}` must be a host or host/path without a scheme"
            );
        }
        self.validate_paste_checks()
    }

    fn validate_commands(&self) -> Result<()> {
        let mut names = HashSet::new();
        for command in self.commands.responses {
            ensure!(
                names.insert(command.name),
                "the `{}` command is defined more than once",
                command.name
            );
            ensure!(
                !RESERVED_COMMAND_NAMES.contains(&command.name),
                "`{}` is a reserved command name",
                command.name
            );
            ensure!(
                is_valid_command_name(command.name),
                "command name `{}` must be 1 to {MAX_COMMAND_NAME_CHARS} lowercase letters, numbers, `-`, `_`, or `'`",
                command.name
            );
            ensure!(
                !command.description.is_empty(),
                "the `{}` command description must not be empty",
                command.name
            );
            check_length(
                "command description",
                command.description,
                MAX_COMMAND_DESCRIPTION_CHARS,
            )?;
            check_length("command title", command.title, MAX_EMBED_TITLE_CHARS)?;
            check_length("command body", command.body, MAX_EMBED_DESCRIPTION_CHARS)?;
            ensure!(
                command.fields.len() <= MAX_EMBED_FIELDS,
                "the `{}` command embed has too many fields",
                command.name
            );
            let mut embed_length =
                char_count(command.title).saturating_add(char_count(command.body));
            for field in command.fields {
                check_length("field name", field.name, MAX_EMBED_FIELD_NAME_CHARS)?;
                check_length("field value", field.value, MAX_EMBED_FIELD_VALUE_CHARS)?;
                embed_length = embed_length
                    .saturating_add(char_count(field.name))
                    .saturating_add(char_count(field.value));
            }
            ensure!(
                embed_length <= MAX_EMBED_TOTAL_CHARS,
                "the `{}` command embed has {embed_length} characters and exceeds Discord's limit of {MAX_EMBED_TOTAL_CHARS}",
                command.name
            );
        }
        let mut help_length = char_count(self.commands.help.embed_title)
            .saturating_add(char_count(self.commands.help.embed_description));
        for group in self.commands.help.groups {
            let commands = self
                .commands
                .responses
                .iter()
                .filter(|command| command.group == *group)
                .collect::<Vec<_>>();
            ensure!(
                !commands.is_empty(),
                "the /help group `{group}` has no commands"
            );
            // Each line is "</name:id> description", and a command ID has up to 20 digits.
            let length = commands
                .iter()
                .map(|command| {
                    command
                        .name
                        .len()
                        .saturating_add(command.description.chars().count())
                        .saturating_add(27)
                })
                .sum::<usize>();
            ensure!(
                length <= MAX_EMBED_FIELD_VALUE_CHARS,
                "the /help group `{group}` is too long for one embed field"
            );
            help_length = help_length
                .saturating_add(char_count(group))
                .saturating_add(length);
        }
        ensure!(
            help_length <= MAX_EMBED_TOTAL_CHARS,
            "the /help embed has up to {help_length} characters and exceeds Discord's limit of {MAX_EMBED_TOTAL_CHARS}"
        );
        for command in self.commands.responses {
            ensure!(
                self.commands.help.groups.contains(&command.group),
                "the `{}` command uses the unknown /help group `{}`",
                command.name,
                command.group
            );
        }
        // Send Help lists every command as a select option.
        ensure!(
            self.commands.responses.len() <= MAX_EMBED_FIELDS.min(MAX_SELECT_OPTIONS),
            "too many response commands for the help embed and menu"
        );
        Ok(())
    }

    fn validate_copy(&self) -> Result<()> {
        let help = self.commands.help;
        check_length(
            "/help command description",
            help.description,
            MAX_COMMAND_DESCRIPTION_CHARS,
        )?;
        check_length("help title", help.embed_title, MAX_EMBED_TITLE_CHARS)?;
        check_length(
            "help description",
            help.embed_description,
            MAX_EMBED_DESCRIPTION_CHARS,
        )?;
        for group in help.groups {
            check_length("/help group name", group, MAX_EMBED_FIELD_NAME_CHARS)?;
        }
        if let Some(latest) = self.commands.latest {
            check_length(
                "/latest command description",
                latest.description,
                MAX_COMMAND_DESCRIPTION_CHARS,
            )?;
            check_length("latest title", latest.title, MAX_EMBED_TITLE_CHARS)?;
        }
        check_length(
            "/resolved command description",
            self.commands.resolved.description,
            MAX_COMMAND_DESCRIPTION_CHARS,
        )?;
        check_length(
            "support redirect title",
            self.commands.support_context.title,
            MAX_EMBED_TITLE_CHARS,
        )?;
        check_length(
            "support redirect description",
            self.commands.support_context.description,
            MAX_EMBED_DESCRIPTION_CHARS,
        )?;
        if let Some(starter) = self.thread_starter {
            check_length(
                "support title",
                starter.support_title,
                MAX_EMBED_TITLE_CHARS,
            )?;
            check_length(
                "support description",
                starter.support_description,
                MAX_EMBED_DESCRIPTION_CHARS,
            )?;
            check_length(
                "support description and priority note",
                &format!(
                    "{}\n\n{}",
                    starter.support_description, starter.priority_note
                ),
                MAX_EMBED_DESCRIPTION_CHARS,
            )?;
        }
        let mut needles = HashSet::new();
        for check in self.checks.text_checks {
            ensure!(
                !check.needle.trim().is_empty(),
                "a text check needs a nonblank pattern"
            );
            ensure!(
                needles.insert(check.needle),
                "duplicate text check pattern `{}`",
                check.needle
            );
            check_length("text check title", check.title, MAX_EMBED_TITLE_CHARS)?;
            check_length(
                "text check content",
                check.content,
                MAX_EMBED_DESCRIPTION_CHARS,
            )?;
            ensure!(
                check.fields().count() <= MAX_EMBED_FIELDS,
                "the `{}` text check has too many tips",
                check.needle
            );
            for (name, value) in check.fields() {
                check_length(&name, &value, MAX_EMBED_FIELD_VALUE_CHARS)?;
            }
            ensure!(
                check.embed_length() <= MAX_EMBED_TOTAL_CHARS,
                "the `{}` text check exceeds Discord's limit of {MAX_EMBED_TOTAL_CHARS} characters",
                check.needle
            );
        }
        for reply in self.message_replies {
            check_length("reply title", reply.title, MAX_EMBED_TITLE_CHARS)?;
            check_length(
                "reply description",
                reply.description,
                MAX_EMBED_DESCRIPTION_CHARS,
            )?;
        }
        Ok(())
    }

    fn validate_reply_triggers(&self) -> Result<()> {
        for reply in self.message_replies {
            match reply.trigger {
                // Messages are normalized before matching, so other text never matches,
                // and an empty needle matches every message.
                ReplyTrigger::NormalizedContains(needle) => ensure!(
                    !needle.is_empty()
                        && needle.chars().all(|character| {
                            character.is_ascii_lowercase()
                                || character.is_ascii_digit()
                                || character == '_'
                        }),
                    "reply trigger `{needle}` must be lowercase ASCII letters, digits, or `_`"
                ),
                // Matching splits the message on everything else, so other text never matches.
                ReplyTrigger::Word(word) => ensure!(
                    !word.is_empty()
                        && word
                            .chars()
                            .all(|character| character.is_ascii_alphanumeric()),
                    "word trigger `{word}` must be ASCII letters or digits"
                ),
                // Matching splits the message on spaces, so the command is one word.
                ReplyTrigger::ServerCommand(command) => ensure!(
                    !command.is_empty() && !command.contains(' '),
                    "server command trigger `{command}` must be one word"
                ),
            }
        }
        Ok(())
    }

    fn validate_chatbot_replies(&self) -> Result<()> {
        let max_reply_chars = MAX_MESSAGE_CHARS - MAX_REPLY_MENTION_CHARS;
        let chatbot = self.chatbot;
        ensure!(
            chatbot.max_response_length <= max_reply_chars,
            "chatbot max_response_length is {} and exceeds {max_reply_chars}, which leaves room for the reply mention",
            chatbot.max_response_length
        );
        check_length(
            "generation error message",
            chatbot.generation_error_message,
            max_reply_chars,
        )?;
        check_length(
            "prompt injection error message",
            chatbot.prompt_injection_error_message,
            max_reply_chars,
        )
    }

    fn validate_docs_page_prefix(&self) -> Result<()> {
        let Some(prefix) = self.chatbot.ai.docs_page_prefix else {
            return Ok(());
        };
        let url = reqwest::Url::parse(prefix)
            .with_context(|| format!("invalid documentation page prefix `{prefix}`"))?;
        ensure!(
            url.scheme() == "https" && url.host_str().is_some() && url.path().len() > 1,
            "documentation page prefix `{prefix}` must be an https URL with a path"
        );
        Ok(())
    }

    fn validate_paste_checks(&self) -> Result<()> {
        for check in self.checks.paste_checks {
            let pattern = Regex::new(check.pattern)
                .with_context(|| format!("invalid paste pattern `{}`", check.pattern))?;
            // captures_len counts the whole match as group 0.
            ensure!(
                pattern.captures_len() == 2,
                "paste pattern `{}` must have exactly one capture group",
                check.pattern
            );
            ensure!(
                check.raw_url.contains("{code}"),
                "paste URL `{}` must contain {{code}}",
                check.raw_url
            );
        }
        Ok(())
    }
}

/// Discord accepts 1 to 32 letters, numbers, `-`, `_`, and `'` in a slash
/// command name, and rejects uppercase letters.
fn is_valid_command_name(name: &str) -> bool {
    (1..=MAX_COMMAND_NAME_CHARS).contains(&char_count(name))
        && name.chars().all(|character| {
            (character.is_alphanumeric() || matches!(character, '-' | '_' | '\''))
                && !character.is_uppercase()
        })
}

fn char_count(text: &str) -> usize {
    text.chars().count()
}

fn check_length(what: &str, text: &str, max_chars: usize) -> Result<()> {
    let length = char_count(text);
    ensure!(
        length <= max_chars,
        "{what} has {length} characters and exceeds Discord's limit of {max_chars}: {text:.40}..."
    );
    Ok(())
}

pub const PASTE_CHECKS: &[PasteCheck] = &[
    PasteCheck {
        pattern: r"https?://paste\.helpch\.at/(?:raw/)?(\w+)(?:\.\w+)?",
        raw_url: "https://paste.helpch.at/raw/{code}",
    },
    PasteCheck {
        pattern: r"https?://bytebin\.lucko\.me/(\w+)",
        raw_url: "https://bytebin.lucko.me/{code}",
    },
    PasteCheck {
        pattern: r"https?://pastes\.dev/(\w+)",
        // pastes.dev serves its pastes from its own bytebin instance.
        raw_url: "https://api.pastes.dev/{code}",
    },
    PasteCheck {
        pattern: r"https?://pastebin\.com/(?:raw/)?(\w{2,})(?:\.\w+)?",
        raw_url: "https://pastebin.com/raw/{code}",
    },
    PasteCheck {
        // Gist IDs are hex or, for old gists, decimal. Requiring that shape
        // skips profile links such as gist.github.com/some-user.
        pattern: r"https?://gist\.github\.com/((?:[\w-]+/)?(?:[0-9a-f]{20,}|\d+))\b",
        // Unlike /raw/, the .txt form also works without the owner in the URL.
        raw_url: "https://gist.github.com/{code}.txt",
    },
    PasteCheck {
        pattern: r"https?://mclo\.gs/(\w+)",
        raw_url: "https://api.mclo.gs/1/raw/{code}",
    },
    PasteCheck {
        pattern: r"https?://gitlab\.com/(?:-/)?snippets/(\d+)",
        raw_url: "https://gitlab.com/snippets/{code}/raw",
    },
];
