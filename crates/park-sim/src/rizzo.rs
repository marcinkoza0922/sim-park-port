//! Rizzo, the frog ranger (`rizzo.md`, R10): the sim side. The shell (`park-game`'s `rizzo`)
//! plays what this decides.
//!
//! - `Census` stage: the running totals *Z* and *H* ([`rate`]);
//! - `Rate` stage: the Rizzo rating of every source, after the events subsystem's mail ratings
//!   (general mail's Rizzo rating is drawn from its mail rating) ([`rate`]);
//! - `Schedule` and `Pass` stages: the appearance scheduler and the try state machine, peeks
//!   and their retries on the session clock, the terrain hint ([`schedule`]);
//! - building an appearance: the sort, the pick lists with their usage records, every random
//!   draw of the playing made up front ([`appearance`], [`lines`], [`facts`], [`usage`]);
//! - `Command::Microphone`: the spoken report on a plant or animal, a visitor's remark, Kudzu
//!   ([`mic`]); `Command::RizzoPeekEnded` and `Command::RizzoDone` from the shell; RIZME.
//!
//! Decisions and deviations: `docs/design/sim.md`, "Rizzo (3G)".

mod appearance;
mod facts;
mod lines;
mod mic;
mod rate;
mod schedule;
mod usage;

#[cfg(test)]
mod tests;

use crate::LoadError;
use crate::command::{AppearanceSide, Command, Event};
use crate::evaluation::{Evaluation, Stage};
use crate::save::{Reader, Writer};
use crate::state::World;
use crate::subsystem::Subsystem;

use usage::Usage;

/// Who started the appearance the shell is playing: the scheduler (whose end restarts the
/// idle timer) or RIZME (which doesn't, `rizzo.md` §11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Origin {
    Scheduler,
    Rizme,
}

/// Rizzo's session state beyond the core's `RizzoScheduler`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Session {
    /// The Advice source was rated in terrain mode at the last rating (`rizzo.md` §5.2).
    terrain_mode: bool,
    /// A peek was shown at the last pass and the shell may still say it was clicked.
    peek_shown: bool,
    /// The side of the last peek: the appearance's side (`rizzo.md` §2 step 4).
    side: AppearanceSide,
    /// The appearance the shell is playing, until `RizzoDone`.
    playing: Option<Origin>,
    /// RIZME asked for a re-rating; the appearance is built in `Stage::Rerated`.
    rizme: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            terrain_mode: false,
            peek_shown: false,
            side: AppearanceSide::Bottom,
            playing: None,
            rizme: false,
        }
    }
}

/// The Rizzo subsystem, last in the registry. Park state: the line usage records. Session
/// state: [`Session`] (the scheduler itself is the core's).
#[derive(Debug, Clone, Default)]
pub struct Rizzo {
    usage: Usage,
    session: Session,
}

impl Rizzo {
    /// Plays `appearance` (emits it) for `origin`, or ends at once if there is none.
    fn show(&mut self, world: &mut World<'_>, appearance: Option<crate::Appearance>, o: Origin) {
        if let Some(a) = appearance {
            self.session.playing = Some(o);
            world.emit(Event::RizzoAppearance(a));
        }
    }

    /// The shell finished playing an appearance (`rizzo.md` §1): after a scheduled one the
    /// idle timer restarts and the terrain hint is cleared. RIZME's end clears nothing (R13
    /// question 2); its Advice pick in terrain mode may have (`lines::advice`).
    fn done(&mut self, world: &mut World<'_>) {
        if self.session.playing.take() == Some(Origin::Scheduler) {
            let s = &mut world.state.session;
            s.idle_since_ms = s.ms;
            world.clear_terrain_hint();
        }
    }
}

impl Subsystem for Rizzo {
    fn name(&self) -> &'static str {
        "rizzo"
    }

    fn evaluate(&mut self, world: &mut World<'_>, stage: Stage, eval: &mut Evaluation) {
        match stage {
            Stage::Census => rate::census(world, eval),
            Stage::Rate => {
                self.session.terrain_mode = rate::rate(world, eval, &self.usage);
            }
            Stage::Schedule => schedule::schedule(world, eval),
            Stage::Pass => {
                let peeked = schedule::pass(world, eval, &mut self.session.side);
                self.session.peek_shown = peeked;
                if eval.rizzo.try_state == crate::RizzoTry::Appearing {
                    let mode = self.session.terrain_mode;
                    let side = self.session.side;
                    let a = schedule::appear(world, eval, &mut self.usage, mode, side);
                    self.show(world, a, Origin::Scheduler);
                }
            }
            Stage::Rerated => {
                if std::mem::take(&mut self.session.rizme) {
                    let mode = self.session.terrain_mode;
                    let a = appearance::build(
                        world,
                        eval,
                        &mut self.usage,
                        mode,
                        AppearanceSide::Bottom,
                    );
                    self.show(world, a, Origin::Rizme);
                }
            }
            Stage::Mail => {}
        }
    }

    fn command(&mut self, world: &mut World<'_>, command: &Command) -> bool {
        match *command {
            Command::Microphone { target, .. } => {
                if let Some(event) = target.and_then(|id| mic::report(world, id)) {
                    world.emit(event);
                }
                true
            }
            Command::RizzoPeekEnded { clicked } => {
                if std::mem::take(&mut self.session.peek_shown) && clicked {
                    schedule::clicked(&mut world.state.session.evaluation);
                }
                true
            }
            Command::RizzoDone => {
                self.done(world);
                true
            }
            _ => false,
        }
    }

    fn cheat(&mut self, world: &mut World<'_>, word: &str) -> bool {
        if word != "RIZME" {
            return false;
        }
        world.emit(Event::Cheat(word.to_owned()));
        self.session.rizme = true;
        world.state.session.evaluation.rerate_requested = true;
        true
    }

    fn save(&self, out: &mut Writer) {
        self.usage.save(out);
    }

    fn load(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        self.usage = Usage::load(input)?;
        Ok(())
    }

    fn save_session(&self, out: &mut Writer) {
        let s = &self.session;
        out.bool(s.terrain_mode);
        out.bool(s.peek_shown);
        out.bool(s.side == AppearanceSide::Left);
        out.u8(match s.playing {
            None => 0,
            Some(Origin::Scheduler) => 1,
            Some(Origin::Rizme) => 2,
        });
        out.bool(s.rizme);
    }

    fn load_session(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        let terrain_mode = input.bool()?;
        let peek_shown = input.bool()?;
        let side = if input.bool()? { AppearanceSide::Left } else { AppearanceSide::Bottom };
        let playing = match input.u8()? {
            0 => None,
            1 => Some(Origin::Scheduler),
            2 => Some(Origin::Rizme),
            n => return Err(LoadError::Corrupt(format!("rizzo: appearance origin {n}"))),
        };
        let rizme = input.bool()?;
        self.session = Session { terrain_mode, peek_shown, side, playing, rizme };
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Subsystem> {
        Box::new(self.clone())
    }
}
