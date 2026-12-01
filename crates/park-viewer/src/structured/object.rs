//! Structured formatting for object-table records (resource type 3).

use park_formats::object_table::{
    Body, ObjectRecord, ObjectTable, SpecialKind, food_group, rainfall, resource, terrain,
};

use super::{StyledLine, Tone, blank, line, push_wrapped};

pub(super) fn format_object(
    rec: &ObjectRecord,
    objects: Option<&ObjectTable>,
    width: usize,
) -> Vec<StyledLine> {
    let mut out = vec![line(Tone::Heading, format!("Object #{}: {}", rec.id, rec.name))];
    let mut cat = format!("Category:    {}", rec.category.name());
    if rec.flies() {
        cat.push_str(" (flies)");
    }
    let special = rec.special_kind();
    if special != SpecialKind::Ordinary {
        cat.push_str("  [");
        cat.push_str(&special_kind_name(special));
        cat.push(']');
    }
    out.push(line(Tone::Text, cat));
    out.push(line(
        Tone::Text,
        format!("Price:       ${}   Lifespan: {} wk", rec.common.price, rec.common.lifespan),
    ));
    out.push(line(
        Tone::Text,
        format!(
            "Health:      {}   Vigor: {}   Appetite: {}",
            rec.common.max_health, rec.common.vigor, rec.common.appetite
        ),
    ));
    out.push(line(Tone::Text, format!("Terrain:     {}", terrain_names(rec.common.terrain_mask))));

    if let Some(n) = rec.body.natural() {
        out.push(blank());
        out.push(line(
            Tone::Text,
            format!(
                "Cold limit:  {} F (raw {})   Disturb: {}",
                n.cold_limit_fahrenheit(),
                n.cold_limit,
                n.disturbance
            ),
        ));
        out.push(line(Tone::Text, format!("Rainfall:    {}", rainfall_names(n.rainfall_classes))));
        let alt = if n.alternate_breeding != 0 { " (alternate)" } else { "" };
        push_wrapped(
            &mut out,
            "Breeding:    ",
            "             ",
            &format!("{}; brood {}{alt}", month_names(n.breeding_months), n.brood_size),
            Tone::Text,
            width,
        );
        if n.offspring != 0 {
            out.push(line(
                Tone::Text,
                format!("Offspring:   {}", resolve_object(n.offspring, objects)),
            ));
        }
        if n.attracts != 0 {
            out.push(line(
                Tone::Text,
                format!("Attracts:    {}", resolve_object(n.attracts, objects)),
            ));
        }
        push_wrapped(
            &mut out,
            "Food groups: ",
            "             ",
            &food_group_names(n.food_groups),
            Tone::Text,
            width,
        );
    }

    match rec.body {
        Body::Tree { growth, .. } => {
            let next = if growth.next_stage == 0 {
                "none (mature)".to_owned()
            } else {
                resolve_object(growth.next_stage, objects)
            };
            out.push(line(Tone::Text, format!("Growth:      {} wk -> {next}", growth.growth_age)));
        }
        Body::Animal(animal) => {
            push_wrapped(
                &mut out,
                "Diet:        ",
                "             ",
                &food_group_names(animal.diet),
                Tone::Text,
                width,
            );
        }
        Body::Structure(s) => {
            out.push(blank());
            let ent = s
                .entrance()
                .map_or_else(|| "none".to_owned(), |(dx, dy)| format!("dx={dx}, dy={dy}"));
            out.push(line(
                Tone::Text,
                format!(
                    "Footprint:   {}x{}   Visitor draw: {}",
                    s.side(),
                    s.side(),
                    s.visitor_draw
                ),
            ));
            out.push(line(Tone::Text, format!("Entrance:    {ent}")));
        }
        Body::Plant(_) => {}
    }

    out.push(blank());
    push_wrapped(
        &mut out,
        "IDs: ",
        "     ",
        &format!(
            "sprite {}, card {}, anim {}, sound {}, page {}",
            resource::sprite(rec.id),
            resource::card_sprite(rec.id),
            resource::animation(rec.id),
            resource::species_sound(rec.id),
            resource::encyclopedia_page(rec.id),
        ),
        Tone::Dim,
        width,
    );
    out
}

