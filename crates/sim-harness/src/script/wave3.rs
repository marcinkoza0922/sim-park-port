//! The wave 3 statements: the session clock, screens, disasters, Rizzo, mail, the PDA's
//! commands. Parsing, and the canonical text the command log writes for each command.

use park_sim::{Command, DisasterKind, MailAction, MailId, Screen, ViewRect};

use super::{Op, TypeRef, climate, climate_name, number, on_off, type_ref};

pub fn screen_name(s: Screen) -> &'static str {
    match s {
        Screen::ParkView => "park",
        Screen::Map => "map",
        Screen::Pda => "pda",
        Screen::Other => "other",
    }
}

pub fn disaster_name(k: DisasterKind) -> &'static str {
    match k {
        DisasterKind::Fire => "fire",
        DisasterKind::Kudzu => "kudzu",
        DisasterKind::GarbageDump => "dump",
        DisasterKind::Aliens => "aliens",
    }
}

pub fn mail_action_name(a: MailAction) -> &'static str {
    match a {
        MailAction::Leave => "leave",
        MailAction::Back => "back",
        MailAction::Delete => "delete",
        MailAction::Yes => "yes",
        MailAction::No => "no",
    }
}

fn find<T: Copy>(
    all: &[T],
    name: impl Fn(T) -> &'static str,
    word: &str,
    what: &str,
) -> Result<T, String> {
    all.iter().copied().find(|&v| name(v) == word).ok_or_else(|| format!("unknown {what} {word:?}"))
}

fn on_off_name(b: bool) -> &'static str {
    if b { "on" } else { "off" }
}

/// Parses a wave 3 statement; `None` if `w[0]` isn't one.
pub fn op(w: &[&str]) -> Option<Result<Op, String>> {
    let arg = |i: usize| w.get(i).copied().unwrap_or("");
    let args = w.len().saturating_sub(1);
    let arity = |n: usize| {
        if args == n {
            Ok(())
        } else {
            Err(format!("{} takes {n} arguments, found {args}", arg(0)))
        }
    };
    let parsed = match arg(0) {
        "elapse" => arity(1).and_then(|()| number(arg(1)).map(Op::Elapse)),
        "touch" => arity(0).map(|()| Op::Touch),
        "screen" => arity(1)
            .and_then(|()| find(&Screen::ALL, screen_name, arg(1), "screen").map(Op::Screen)),
        "view" => arity(4).and_then(|()| {
            Ok(Op::View(ViewRect {
                origin: (number(arg(1))?, number(arg(2))?),
                width: number(arg(3))?,
                height: number(arg(4))?,
            }))
        }),
        "disaster" => arity(1).and_then(|()| {
            find(&DisasterKind::ALL, disaster_name, arg(1), "disaster").map(Op::Disaster)
        }),
        "no-disasters" => arity(1).and_then(|()| on_off(arg(1)).map(Op::NoDisasters)),
        "rizzo" => arity(1).and_then(|()| on_off(arg(1)).map(Op::Rizzo)),
        "peek-ended" => arity(1).and_then(|()| match arg(1) {
            "clicked" => Ok(Op::PeekEnded(true)),
            "ignored" => Ok(Op::PeekEnded(false)),
            other => Err(format!("expected clicked or ignored, found {other:?}")),
        }),
        "rizzo-done" => arity(0).map(|()| Op::RizzoDone),
        "mail" => arity(2).and_then(|()| {
            let action = find(&MailAction::ALL, mail_action_name, arg(2), "mail action")?;
            Ok(Op::Mail { id: number(arg(1))?, action })
        }),
        "identify" => arity(1).map(|()| Op::Identify(type_ref(arg(1)))),
        "climate" => arity(1).and_then(|()| climate(arg(1)).map(Op::Climate)),
        "graph-slots" => {
            if args > 5 {
                Err(format!("graph-slots takes up to 5 types, found {args}"))
            } else {
                let slot = |s: &&str| (*s != "-").then(|| type_ref(s));
                Ok(Op::GraphSlots(w.iter().skip(1).map(slot).collect()))
            }
        }
        _ => return None,
    };
    Some(parsed)
}

