//! The nature facts' pick list (`rizzo.md` §5.4): 39 lines, each said once, the first
//! eligible wins. Most need a fresh coin (drawn whether or not the line can still be said)
//! and some species in the park.

use crate::object::ObjectType;
use crate::state::World;
use crate::tallies::Cause;

use super::lines::coin;
use super::rate::FOOD_WEB;
use super::usage::Usage;

const SAGUARO: ObjectType = ObjectType(71);
const POISON_OAK: ObjectType = ObjectType(66);
const BAT: ObjectType = ObjectType(102);
const BLACK_BEAR: ObjectType = ObjectType(103);
const BEAVER: ObjectType = ObjectType(105);
const BOBCAT: ObjectType = ObjectType(106);
const COUGAR: ObjectType = ObjectType(109);
const COYOTE: ObjectType = ObjectType(110);
const FOX: ObjectType = ObjectType(113);
const JACKRABBIT: ObjectType = ObjectType(114);
const MOUSE: ObjectType = ObjectType(116);
const PORCUPINE: ObjectType = ObjectType(119);
const RAT: ObjectType = ObjectType(122);
const SKUNK: ObjectType = ObjectType(125);
const WEASEL: ObjectType = ObjectType(128);
const BLUE_JAY: ObjectType = ObjectType(130);
const EAGLE: ObjectType = ObjectType(135);
const EGRET: ObjectType = ObjectType(136);
const FALCON: ObjectType = ObjectType(137);
const GOOSE: ObjectType = ObjectType(139);
const OWL: ObjectType = ObjectType(146);
const ROADRUNNER: ObjectType = ObjectType(149);
const ALLIGATOR: ObjectType = ObjectType(157);
const COPPERHEAD: ObjectType = ObjectType(159);
const TREE_FROG: ObjectType = ObjectType(160);
const GARTER_SNAKE: ObjectType = ObjectType(161);
const KINGSNAKE: ObjectType = ObjectType(163);
const HORNED_TOAD: ObjectType = ObjectType(165);
const RATTLESNAKE: ObjectType = ObjectType(167);
const BOX_TURTLE: ObjectType = ObjectType(171);
const SNAKES: [ObjectType; 4] = [GARTER_SNAKE, COPPERHEAD, KINGSNAKE, RATTLESNAKE];

/// A fact's condition besides its coin.
#[derive(Debug, Clone, Copy)]
enum Needs {
    /// No coin, no condition (7005).
    Always,
    /// Only the coin.
    Coin,
    /// The coin and at least this many of a type.
    AtLeast(ObjectType, usize),
    /// The coin and at least this many species of a category (*n*<sub>F</sub>, …).
    Flowers(u32),
    Trees(u32),
    Birds(u32),
    Reptiles(u32),
    /// The coin and the type is hungry: present, with a starvation tally above 0.
    Hungry(ObjectType),
    /// The coin and any snake is hungry.
    SnakeHungry,
    /// (The coin and ≥ 6 Tree Frogs) or ≥ 6 Horned Toads.
    FrogOrToad,
    /// The coin, a Coyote and no Jackrabbit.
    CoyoteNoRabbit,
    /// The coin, ≥ 51 Mice, ≥ 51 Rats and ≤ 1 Skunk.
    RodentFeast,
    /// The previous line's coin, not a new draw.
    SameCoin,
}

/// The list in order (`rizzo.md` §5.4; 8015 is never chosen).
const FACTS: [(u32, Needs); 39] = [
    (FOOD_WEB, Needs::Always),
    (7000, Needs::Coin),
    (8000, Needs::AtLeast(SAGUARO, 6)),
    (8001, Needs::Flowers(6)),
    (8002, Needs::Trees(6)),
    (8003, Needs::AtLeast(BAT, 6)),
    (8004, Needs::Birds(11)),
    (8005, Needs::AtLeast(OWL, 6)),
    (8006, Needs::AtLeast(COUGAR, 4)),
    (8007, Needs::AtLeast(POISON_OAK, 6)),
    (8008, Needs::AtLeast(SKUNK, 6)),
    (8009, Needs::AtLeast(BEAVER, 6)),
    (8010, Needs::AtLeast(FOX, 6)),
    (8011, Needs::FrogOrToad),
    (8012, Needs::AtLeast(TREE_FROG, 6)),
    (8013, Needs::Reptiles(4)),
    (8014, Needs::AtLeast(ALLIGATOR, 6)),
    (8016, Needs::Hungry(ROADRUNNER)),
    (8017, Needs::AtLeast(PORCUPINE, 1)),
    (8018, Needs::Hungry(BLACK_BEAR)),
    (7001, Needs::AtLeast(BLACK_BEAR, 6)),
    (8019, Needs::Hungry(MOUSE)),
    (8020, Needs::Hungry(BOBCAT)),
    (8021, Needs::CoyoteNoRabbit),
    (8022, Needs::Hungry(FOX)),
    (8023, Needs::RodentFeast),
    (8024, Needs::Hungry(WEASEL)),
    (8025, Needs::Hungry(BLUE_JAY)),
    (8026, Needs::Hungry(EAGLE)),
    (8027, Needs::Hungry(FALCON)),
    (8028, Needs::AtLeast(EGRET, 11)),
    (8029, Needs::Hungry(GOOSE)),
    (8030, Needs::Hungry(OWL)),
    (8031, Needs::Hungry(BOX_TURTLE)),
    (8032, Needs::SnakeHungry),
    (7002, Needs::SnakeHungry),
    (7003, Needs::AtLeast(BOX_TURTLE, 6)),
    (8033, Needs::SameCoin),
    (8034, Needs::SameCoin),
];

fn count(world: &World<'_>, t: ObjectType) -> usize {
    world.state.view.live_count(t)
}

/// Present, with a starvation tally above 0.
fn hungry(world: &World<'_>, t: ObjectType) -> bool {
    world.state.view.has_live(t) && world.state.tallies.get(t).running(Cause::Starvation) > 0.0
}

/// The first nature fact that is chosen, with the evaluation's census.
pub fn pick(
    world: &mut World<'_>,
    usage: &mut Usage,
    census: &crate::evaluation::Census,
) -> Option<u32> {
    let mut last_coin = false;
    for &(clip, needs) in &FACTS {
        let condition = match needs {
            Needs::Always => true,
            Needs::SameCoin => last_coin,
            Needs::FrogOrToad => {
                last_coin = coin(world);
                (last_coin && count(world, TREE_FROG) >= 6) || count(world, HORNED_TOAD) >= 6
            }
            _ => {
                last_coin = coin(world);
                last_coin
                    && match needs {
                        Needs::AtLeast(t, k) => count(world, t) >= k,
                        Needs::Flowers(k) => census.flowers >= k,
                        Needs::Trees(k) => census.trees >= k,
                        Needs::Birds(k) => census.birds >= k,
                        Needs::Reptiles(k) => census.reptiles >= k,
                        Needs::Hungry(t) => hungry(world, t),
                        Needs::SnakeHungry => SNAKES.iter().any(|&t| hungry(world, t)),
                        Needs::CoyoteNoRabbit => {
                            count(world, COYOTE) >= 1 && count(world, JACKRABBIT) == 0
                        }
                        Needs::RodentFeast => {
                            count(world, MOUSE) >= 51
                                && count(world, RAT) >= 51
                                && count(world, SKUNK) <= 1
                        }
                        _ => true,
                    }
            }
        };
        if usage.once(clip, condition) {
            return Some(clip);
        }
    }
    None
}