pub(super) fn resolve_object(id: u32, objects: Option<&ObjectTable>) -> String {
    match objects.and_then(|t| t.resolve(id)) {
        Some(rec) => format!("#{id} ({})", rec.name),
        None => format!("#{id}"),
    }
}

fn terrain_names(mask: u8) -> String {
    bit_list_u8(
        mask,
        &[(terrain::LAND, "land"), (terrain::SHALLOW, "shallow"), (terrain::DEEP, "deep")],
    )
}

fn rainfall_names(mask: u8) -> String {
    bit_list_u8(
        mask,
        &[(rainfall::DRY, "dry"), (rainfall::MODERATE, "moderate"), (rainfall::WET, "wet")],
    )
}

fn bit_list_u8(mask: u8, bits: &[(u8, &str)]) -> String {
    let mut names: Vec<String> = bits
        .iter()
        .filter(|(bit, _)| mask & bit != 0)
        .map(|(_, name)| (*name).to_owned())
        .collect();
    let known: u8 = bits.iter().fold(0, |acc, (b, _)| acc | b);
    let extra = mask & !known;
    if extra != 0 {
        names.push(format!("0x{extra:02x}"));
    }
    if names.is_empty() { "none".to_owned() } else { names.join(", ") }
}

fn month_names(mask: u16) -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    if mask & 0x0FFF == 0x0FFF {
        return "all year".to_owned();
    }
    let names: Vec<&str> = MONTHS
        .iter()
        .enumerate()
        .filter(|(i, _)| mask & (1u16 << i) != 0)
        .map(|(_, m)| *m)
        .collect();
    if names.is_empty() { "none".to_owned() } else { names.join(", ") }
}

fn food_group_names(mask: u32) -> String {
    const GROUPS: [(u32, &str); 17] = [
        (food_group::BERRIES, "berries"),
        (food_group::BIRDS, "birds"),
        (food_group::BROWSING_DEER, "browsing deer"),
        (food_group::FRUIT, "fruit"),
        (food_group::FOLIAGE, "foliage"),
        (food_group::LARGE_MAMMALS, "large mammals"),
        (food_group::TREE, "tree"),
        (food_group::MEDIUM_MAMMALS, "medium mammals"),
        (food_group::NUTS, "nuts"),
        (food_group::REPTILES, "reptiles"),
        (food_group::SEEDS, "seeds"),
        (food_group::SMALL_MAMMALS, "small mammals"),
        (food_group::WATER_PLANTS, "water plants"),
        (food_group::LEAVES, "leaves"),
        (food_group::GARBAGE, "garbage"),
        (food_group::INSECTS, "insects"),
        (food_group::FISH, "fish"),
    ];
    let mut names: Vec<String> = GROUPS
        .iter()
        .filter(|(bit, _)| mask & bit != 0)
        .map(|(_, name)| (*name).to_owned())
        .collect();
    let known: u32 = GROUPS.iter().fold(0, |acc, (b, _)| acc | b);
    let extra = mask & !known;
    if extra != 0 {
        names.push(format!("0x{extra:x}"));
    }
    if names.is_empty() { "none".to_owned() } else { names.join(", ") }
}

fn special_kind_name(kind: SpecialKind) -> String {
    match kind {
        SpecialKind::Ordinary => "ordinary".to_owned(),
        SpecialKind::DirtPath => "dirt path".to_owned(),
        SpecialKind::GarbageDump => "garbage dump".to_owned(),
        SpecialKind::Fire => "fire".to_owned(),
        SpecialKind::Kudzu => "kudzu".to_owned(),
        SpecialKind::AlienTile => "alien tile".to_owned(),
        SpecialKind::WaterForm => "water form".to_owned(),
        SpecialKind::Water => "water".to_owned(),
        SpecialKind::Garbage => "garbage".to_owned(),
        SpecialKind::Award => "award".to_owned(),
        SpecialKind::UberGarbage => "uber garbage".to_owned(),
        SpecialKind::JumpingFish => "jumping fish".to_owned(),
        SpecialKind::Other(n) => format!("other ({n})"),
    }
}
