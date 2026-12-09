//! Comandos del chat («/ban», «/slow»…). Twitch los retiró del IRC en 2023:
//! salvo `/me`, se ejecutan con la API Helix en nombre del emisor.

use crate::i18n::{Locale, Text, locale, tr};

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
        Text::new("<mensaje>", "<message>", "<message>", "<mensagem>", "<сообщение>", "<Nachricht>", "<メッセージ>"),
        Text::new(
            "Envía el mensaje en cursiva y en tu color",
            "Sends the message in italics and in your color",
            "Envoie le message en italique et dans ta couleur",
            "Envia a mensagem em itálico e na sua cor",
            "Отправляет сообщение курсивом и вашим цветом",
            "Sendet die Nachricht kursiv und in deiner Farbe",
            "メッセージを斜体であなたの色で送信します",
        ),
    ),
    cmd(
        "announce",
        Text::new("<mensaje>", "<message>", "<message>", "<mensagem>", "<сообщение>", "<Nachricht>", "<メッセージ>"),
        Text::new(
            "Destaca un anuncio en el chat",
            "Highlights an announcement in the chat",
            "Met une annonce en avant dans le chat",
            "Destaca um anúncio no chat",
            "Выделяет объявление в чате",
            "Hebt eine Ankündigung im Chat hervor",
            "チャットでお知らせを目立たせます",
        ),
    ),
    cmd(
        "ban",
        Text::new(
            "<usuario> [motivo]",
            "<user> [reason]",
            "<utilisateur> [raison]",
            "<usuário> [motivo]",
            "<пользователь> [причина]",
            "<Nutzer> [Grund]",
            "<ユーザー> [理由]",
        ),
        Text::new(
            "Banea a un usuario del chat",
            "Bans a user from the chat",
            "Bannit un utilisateur du chat",
            "Bane um usuário do chat",
            "Блокирует пользователя в чате",
            "Bannt einen Nutzer aus dem Chat",
            "ユーザーをチャットから BAN します",
        ),
    ),
    cmd(
        "unban",
        Text::new("<usuario>", "<user>", "<utilisateur>", "<usuário>", "<пользователь>", "<Nutzer>", "<ユーザー>"),
        Text::new(
            "Quita el baneo a un usuario",
            "Unbans a user",
            "Lève le bannissement d’un utilisateur",
            "Remove o banimento de um usuário",
            "Снимает блокировку с пользователя",
            "Hebt den Bann eines Nutzers auf",
            "ユーザーの BAN を解除します",
        ),
    ),
    cmd(
        "timeout",
        Text::new(
            "<usuario> [segundos] [motivo]",
            "<user> [seconds] [reason]",
            "<utilisateur> [secondes] [raison]",
            "<usuário> [segundos] [motivo]",
            "<пользователь> [секунды] [причина]",
            "<Nutzer> [Sekunden] [Grund]",
            "<ユーザー> [秒] [理由]",
        ),
        Text::new(
            "Expulsa temporalmente (600 s por defecto)",
            "Times a user out (600 s by default)",
            "Exclut temporairement (600 s par défaut)",
            "Suspende um usuário temporariamente (600 s por padrão)",
            "Даёт пользователю тайм-аут (по умолчанию 600 с)",
            "Gibt einem Nutzer einen Timeout (standardmäßig 600 s)",
            "ユーザーをタイムアウトします（既定 600 秒）",
        ),
    ),
    cmd(
        "untimeout",
        Text::new("<usuario>", "<user>", "<utilisateur>", "<usuário>", "<пользователь>", "<Nutzer>", "<ユーザー>"),
        Text::new(
            "Quita la expulsión temporal",
            "Removes a timeout",
            "Lève l’exclusion temporaire",
            "Remove a suspensão temporária",
            "Снимает тайм-аут",
            "Hebt einen Timeout auf",
            "タイムアウトを解除します",
        ),
    ),
    cmd(
        "clear",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Vacía el chat para todos",
            "Clears the chat for everyone",
            "Vide le chat pour tout le monde",
            "Limpa o chat para todos",
            "Очищает чат для всех",
            "Leert den Chat für alle",
            "全員のチャットをクリアします",
        ),
    ),
    cmd(
        "slow",
        Text::new("[segundos]", "[seconds]", "[secondes]", "[segundos]", "[секунды]", "[Sekunden]", "[秒]"),
        Text::new(
            "Modo lento (30 s por defecto)",
            "Slow mode (30 s by default)",
            "Mode lent (30 s par défaut)",
            "Modo lento (30 s por padrão)",
            "Медленный режим (по умолчанию 30 с)",
            "Slow-Modus (standardmäßig 30 s)",
            "低速モード（既定 30 秒）",
        ),
    ),
    cmd(
        "slowoff",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Desactiva el modo lento",
            "Turns off slow mode",
            "Désactive le mode lent",
            "Desativa o modo lento",
            "Выключает медленный режим",
            "Schaltet den Slow-Modus aus",
            "低速モードをオフにします",
        ),
    ),
    cmd(
        "followers",
        Text::new("[minutos]", "[minutes]", "[minutes]", "[minutos]", "[минуты]", "[Minuten]", "[分]"),
        Text::new(
            "Sólo seguidores, con antigüedad mínima opcional",
            "Followers only, with an optional minimum follow time",
            "Followers uniquement, avec une ancienneté minimale facultative",
            "Só seguidores, com tempo mínimo opcional",
            "Только для фолловеров, с необязательным минимальным сроком подписки",
            "Nur Follower, optional mit Mindest-Folgedauer",
            "フォロワー限定（最低フォロー期間は任意）",
        ),
    ),
    cmd(
        "followersoff",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Desactiva el modo sólo seguidores",
            "Turns off followers-only mode",
            "Désactive le mode followers uniquement",
            "Desativa o modo só seguidores",
            "Выключает режим «только фолловеры»",
            "Schaltet den Nur-Follower-Modus aus",
            "フォロワー限定モードをオフにします",
        ),
    ),
    cmd(
        "subscribers",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Sólo suscriptores",
            "Subscribers only",
            "Abonnés uniquement",
            "Só inscritos",
            "Только для подписчиков",
            "Nur Abonnenten",
            "サブスク限定",
        ),
    ),
    cmd(
        "subscribersoff",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Desactiva el modo sólo suscriptores",
            "Turns off subscribers-only mode",
            "Désactive le mode abonnés uniquement",
            "Desativa o modo só inscritos",
            "Выключает режим «только подписчики»",
            "Schaltet den Nur-Abonnenten-Modus aus",
            "サブスク限定モードをオフにします",
        ),
    ),
    cmd(
        "emoteonly",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Sólo emotes",
            "Emotes only",
            "Emotes uniquement",
            "Só emotes",
            "Только эмоуты",
            "Nur Emotes",
            "エモート限定",
        ),
    ),
    cmd(
        "emoteonlyoff",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Desactiva el modo sólo emotes",
            "Turns off emote-only mode",
            "Désactive le mode emotes uniquement",
            "Desativa o modo só emotes",
            "Выключает режим «только эмоуты»",
            "Schaltet den Nur-Emotes-Modus aus",
            "エモート限定モードをオフにします",
        ),
    ),
    cmd(
        "uniquechat",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Impide mensajes repetidos",
            "Blocks repeated messages",
            "Bloque les messages répétés",
            "Bloqueia mensagens repetidas",
            "Запрещает повторяющиеся сообщения",
            "Blockiert wiederholte Nachrichten",
            "重複メッセージをブロックします",
        ),
    ),
    cmd(
        "uniquechatoff",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Permite mensajes repetidos",
            "Allows repeated messages",
            "Autorise les messages répétés",
            "Permite mensagens repetidas",
            "Разрешает повторяющиеся сообщения",
            "Erlaubt wiederholte Nachrichten",
            "重複メッセージを許可します",
        ),
    ),
    cmd(
        "shoutout",
        Text::new("<canal>", "<channel>", "<chaîne>", "<canal>", "<канал>", "<Kanal>", "<チャンネル>"),
        Text::new(
            "Recomienda otro canal",
            "Gives a shoutout to another channel",
            "Recommande une autre chaîne",
            "Recomenda outro canal",
            "Рекомендует другой канал",
            "Gibt einem anderen Kanal ein Shoutout",
            "他のチャンネルをシャウトアウトします",
        ),
    ),
    cmd(
        "raid",
        Text::new("<canal>", "<channel>", "<chaîne>", "<canal>", "<канал>", "<Kanal>", "<チャンネル>"),
        Text::new(
            "Inicia una raid a otro canal",
            "Starts a raid to another channel",
            "Lance un raid vers une autre chaîne",
            "Inicia uma raid para outro canal",
            "Начинает рейд на другой канал",
            "Startet einen Raid auf einen anderen Kanal",
            "他のチャンネルへレイドを開始します",
        ),
    ),
    cmd(
        "unraid",
        Text::new("", "", "", "", "", "", ""),
        Text::new(
            "Cancela la raid en curso",
            "Cancels the current raid",
            "Annule le raid en cours",
            "Cancela a raid em andamento",
            "Отменяет текущий рейд",
            "Bricht den aktuellen Raid ab",
            "現在のレイドをキャンセルします",
        ),
    ),
    cmd(
        "mod",
        Text::new("<usuario>", "<user>", "<utilisateur>", "<usuário>", "<пользователь>", "<Nutzer>", "<ユーザー>"),
        Text::new(
            "Hace moderador a un usuario",
            "Makes a user a moderator",
            "Nomme un utilisateur modérateur",
            "Torna um usuário moderador",
            "Делает пользователя модератором",
            "Macht einen Nutzer zum Moderator",
            "ユーザーをモデレーターにします",
        ),
    ),
    cmd(
        "unmod",
        Text::new("<usuario>", "<user>", "<utilisateur>", "<usuário>", "<пользователь>", "<Nutzer>", "<ユーザー>"),
        Text::new(
            "Quita el rango de moderador",
            "Removes moderator status",
            "Retire le statut de modérateur",
            "Remove o status de moderador",
            "Снимает статус модератора",
            "Entzieht den Moderatorstatus",
            "モデレーター権限を外します",
        ),
    ),
    cmd(
        "vip",
        Text::new("<usuario>", "<user>", "<utilisateur>", "<usuário>", "<пользователь>", "<Nutzer>", "<ユーザー>"),
        Text::new(
            "Hace VIP a un usuario",
            "Makes a user a VIP",
            "Nomme un utilisateur VIP",
            "Torna um usuário VIP",
            "Делает пользователя VIP",
            "Macht einen Nutzer zum VIP",
            "ユーザーを VIP にします",
        ),
    ),
    cmd(
        "unvip",
        Text::new("<usuario>", "<user>", "<utilisateur>", "<usuário>", "<пользователь>", "<Nutzer>", "<ユーザー>"),
        Text::new(
            "Quita el rango de VIP",
            "Removes VIP status",
            "Retire le statut VIP",
            "Remove o status de VIP",
            "Снимает статус VIP",
            "Entzieht den VIP-Status",
            "VIP を外します",
        ),
    ),
    cmd(
        "marker",
        Text::new(
            "[descripción]",
            "[description]",
            "[description]",
            "[descrição]",
            "[описание]",
            "[Beschreibung]",
            "[説明]",
        ),
        Text::new(
            "Marca este momento del directo",
            "Marks this moment of the stream",
            "Marque ce moment du live",
            "Marca este momento da live",
            "Отмечает этот момент трансляции",
            "Markiert diesen Moment des Streams",
            "配信のこの瞬間にマーカーを付けます",
        ),
    ),
    cmd(
        "commercial",
        Text::new("[30-180]", "[30-180]", "[30-180]", "[30-180]", "[30-180]", "[30-180]", "[30-180]"),
        Text::new(
            "Lanza una pausa publicitaria (30 s por defecto)",
            "Runs a commercial break (30 s by default)",
            "Lance une pause publicitaire (30 s par défaut)",
            "Inicia um intervalo comercial (30 s por padrão)",
            "Запускает рекламную паузу (по умолчанию 30 с)",
            "Startet eine Werbepause (standardmäßig 30 s)",
            "CM を流します（既定 30 秒）",
        ),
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
        Err(trf!(
            "Uso: {usage}",
            "Usage: {usage}",
            "Utilisation : {usage}",
            "Uso: {usage}",
            "Использование: {usage}",
            "Verwendung: {usage}",
            "使い方: {usage}",
        ))
    } else {
        Ok(user)
    }
}

