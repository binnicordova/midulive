//! Comandos del chat («/ban», «/slow»…). Twitch los retiró del IRC en 2023:
//! salvo `/me`, se ejecutan con la API Helix en nombre del emisor.

use crate::i18n::{Locale, Text, locale};

pub struct CommandInfo {
    pub name: &'static str,
    pub args: &'static str,
    pub help: &'static str,
}

/// Un comando con sus argumentos y su ayuda en cada idioma.
struct Entry {
    name: &'static str,
    args: Text,
    help: Text,
}

const fn cmd(name: &'static str, args: Text, help: Text) -> Entry {
    Entry { name, args, help }
}

const ENTRIES: &[Entry] = &[
    cmd(
        "me",
        tr_text!("twitch.commands.message_arg"),
        tr_text!("twitch.commands.sends_the_message_in_italics"),
    ),
    cmd(
        "announce",
        tr_text!("twitch.commands.message_arg"),
        tr_text!("twitch.commands.highlights_an_announcement_in_the"),
    ),
    cmd(
        "ban",
        tr_text!("twitch.commands.user_reason_arg"),
        tr_text!("twitch.commands.bans_a_user_from_the"),
    ),
    cmd(
        "unban",
        tr_text!("twitch.commands.user_arg"),
        tr_text!("twitch.commands.unbans_a_user"),
    ),
    cmd(
        "timeout",
        tr_text!("twitch.commands.user_seconds_reason_arg"),
        tr_text!("twitch.commands.times_a_user_out_600"),
    ),
    cmd(
        "untimeout",
        tr_text!("twitch.commands.user_arg"),
        tr_text!("twitch.commands.removes_a_timeout"),
    ),
    cmd(
        "clear",
        Text::same(""),
        tr_text!("twitch.commands.clears_the_chat_for_everyone"),
    ),
    cmd(
        "slow",
        tr_text!("twitch.commands.seconds_arg"),
        tr_text!("twitch.commands.slow_mode_30_s_by"),
    ),
    cmd(
        "slowoff",
        Text::same(""),
        tr_text!("twitch.commands.turns_off_slow_mode"),
    ),
    cmd(
        "followers",
        tr_text!("twitch.commands.minutes_arg"),
        tr_text!("twitch.commands.followers_only_with_an_optional"),
    ),
    cmd(
        "followersoff",
        Text::same(""),
        tr_text!("twitch.commands.turns_off_followers_only_mode"),
    ),
    cmd(
        "subscribers",
        Text::same(""),
        tr_text!("common.subscribers_only"),
    ),
    cmd(
        "subscribersoff",
        Text::same(""),
        tr_text!("twitch.commands.turns_off_subscribers_only_mode"),
    ),
    cmd(
        "emoteonly",
        Text::same(""),
        tr_text!("common.emotes_only"),
    ),
    cmd(
        "emoteonlyoff",
        Text::same(""),
        tr_text!("twitch.commands.turns_off_emote_only_mode"),
    ),
    cmd(
        "uniquechat",
        Text::same(""),
        tr_text!("twitch.commands.blocks_repeated_messages"),
    ),
    cmd(
        "uniquechatoff",
        Text::same(""),
        tr_text!("twitch.commands.allows_repeated_messages"),
    ),
    cmd(
        "shoutout",
        tr_text!("twitch.commands.channel_arg"),
        tr_text!("twitch.commands.gives_a_shoutout_to_another"),
    ),
    cmd(
        "raid",
        tr_text!("twitch.commands.channel_arg"),
        tr_text!("twitch.commands.starts_a_raid_to_another"),
    ),
    cmd(
        "unraid",
        Text::same(""),
        tr_text!("twitch.commands.cancels_the_current_raid"),
    ),
    cmd(
        "mod",
        tr_text!("twitch.commands.user_arg"),
        tr_text!("twitch.commands.makes_a_user_a_moderator"),
    ),
    cmd(
        "unmod",
        tr_text!("twitch.commands.user_arg"),
        tr_text!("twitch.commands.removes_moderator_status"),
    ),
    cmd(
        "vip",
        tr_text!("twitch.commands.user_arg"),
        tr_text!("twitch.commands.makes_a_user_a_vip"),
    ),
    cmd(
        "unvip",
        tr_text!("twitch.commands.user_arg"),
        tr_text!("twitch.commands.removes_vip_status"),
    ),
    cmd(
        "marker",
        tr_text!("twitch.commands.description_arg"),
        tr_text!("twitch.commands.marks_this_moment_of_the"),
    ),
    cmd(
        "commercial",
        Text::same("[30-180]"),
        tr_text!("twitch.commands.runs_a_commercial_break_30"),
    ),
];