/// The command a wave 3 statement sends, with its types already resolved by `resolve`.
pub fn command(
    op: &Op,
    mut resolve: impl FnMut(&TypeRef) -> Result<park_sim::ObjectType, String>,
) -> Option<Result<Command, String>> {
    let command = match op {
        Op::Elapse(ms) => Command::Elapsed { ms: *ms },
        Op::Touch => Command::Touch,
        Op::Screen(s) => Command::SetScreen(*s),
        Op::View(rect) => Command::SetViewRect(*rect),
        Op::Disaster(k) => Command::StartDisaster(*k),
        Op::NoDisasters(b) => Command::SetNoDisasters(*b),
        Op::Rizzo(b) => Command::SetRizzo(*b),
        Op::PeekEnded(clicked) => Command::RizzoPeekEnded { clicked: *clicked },
        Op::RizzoDone => Command::RizzoDone,
        Op::Mail { id, action } => Command::Mail { id: MailId(*id), action: *action },
        Op::Identify(t) => match resolve(t) {
            Ok(t) => Command::Identify(t),
            Err(e) => return Some(Err(e)),
        },
        Op::Climate(c) => Command::SetClimate(*c),
        Op::GraphSlots(slots) => {
            let mut out = [None; 5];
            for (o, s) in out.iter_mut().zip(slots) {
                *o = match s.as_ref().map(&mut resolve).transpose() {
                    Ok(t) => t,
                    Err(e) => return Some(Err(e)),
                };
            }
            Command::SetGraphSlots(out)
        }
        _ => return None,
    };
    Some(Ok(command))
}

/// The canonical script form of a wave 3 command; `None` for the others.
pub fn command_line(command: &Command) -> Option<String> {
    Some(match command {
        Command::Elapsed { ms } => format!("elapse {ms}"),
        Command::Touch => "touch".into(),
        Command::SetScreen(s) => format!("screen {}", screen_name(*s)),
        Command::SetViewRect(r) => {
            format!("view {} {} {} {}", r.origin.0, r.origin.1, r.width, r.height)
        }
        Command::StartDisaster(k) => format!("disaster {}", disaster_name(*k)),
        Command::SetNoDisasters(b) => format!("no-disasters {}", on_off_name(*b)),
        Command::SetRizzo(b) => format!("rizzo {}", on_off_name(*b)),
        Command::RizzoPeekEnded { clicked } => {
            format!("peek-ended {}", if *clicked { "clicked" } else { "ignored" })
        }
        Command::RizzoDone => "rizzo-done".into(),
        Command::Mail { id, action } => format!("mail {} {}", id.0, mail_action_name(*action)),
        Command::Identify(t) => format!("identify {}", t.0),
        Command::SetClimate(c) => format!("climate {}", climate_name(*c)),
        Command::SetGraphSlots(slots) => {
            let words: Vec<String> = slots
                .iter()
                .map(|s| s.map_or_else(|| "-".to_owned(), |t| t.0.to_string()))
                .collect();
            format!("graph-slots {}", words.join(" "))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use park_sim::ObjectType;

    use super::super::parse;
    use super::*;

    #[test]
    fn statements_round_trip_through_the_log_form() {
        let script = "elapse 180000\ntouch\nscreen pda\nview 40 -2 640 480\ndisaster dump\n\
                      no-disasters on\nrizzo off\npeek-ended ignored\nrizzo-done\nmail 7 yes\n\
                      identify 111\nclimate semi-arid\ngraph-slots 3 - 111\n";
        let statements = parse(script).unwrap();
        let resolve = |t: &TypeRef| match t {
            TypeRef::Number(n) => Ok(ObjectType(*n)),
            TypeRef::Name(n) => Err(n.clone()),
        };
        let lines: Vec<String> = statements
            .iter()
            .map(|s| command_line(&command(&s.op, resolve).unwrap().unwrap()).unwrap())
            .collect();
        let mut expected: Vec<&str> = script.lines().collect();
        expected[12] = "graph-slots 3 - 111 - -";
        assert_eq!(lines, expected);
        for bad in ["screen moon", "disaster flood", "mail 1 maybe", "peek-ended yes", "elapse"] {
            parse(bad).unwrap_err();
        }
        parse("graph-slots 1 2 3 4 5 6").unwrap_err();
    }
}