fn number(arg: Option<&str>, default: u32, range: std::ops::RangeInclusive<u32>, what: &str) -> Result<u32, String> {
    let Some(arg) = arg else { return Ok(default) };
    match arg.parse::<u32>() {
        Ok(n) if range.contains(&n) => Ok(n),
        _ => Err(trf!(
            "{what}: entre {} y {}",
            "{what}: between {} and {}",
            "{what} : entre {} et {}",
            "{what}: entre {} e {}",
            "{what}: от {} до {}",
            "{what}: zwischen {} und {}",
            "{what}: {}〜{}",
            range.start(),
            range.end(),
        )),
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
            return Err(tr(
                "Uso: /me <mensaje>",
                "Usage: /me <message>",
                "Utilisation : /me <message>",
                "Uso: /me <mensagem>",
                "Использование: /me <сообщение>",
                "Verwendung: /me <Nachricht>",
                "使い方: /me <メッセージ>",
            )
            .into());
        }
        "announce" if !args.is_empty() => Command::Announce(args.to_string()),
        "announce" => {
            return Err(tr(
                "Uso: /announce <mensaje>",
                "Usage: /announce <message>",
                "Utilisation : /announce <message>",
                "Uso: /announce <mensagem>",
                "Использование: /announce <сообщение>",
                "Verwendung: /announce <Nachricht>",
                "使い方: /announce <メッセージ>",
            )
            .into());
        }
        "ban" => Command::Ban {
            user: user_arg(
                words.next(),
                tr(
                    "/ban <usuario> [motivo]",
                    "/ban <user> [reason]",
                    "/ban <utilisateur> [raison]",
                    "/ban <usuário> [motivo]",
                    "/ban <пользователь> [причина]",
                    "/ban <Nutzer> [Grund]",
                    "/ban <ユーザー> [理由]",
                ),
            )?,
            reason: tail_after(1),
        },
        "unban" => Command::Unban(user_arg(
            words.next(),
            tr(
                "/unban <usuario>",
                "/unban <user>",
                "/unban <utilisateur>",
                "/unban <usuário>",
                "/unban <пользователь>",
                "/unban <Nutzer>",
                "/unban <ユーザー>",
            ),
        )?),
        "timeout" => {
            let user = user_arg(
                words.next(),
                tr(
                    "/timeout <usuario> [segundos] [motivo]",
                    "/timeout <user> [seconds] [reason]",
                    "/timeout <utilisateur> [secondes] [raison]",
                    "/timeout <usuário> [segundos] [motivo]",
                    "/timeout <пользователь> [секунды] [причина]",
                    "/timeout <Nutzer> [Sekunden] [Grund]",
                    "/timeout <ユーザー> [秒] [理由]",
                ),
            )?;
            let second = words.next();
            match second.map(|s| s.parse::<u32>()) {
                Some(Ok(_)) => Command::Timeout {
                    user,
                    seconds: number(
                        second,
                        600,
                        1..=1_209_600,
                        tr("Segundos", "Seconds", "Secondes", "Segundos", "Секунды", "Sekunden", "秒"),
                    )?,
                    reason: tail_after(2),
                },
                _ => Command::Timeout { user, seconds: 600, reason: tail_after(1) },
            }
        }
        "untimeout" => Command::Unban(user_arg(
            words.next(),
            tr(
                "/untimeout <usuario>",
                "/untimeout <user>",
                "/untimeout <utilisateur>",
                "/untimeout <usuário>",
                "/untimeout <пользователь>",
                "/untimeout <Nutzer>",
                "/untimeout <ユーザー>",
            ),
        )?),
        "clear" => Command::Clear,
        "slow" => Command::Slow(Some(number(
            words.next(),
            30,
            3..=120,
            tr("Segundos", "Seconds", "Secondes", "Segundos", "Секунды", "Sekunden", "秒"),
        )?)),
        "slowoff" => Command::Slow(None),
        "followers" => Command::Followers(Some(number(
            words.next(),
            0,
            0..=129_600,
            tr("Minutos", "Minutes", "Minutes", "Minutos", "Минуты", "Minuten", "分"),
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
            tr(
                "/shoutout <canal>",
                "/shoutout <channel>",
                "/shoutout <chaîne>",
                "/shoutout <canal>",
                "/shoutout <канал>",
                "/shoutout <Kanal>",
                "/shoutout <チャンネル>",
            ),
        )?),
        "raid" => Command::Raid(user_arg(
            words.next(),
            tr(
                "/raid <canal>",
                "/raid <channel>",
                "/raid <chaîne>",
                "/raid <canal>",
                "/raid <канал>",
                "/raid <Kanal>",
                "/raid <チャンネル>",
            ),
        )?),
        "unraid" => Command::Unraid,
        "mod" => Command::Mod(
            user_arg(
                words.next(),
                tr(
                    "/mod <usuario>",
                    "/mod <user>",
                    "/mod <utilisateur>",
                    "/mod <usuário>",
                    "/mod <пользователь>",
                    "/mod <Nutzer>",
                    "/mod <ユーザー>",
                ),
            )?,
            true,
        ),
        "unmod" => Command::Mod(
            user_arg(
                words.next(),
                tr(
                    "/unmod <usuario>",
                    "/unmod <user>",
                    "/unmod <utilisateur>",
                    "/unmod <usuário>",
                    "/unmod <пользователь>",
                    "/unmod <Nutzer>",
                    "/unmod <ユーザー>",
                ),
            )?,
            false,
        ),
        "vip" => Command::Vip(
            user_arg(
                words.next(),
                tr(
                    "/vip <usuario>",
                    "/vip <user>",
                    "/vip <utilisateur>",
                    "/vip <usuário>",
                    "/vip <пользователь>",
                    "/vip <Nutzer>",
                    "/vip <ユーザー>",
                ),
            )?,
            true,
        ),
        "unvip" => Command::Vip(
            user_arg(
                words.next(),
                tr(
                    "/unvip <usuario>",
                    "/unvip <user>",
                    "/unvip <utilisateur>",
                    "/unvip <usuário>",
                    "/unvip <пользователь>",
                    "/unvip <Nutzer>",
                    "/unvip <ユーザー>",
                ),
            )?,
            false,
        ),
        "marker" => Command::Marker(args.chars().take(140).collect()),
        "commercial" => Command::Commercial(number(
            words.next(),
            30,
            30..=180,
            tr("Duración", "Duration", "Durée", "Duração", "Длительность", "Dauer", "長さ"),
        )?),
        other => {
            return Err(trf!(
                "Comando desconocido: /{other}",
                "Unknown command: /{other}",
                "Commande inconnue : /{other}",
                "Comando desconhecido: /{other}",
                "Неизвестная команда: /{other}",
                "Unbekannter Befehl: /{other}",
                "不明なコマンド: /{other}",
            ));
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