const COUNT: usize = ENTRIES.len();

/// La tabla de comandos en un idioma (se arma al compilar).
const fn table(locale: Locale) -> [CommandInfo; COUNT] {
    const EMPTY: CommandInfo = CommandInfo { name: "", args: "", help: "" };
    let mut out = [EMPTY; COUNT];
    let mut i = 0;
    while i < COUNT {
        let e = &ENTRIES[i];
        out[i] = CommandInfo { name: e.name, args: e.args.get(locale), help: e.help.get(locale) };
        i += 1;
    }
    out
}

/// Una tabla por idioma, en el orden de `Locale::ALL`.
static TABLES: [[CommandInfo; COUNT]; Locale::ALL.len()] = [
    table(Locale::ALL[0]),
    table(Locale::ALL[1]),
    table(Locale::ALL[2]),
    table(Locale::ALL[3]),
    table(Locale::ALL[4]),
    table(Locale::ALL[5]),
    table(Locale::ALL[6]),
];

/// Los comandos, con sus argumentos y su ayuda en el idioma actual
/// (`COMMANDS.iter()`, `COMMANDS.len()`… como si fuera la tabla).
pub struct Commands;

pub static COMMANDS: Commands = Commands;

impl std::ops::Deref for Commands {
    type Target = [CommandInfo];

    fn deref(&self) -> &[CommandInfo] {
        &TABLES[locale() as usize]
    }
}

/// Comandos que empiezan por lo escrito tras «/», mientras aún no hay argumentos.
pub fn suggestions(text: &str) -> Vec<&'static CommandInfo> {
    let Some(typed) = text.strip_prefix('/') else { return Vec::new() };
    if typed.contains(char::is_whitespace) {
        return Vec::new();
    }
    let typed = typed.to_lowercase();
    COMMANDS.iter().filter(|c| c.name.starts_with(&typed)).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Me(String),
    Announce(String),
    Ban { user: String, reason: String },
    Unban(String),
    Timeout { user: String, seconds: u32, reason: String },
    Clear,
    /// `None` desactiva el modo.
    Slow(Option<u32>),
    Followers(Option<u32>),
    Subscribers(bool),
    EmoteOnly(bool),
    UniqueChat(bool),
    Shoutout(String),
    Raid(String),
    Unraid,
    Mod(String, bool),
    Vip(String, bool),
    Marker(String),
    Commercial(u32),
}

fn user_arg(arg: Option<&str>, usage: &str) -> Result<String, String> {
    let user = arg.unwrap_or_default().trim_start_matches('@').to_lowercase();
    if user.is_empty() {
        Err(tr!("twitch.commands.usage", { usage }))
    } else {
        Ok(user)
    }
}

fn number(arg: Option<&str>, default: u32, range: std::ops::RangeInclusive<u32>, what: &str) -> Result<u32, String> {
    let Some(arg) = arg else { return Ok(default) };
    match arg.parse::<u32>() {
        Ok(n) if range.contains(&n) => Ok(n),
        _ => Err(tr!("twitch.commands.between_and", { what, min: range.start(), max: range.end() })),
    }
}

fn tail_after(args: &str, mut words_to_skip: usize) -> String {
    let mut rest = args.trim_start();
    while words_to_skip > 0 {
        let Some(split) = rest.find(char::is_whitespace) else { return String::new() };
        rest = rest[split..].trim_start();
        words_to_skip -= 1;
    }
    rest.trim_end().to_string()
}

