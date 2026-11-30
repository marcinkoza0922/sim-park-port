//! The full dump's wave 3 lines: the session, the evaluation state, identified species and
//! graph slots, the mailbox, the population histories and the cause tallies.

use park_sim::{Cause, Sim};

use super::type_name;

pub fn lines(sim: &Sim) -> Vec<String> {
    let mut out = Vec::new();
    let s = sim.session();
    let view = s
        .view_rect
        .map_or_else(|| "none".to_owned(), |r| format!("{:?} {}x{}", r.origin, r.width, r.height));
    out.push(format!(
        "session ms {} identified-count {} rizzo {} screen {:?} view {view} idle {} park-age {} \
         note {:?}",
        s.ms,
        s.identified_count,
        s.rizzo_on,
        s.screen,
        s.idle_ms(),
        s.park_age_ms(),
        s.disaster_note
    ));
    let e = sim.evaluation();
    let r = &e.rizzo;
    out.push(format!(
        "evaluation count {} next {} census-stale {} try {:?} k {} c {} tries {} totals D {} Z {} \
         H {}",
        e.count,
        e.next_ms,
        e.census_stale,
        r.try_state,
        r.interval,
        r.counter,
        r.tries,
        e.totals.declining,
        e.totals.unhealthy,
        e.totals.hungry
    ));
    let sources: Vec<String> = e
        .sources
        .order()
        .iter()
        .map(|&src| {
            format!("{src:?} {}/{}", e.sources.rizzo_rating(src), e.sources.mail_rating(src))
        })
        .collect();
    out.push(format!("sources (rizzo/mail) [{}]", sources.join(", ")));
    out.push(format!("census {:?}", e.census));
    let hint = sim.terrain_hint_species().map_or_else(|| "-".to_owned(), |t| type_name(sim, t));
    out.push(format!("no-disasters {} hint-species {hint}", sim.no_disasters()));
    let identified: Vec<String> = sim.identified().map(|t| type_name(sim, t)).collect();
    out.push(format!("identified [{}]", identified.join(", ")));
    let slots: Vec<String> = sim
        .graph_slots()
        .iter()
        .map(|s| s.map_or_else(|| "-".to_owned(), |t| type_name(sim, t)))
        .collect();
    out.push(format!("graph-slots [{}]", slots.join(", ")));
    let mail = sim.mailbox();
    out.push(format!("mail {}", mail.len()));
    for m in mail.messages() {
        out.push(format!(
            "  #{} entry {} step {} read {} answered {}",
            m.id.0, m.entry, m.date.step, m.read, m.answered
        ));
    }
    let histories = sim.histories();
    out.push(format!("history samples {} types {}", histories.samples, histories.iter().count()));
    for (t, h) in histories.iter() {
        let recent: Vec<String> = h.ring(0).iter().take(5).map(u32::to_string).collect();
        out.push(format!("  {} newest [{}]", type_name(sim, t), recent.join(" ")));
    }
    out.push(format!("tallies {}", sim.tallies().count()));
    for (t, tally) in sim.tallies() {
        let running: Vec<String> =
            Cause::ALL.iter().map(|&c| format!("{}", tally.running(c))).collect();
        out.push(format!(
            "  {} weekly {:?} running [{}] total {}",
            type_name(sim, t),
            tally.weekly,
            running.join(" "),
            tally.total
        ));
    }
    out
}