/// `Ok(None)`: no es un comando, se envía como mensaje normal.
pub fn parse(text: &str) -> Result<Option<Command>, String> {
    let Some(rest) = text.trim().strip_prefix('/') else { return Ok(None) };
    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let args = args.trim();
    let mut words = args.split_whitespace();
    let tail_after = |n: usize| tail_after(args, n);
    let command = match name.to_lowercase().as_str() {
        "me" if !args.is_empty() => Command::Me(args.to_string()),
        "me" => {
            return Err(tr!("twitch.commands.usage_me_message").into());
        }
        "announce" if !args.is_empty() => Command::Announce(args.to_string()),
        "announce" => {
            return Err(tr!("twitch.commands.usage_announce_message").into());
        }
        "ban" => Command::Ban {
            user: user_arg(
                words.next(),
                tr!("twitch.commands.ban_user_reason"),
            )?,
            reason: tail_after(1),
        },
        "unban" => Command::Unban(user_arg(
            words.next(),
            tr!("twitch.commands.unban_user"),
        )?),
        "timeout" => {
            let user = user_arg(
                words.next(),
                tr!("twitch.commands.timeout_user_seconds_reason"),
            )?;
            let second = words.next();
            match second.map(|s| s.parse::<u32>()) {
                Some(Ok(_)) => Command::Timeout {
                    user,
                    seconds: number(
                        second,
                        600,
                        1..=1_209_600,
                        tr!("common.seconds"),
                    )?,
                    reason: tail_after(2),
                },
                _ => Command::Timeout { user, seconds: 600, reason: tail_after(1) },
            }
        }
        "untimeout" => Command::Unban(user_arg(
            words.next(),
            tr!("twitch.commands.untimeout_user"),
        )?),
        "clear" => Command::Clear,
        "slow" => Command::Slow(Some(number(
            words.next(),
            30,
            3..=120,
            tr!("common.seconds"),
        )?)),
        "slowoff" => Command::Slow(None),
        "followers" => Command::Followers(Some(number(
            words.next(),
            0,
            0..=129_600,
            tr!("twitch.commands.minutes"),
        )?)),
        "followersoff" => Command::Followers(None),
        "subscribers" => Command::Subscribers(true),
        "subscribersoff" => Command::Subscribers(false),
        "emoteonly" => Command::EmoteOnly(true),
        "emoteonlyoff" => Command::EmoteOnly(false),
        "uniquechat" => Command::UniqueChat(true),
        "uniquechatoff" => Command::UniqueChat(false),
        "shoutout" => Command::Shoutout(user_arg(
            words.next(),
            tr!("twitch.commands.shoutout_channel"),
        )?),
        "raid" => Command::Raid(user_arg(
            words.next(),
            tr!("twitch.commands.raid_channel"),
        )?),
        "unraid" => Command::Unraid,
        "mod" => Command::Mod(
            user_arg(
                words.next(),
                tr!("twitch.commands.mod_user"),
            )?,
            true,
        ),
        "unmod" => Command::Mod(
            user_arg(
                words.next(),
                tr!("twitch.commands.unmod_user"),
            )?,
            false,
        ),
        "vip" => Command::Vip(
            user_arg(
                words.next(),
                tr!("twitch.commands.vip_user"),
            )?,
            true,
        ),
        "unvip" => Command::Vip(
            user_arg(
                words.next(),
                tr!("twitch.commands.unvip_user"),
            )?,
            false,
        ),
        "marker" => Command::Marker(args.chars().take(140).collect()),
        "commercial" => Command::Commercial(number(
            words.next(),
            30,
            30..=180,
            tr!("common.duration"),
        )?),
        other => {
            return Err(tr!("twitch.commands.unknown_command", { other }));
        }
    };
    Ok(Some(command))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_by_prefix() {
        let names: Vec<_> = suggestions("/un").iter().map(|c| c.name).collect();
        assert_eq!(names, ["unban", "untimeout", "uniquechat", "uniquechatoff", "unraid", "unmod", "unvip"]);
        assert_eq!(suggestions("/").len(), COMMANDS.len());
        assert!(suggestions("/ban troll").is_empty());
        assert!(suggestions("hola").is_empty());
    }

    #[test]
    fn parses_commands() {
        assert_eq!(parse("hola").unwrap(), None);
        assert_eq!(parse("/me saluda").unwrap(), Some(Command::Me("saluda".into())));
        assert_eq!(
            parse("/ban @Troll spam de enlaces").unwrap(),
            Some(Command::Ban { user: "troll".into(), reason: "spam de enlaces".into() })
        );
        assert_eq!(
            parse("/timeout troll 60 calma").unwrap(),
            Some(Command::Timeout { user: "troll".into(), seconds: 60, reason: "calma".into() })
        );
        assert_eq!(
            parse("/timeout   troll    60   calma total").unwrap(),
            Some(Command::Timeout { user: "troll".into(), seconds: 60, reason: "calma total".into() })
        );
        assert_eq!(
            parse("/timeout troll calma").unwrap(),
            Some(Command::Timeout { user: "troll".into(), seconds: 600, reason: "calma".into() })
        );
        assert_eq!(parse("/slow").unwrap(), Some(Command::Slow(Some(30))));
        assert_eq!(parse("/slowoff").unwrap(), Some(Command::Slow(None)));
        assert_eq!(parse("/followers 10").unwrap(), Some(Command::Followers(Some(10))));
        assert_eq!(parse("/commercial 90").unwrap(), Some(Command::Commercial(90)));
        assert!(parse("/commercial 500").is_err());
        assert!(parse("/ban").is_err());
        assert!(parse("/noexiste").is_err());
    }
}
