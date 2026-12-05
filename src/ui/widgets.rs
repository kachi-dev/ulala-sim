//! Shared widgets and display helpers: icons, team colours, skill rows, measurement setup controls, aptitudes,
//! formatting.

use super::*;
use crate::charts::horse_color;

// ---------- icons ----------

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// The embedded `<kind>/<file>` icon (build.rs), e.g. "chara/1001.png".
pub(super) fn icon_bytes(rel: &str) -> Option<&'static [u8]> {
    ICONS.binary_search_by_key(&rel, |i| i.0).ok().map(|i| ICONS[i].1)
}

fn has_icon(rel: &str) -> bool {
    icon_bytes(rel).is_some()
}

/// Costume title ("[Bestest Prize ♪]"), "" when unknown.
pub(super) fn card_title(card: i32) -> String {
    card_info(card).map(|c| c.title).unwrap_or_default()
}

/// Uma portrait: the costume icon (square, gold frame) when there is one, else the round chara icon, else the
/// initial. `ring` is the horse's identity colour.
pub(super) fn uma_icon(card: i32, chara: i32, ring: Option<&str>, size: &str) -> Element {
    let has_ring = ring.is_some();
    let ring = ring.map(|c| format!("--ring: {c}")).unwrap_or_default();
    let (card_rel, chara_rel) = (format!("card/{card}.png"), format!("chara/{chara}.png"));
    let name = chara_name(chara);
    let tip = format!("{name} {}", card_title(card));
    let (src, shape) = if has_icon(&card_rel) {
        (Some(card_rel), "costume")
    } else if has_icon(&chara_rel) {
        (Some(chara_rel), "")
    } else {
        (None, "")
    };
    let initial = name.chars().next().unwrap_or('?');
    let ringc = if has_ring { "ring" } else { "" };
    rsx! {
        span { class: "av {size} {shape} {ringc}", style: "{ring}", title: "{tip}",
            if let Some(src) = src { img { src: "/a/{src}", alt: "" } } else { "{initial}" }
        }
    }
}

/// The game's running style badge ("FRONT" .. "END"), nothing for an unknown style.
pub(super) fn style_badge(style: i32) -> Element {
    let rel = format!("style/{style}.png");
    rsx! {
        if has_icon(&rel) { img { class: "style-b", src: "/a/{rel}", alt: "{style_label(style)}" } }
    }
}

/// Inline mini histogram of finishing places.
pub(super) fn mini_hist(h: &[f32]) -> Element {
    let max = h.iter().cloned().fold(0.0001, f32::max);
    rsx! {
        div { class: "mini",
            for (k, v) in h.iter().enumerate() {
                div { title: "{k + 1}: {pct(*v)}", style: "height: {v / max * 100.0}%" }
            }
        }
    }
}

/// HP to the goal over a batch: the share that survived, the share that died and how far out (course `distance` m).
pub(super) fn hp_cell(h: &HorseStats, distance: f32) -> Element {
    rsx! {
        if h.hp_out_rate < 1.0 {
            div { class: "ok", "Survived" if h.hp_out_rate > 0.0 { " {pct(1.0 - h.hp_out_rate)}" } }
        }
        if h.hp_out_rate > 0.0 {
            div { class: if h.hp_out_rate < 1.0 { "small no" } else { "no" },
                "Died" if h.hp_out_rate < 1.0 { " {pct(h.hp_out_rate)}" }
                if !h.hp_out_distances.is_empty() { " (-{distance - dist(h.hp_out_distances.clone()).mean:.0}m)" }
            }
        }
    }
}

/// The picture `horse_icon` shows (path under /a/), None when it shows the initial.
pub(super) fn portrait(h: &HorseInput) -> Option<String> {
    let mob = format!("mob/{}.png", h.mob_id);
    if h.chara_id == 0 && has_icon(&mob) {
        return Some(mob);
    }
    [format!("card/{}.png", h.card_id), format!("chara/{}.png", h.chara_id)].into_iter().find(|r| has_icon(r))
}

/// `uma_icon`, or a mob (NPC) uma's face.
pub(super) fn horse_icon(h: &HorseInput, ring: Option<&str>, size: &str) -> Element {
    let rel = format!("mob/{}.png", h.mob_id);
    if h.chara_id != 0 || !has_icon(&rel) {
        return uma_icon(h.card_id, h.chara_id, ring, size);
    }
    let style = ring.map(|c| format!("--ring: {c}")).unwrap_or_default();
    rsx! {
        span { class: if ring.is_some() { "av {size} ring" } else { "av {size}" }, style: "{style}", title: "{horse_name(h)}",
            img { src: "/a/{rel}", alt: "" }
        }
    }
}

// ---------- teams & colours ----------

/// Hue families per team (team race): the player's team gets Urara pink, others blue, green, orange; teammates get
/// distinct shades of their team's hue so their lines stay apart.
pub(super) const TEAM_HUES: [[&str; 6]; 4] = [
    ["#f0699b", "#b3245f", "#ff9ec4", "#e0457e", "#ffc2da", "#8f1c4c"],
    ["#2a78d6", "#62c3ef", "#17488f", "#8fb4ff", "#0e86ad", "#4a5fc8"],
    ["#14ac77", "#8ccf3a", "#0b6b4a", "#4fd1a5", "#5f8f1a", "#00897b"],
    ["#e07b28", "#f2b33d", "#a8501a", "#ffcf87", "#c96a00", "#ff9f5a"],
];

/// Team ids in display order (the player's first) when the field has more than one team, else empty.
pub(super) fn teams(input: &RaceInput, player: Option<usize>) -> Vec<i32> {
    let mut ids: Vec<i32> = input.horses.iter().map(|h| h.team_id).filter(|&t| t != 0).collect();
    ids.sort();
    ids.dedup();
    if ids.len() < 2 {
        return vec![];
    }
    if let Some(pt) = player.and_then(|p| input.horses.get(p)).map(|h| h.team_id).filter(|&t| t != 0) {
        ids.retain(|&t| t != pt);
        ids.insert(0, pt);
    }
    ids
}

/// Per-horse colours: by team when there are teams, else by gate (`horse_color`).
pub(super) fn uma_colors(input: &RaceInput, player: Option<usize>) -> Vec<String> {
    let ts = teams(input, player);
    let mut seen = vec![0usize; ts.len()];
    input
        .horses
        .iter()
        .enumerate()
        .map(|(i, h)| match ts.iter().position(|&t| t == h.team_id) {
            Some(k) if k < TEAM_HUES.len() => {
                let c = TEAM_HUES[k][seen[k] % 6];
                seen[k] += 1;
                c.to_string()
            }
            _ => horse_color(i).to_string(),
        })
        .collect()
}

/// "Your team" / "Team 2" and the team's main colour, when the field has teams.
pub(super) fn team_tag(input: &RaceInput, player: Option<usize>, i: usize) -> Option<(String, &'static str)> {
    let ts = teams(input, player);
    let t = input.horses.get(i)?.team_id;
    let k = ts.iter().position(|&x| x == t)?;
    let mine = player.and_then(|p| input.horses.get(p)).is_some_and(|h| h.team_id == t);
    Some((if mine { "Your team".to_string() } else { format!("Team {t}") }, TEAM_HUES[k.min(3)][0]))
}

/// The save owner's uma, while the field still lines up with the save.
pub(super) fn player_now(race: &Race, input: &RaceInput) -> Option<usize> {
    race.player.filter(|_| input.horses.len() == race.input.horses.len())
}

/// Team tag next to a name.
pub(super) fn team_tags(input: &RaceInput, player: Option<usize>, i: usize) -> Element {
    let tag = team_tag(input, player, i);
    rsx! {
        if let Some((label, c)) = tag { span { class: "team", style: "--team: {c}", "{label}" } }
    }
}

/// Line under an uma's name: its trainer, else the costume title when the name repeats in the field.
pub(super) fn subline(horses: &[HorseInput], trainers: &[String], i: usize) -> Option<String> {
    let dup = horses.iter().filter(|h| h.chara_id == horses[i].chara_id).count() > 1;
    trainers.get(i).filter(|t| !t.is_empty()).cloned().or_else(|| dup.then(|| card_title(horses[i].card_id)))
}

/// A skill's rarity tint: CSS class (skill rows) and colour (charts). Inherited uniques look like whites.
pub(super) fn rarity_class(k: &SkillInfo) -> &'static str {
    match k.kind() {
        Rarity::White | Rarity::Inherited => "r1",
        Rarity::Gold => "r2",
        Rarity::Evolved => "r6",
        Rarity::Unique => "r3",
    }
}

pub(super) fn rarity_color(k: &SkillInfo) -> &'static str {
    match k.kind() {
        Rarity::White | Rarity::Inherited => "#63bfe9",
        Rarity::Gold => "#e8ae1c",
        Rarity::Evolved => "#c77ddb",
        Rarity::Unique => "#f0699b",
    }
}


/// Game-style skill row: icon + name on a rarity tint, unique level on the right.
pub(super) fn skill_row(k: &SkillInfo, level: Option<i32>, extra: &str) -> Element {
    let rel = format!("skill/{}.png", k.icon_id);
    let icon = k.icon_id != 0 && has_icon(&rel);
    let inh = k.inherited;
    let tip = format!("{}{}: {}", k.name, if inh { " (inherited)" } else { "" }, k.description);
    rsx! {
        div { class: "skr {rarity_class(k)} {extra}", title: "{tip}",
            if icon { img { src: "/a/{rel}", alt: "" } } else { span { class: "ski" } }
            span { class: "skn", "{k.name}" }
            if inh { span { class: "inh", "inherited" } }
            if let Some(l) = level.filter(|_| k.is_unique()) { span { class: "lv", "Lv{l}" } }
        }
    }
}

/// A "?" that opens a short explanation bubble; it closes on another click or when focus leaves. Keep it out of a
/// `label`: the button would become the labelled control and take the label's hover and clicks from the input.
#[component]
pub(super) fn Help(children: Element) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        span { class: "help",
            button {
                r#type: "button",
                class: "help-q",
                aria_label: "Help",
                onclick: move |_| open.toggle(),
                onblur: move |_| open.set(false),
                "?"
            }
            if open() {
                span { class: "help-pop", {children} }
            }
        }
    }
}

/// A skill row that expands on click to its conditions, effects and timing. The click stops here, so it can sit in a
/// clickable row.
#[component]
pub(super) fn SkillX(id: i32, #[props(default)] level: Option<i32>, #[props(default, into)] extra: String) -> Element {
    let s = use_context::<S>();
    let mut open = use_signal(|| false);
    rsx! {
        div { class: if open() { "skx open" } else { "skx" },
            div {
                onclick: move |e| {
                    e.stop_propagation();
                    open.toggle();
                },
                {skill_row(&skill_info(id), level, &extra)}
            }
            if open() {
                {skill_facts(id, s.cview.read().as_ref().map(|c| c.distance))}
            }
        }
    }
}

/// A skill's description, conditions (order rates as places in a 9-uma field), effects, duration and cooldown
/// (also scaled to a `dist` m course), and its raw condition strings.
pub(super) fn skill_facts(id: i32, dist: Option<f32>) -> Element {
    let k = skill_info(id);
    let parts = skill_parts(id);
    let secs = |base: f32| match dist {
        Some(d) => format!("{base:.1}s base, {:.1}s here", base * d / 1000.0),
        None => format!("{base:.1}s base"),
    };
    let duration = |p: &SkillPart| match p.duration {
        d if d < 0.0 => "whole race".to_string(),
        0.0 => "instant".to_string(),
        d => format!("{}{}", secs(d), if p.duration_varies { " (varies)" } else { "" }),
    };
    rsx! {
        div { class: "skfacts",
            if !k.description.is_empty() { div { class: "skf-desc", "{k.description}" } }
            dl {
                dt { "Wit check" }
                dd { if wit_checked(id) { "Yes" } else { "No" } }
            }
            for (j, p) in parts.iter().enumerate() {
                if parts.len() > 1 { div { class: "skf-part", "Part {j + 1}" } }
                dl {
                    if !p.pre.is_empty() {
                        dt { "Pre" }
                        dd { for (g, t) in p.pre.iter().enumerate() { div { if g > 0 { span { class: "or", "or " } } "{t}" } } }
                    }
                    if !p.cond.is_empty() {
                        dt { "When" }
                        dd { for (g, t) in p.cond.iter().enumerate() { div { if g > 0 { span { class: "or", "or " } } "{t}" } } }
                    }
                    if !p.effects.is_empty() {
                        dt { "Effect" }
                        dd { for e in p.effects.iter() { div { "{e}" } } }
                        dt { "Duration" }
                        dd { "{duration(p)}" }
                    }
                    // 500 s = once a race.
                    if p.cooldown > 0.0 && p.cooldown < 500.0 {
                        dt { "Cooldown" }
                        dd { "{secs(p.cooldown)}" }
                    }
                }
                div { class: "skf-raw", "{p.raw}" }
            }
        }
    }
}

/// Small line icons (the text glyphs they replace were too small to read).
pub(super) fn icon(kind: &str) -> Element {
    let d = match kind {
        "dup" => "M8 8h11v11H8zM5 16V5h11",
        "dice" => "M5 5h14v14H5zM9 9h.01M15 15h.01M15 9h.01M9 15h.01M12 12h.01",
        "x" => "M6 6l12 12M18 6L6 18",
        "trash" => "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6",
        "down" => "M6 9l6 6 6-6",
        "edit" => "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4",
        "play" => "M8 5v14l11-7z",
        "pause" => "M8 5v14M16 5v14",
        // Race conditions (CourseCard). Ground: firm ground, then 1 to 3 drops for Good / Soft / Heavy.
        "firm" => "M3 19h18",
        "good" => "M3 19h18M12 5c-2 3-3 4.5-3 6.5a3 3 0 0 0 6 0c0-2-1-3.5-3-6.5z",
        "soft" => "M3 19h18M8 6c-1.5 2.2-2.5 3.5-2.5 5a2.5 2.5 0 0 0 5 0c0-1.5-1-2.8-2.5-5zM16 6c-1.5 2.2-2.5 3.5-2.5 5a2.5 2.5 0 0 0 5 0c0-1.5-1-2.8-2.5-5z",
        "heavy" => "M3 20h18M6 9c-1.2 1.8-2 2.8-2 4a2 2 0 0 0 4 0c0-1.2-.8-2.2-2-4zM12 4c-1.2 1.8-2 2.8-2 4a2 2 0 0 0 4 0c0-1.2-.8-2.2-2-4zM18 9c-1.2 1.8-2 2.8-2 4a2 2 0 0 0 4 0c0-1.2-.8-2.2-2-4z",
        "sun" => "M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4",
        "cloud" => "M7 18h10a4 4 0 0 0 0-8a6 6 0 0 0-11.5 1.5A3.3 3.3 0 0 0 7 18z",
        "rain" => "M7 14h10a4 4 0 0 0 0-8a6 6 0 0 0-11.5 1.5A3.3 3.3 0 0 0 7 14zM8 17l-1 3M12 17l-1 3M16 17l-1 3",
        "snow" => "M12 2v20M3.3 7l17.4 10M3.3 17l17.4-10M9 3.5l3 2 3-2M9 20.5l3-2 3 2",
        "spring" => "M12 21v-9M12 12c0-4-3-7-8-7c0 4 3 7 8 7zM12 14c0-3 2.5-6 7-6c0 3.5-2.5 6-7 6z",
        "summer" => "M2 19c2-2 4-2 6 0s4 2 6 0 4-2 6 0M12 5a4 4 0 1 0 0 8a4 4 0 1 0 0-8",
        "fall" => "M5 19C5 10 11 4 20 4c0 9-6 15-15 15zM5 19l9-9",
        "sakura" => "M12 3c2 2 2 5 0 7c-2-2-2-5 0-7zM20.5 9.2c-1 2.7-3.6 4-6.3 3.2c1-2.7 3.6-4 6.3-3.2zM17.3 19.5c-2.8-.4-4.4-2.9-3.9-5.6c2.8.4 4.4 2.9 3.9 5.6zM6.7 19.5c-.5-2.7 1.1-5.2 3.9-5.6c.5 2.7-1.1 5.2-3.9 5.6zM3.5 9.2c2.7-.8 5.3.5 6.3 3.2c-2.7.8-5.3-.5-6.3-3.2z",
        "morning" => "M3 19h18M7 19a5 5 0 0 1 10 0M12 3v6M9 6l3-3 3 3M4.9 11.9l1.4 1.4M19.1 11.9l-1.4 1.4",
        "evening" => "M3 19h18M7 19a5 5 0 0 1 10 0M12 3v6M9 6l3 3 3-3M4.9 11.9l1.4 1.4M19.1 11.9l-1.4 1.4",
        "night" => "M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z",
        _ => "",
    };
    rsx! { svg { class: "ico", view_box: "0 0 24 24", path { d: "{d}" } } }
}

/// Sortable column header for `sort` = (column, descending): clicking the sorted column flips it, another column
/// starts descending (ascending when `asc_first`).
pub(super) fn sort_th<C: Copy + PartialEq + 'static>(mut sort: Signal<(C, bool)>, c: C, label: &str, num: bool, asc_first: bool) -> Element {
    let (col, desc) = *sort.read();
    let arrow = if c == col { if desc { " ▼" } else { " ▲" } } else { "" };
    rsx! {
        th {
            class: if num { "num sort" } else { "sort" },
            onclick: move |_| sort.set((c, if c == col { !desc } else { !asc_first })),
            "{label}{arrow}"
        }
    }
}

// ---------- measurement setup (Skill gains, Uma ranking) ----------

/// "about 40 s" / "about 3 min".
pub(super) fn estimate(secs: f32) -> String {
    if secs < 60.0 { format!("about {:.0} s", secs.max(1.0)) } else { format!("about {:.0} min", (secs / 60.0).ceil()) }
}

/// The selected uma, measured by Skill gains and Uma ranking (picked in the setup's field).
pub(super) fn who_sel(s: S) -> Element {
    let input = s.input.read();
    let race = s.race.cloned();
    let cols = uma_colors(&input, race.as_deref().and_then(|r| player_now(r, &input)));
    let hi = (*s.sel.read()).min(input.horses.len().saturating_sub(1));
    let Some(h) = input.horses.get(hi) else { return rsx! {} };
    rsx! {
        div { class: "field",
            span { "Uma" }
            div { class: "who-sel",
                {horse_icon(h, Some(&cols[hi]), "md")}
                div {
                    b { "{chara_name(h.chara_id)}" }
                    div { class: "muted small", "{card_title(h.card_id)}, #{hi + 1} · select another in the field" }
                }
            }
        }
    }
}

/// The size of the setup's field with `umas` umas as it runs: NPCs or rivals fill the empty gates when the setup says
/// so. Err: why it can't run (gates would stay empty, or the rival pool can't fill them).
pub(super) fn run_size(s: S, umas: usize) -> Result<usize, String> {
    let want = *s.field_size.read();
    let npcs = s.npcs.read();
    if umas >= want {
        return Ok(umas);
    }
    if !npcs.fill {
        return Err(EMPTY_SLOTS.into());
    }
    match npcs.rivals.on.then(|| rivals_short(s, want - umas)).flatten() {
        Some(e) => Err(e),
        None => Ok(want),
    }
}

/// Why a measurement can't run with gates left empty.
pub(super) const EMPTY_SLOTS: &str = "Cannot sim with empty slots - either add umas or enable NPC umas";

/// The rival pool as set up, without the teams left out.
pub(super) fn rival_teams(s: S) -> Vec<PoolTeam> {
    let setup = s.npcs.read().rivals.clone();
    let mut v = rival_pool(&s.saves.read(), &s.meta.read(), &setup).0;
    v.retain(|t| !setup.dropped.contains(&t.key));
    v
}

/// Why the rival pool can't fill `slots` empty gates; None when it can.
pub(super) fn rivals_short(s: S, slots: usize) -> Option<String> {
    let singles = s.npcs.read().rivals.singles;
    let pool = rival_teams(s);
    let sizes: Vec<usize> = pool_units(&pool, singles).iter().map(|u| u.1.len()).collect();
    let have = pool_umas(&pool, singles);
    (!pool_fills(&sizes, slots)).then(|| match have {
        0 => "No rivals: pick replays in Rival pool".to_string(),
        _ if have >= slots => format!("Rival pool has too few teams for {slots} empty slots: add replays or lower the field size"),
        _ => format!("Rival pool has {have} umas for {slots} empty slots: add replays or lower the field size"),
    })
}

/// NPC `j` (`lobby_styles` order) and its `LOBBY_STYLES` index, for the first `n` of `npcs`.
pub(super) fn npc_slots(npcs: &NpcSetup, n: usize) -> impl Iterator<Item = (i32, usize)> {
    MOBS.into_iter().zip(lobby_styles(npcs.counts, n))
}

/// Faces of the first `n` NPCs, of style `only` (`usize::MAX` = all).
pub(super) fn npc_faces(npcs: &NpcSetup, n: usize, only: usize) -> Element {
    rsx! {
        span { class: "mobs",
            for (mob, _) in npc_slots(npcs, n).filter(|x| only == usize::MAX || x.1 == only) {
                span { key: "{mob}", class: "av xs", img { src: "/a/mob/{mob}.png", alt: "" } }
            }
        }
    }
}

/// Display name: the chara's, "NPC Front" for a mob uma.
pub(super) fn horse_name(h: &HorseInput) -> String {
    if h.chara_id == 0 && h.mob_id != 0 { format!("NPC {}", style_label(h.running_style)) } else { chara_name(h.chara_id) }
}

/// Umas of `field` under an 80% full-spurt rate in a measurement: "Name 62%", NPCs "NPC Front 62%".
pub(super) fn low_spurts(field: &[HorseInput], rates: &[f32]) -> Vec<String> {
    let low = field.iter().zip(rates).filter(|x| *x.1 < 0.8);
    low.map(|(h, r)| format!("{} {:.0}%", horse_name(h), r * 100.0))
    .collect()
}

/// Warning for `low_spurts`' umas (nothing when empty).
pub(super) fn spurt_warn(low: &[String]) -> Element {
    if low.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "warn",
            "Low full-spurt rate: {low.join(\", \")}. Running out of stamina changes the pace and positions, which can skew these results."
        }
    }
}

/// Seed count input bound to `sig` (`id`: for the resync after an out-of-range entry).
pub(super) fn seeds_input(id: &'static str, mut sig: Signal<usize>, min: usize, max: usize) -> Element {
    let n = *sig.read();
    rsx! {
        input {
            id: "{id}",
            r#type: "number",
            min: "{min}",
            max: "{max}",
            step: 50,
            value: "{n}",
            title: "Number of seeds",
            oninput: move |e| {
                if let Ok(v) = e.value().parse::<usize>() {
                    sig.set(v.clamp(1, max));
                }
            },
            // `min` only on commit: clamping while typing would rewrite "3" to "10" before the "0" lands.
            onchange: move |_| {
                let v = (*sig.peek()).max(min);
                sig.set(v);
                resync(id, v)
            },
        }
    }
}

// ---------- aptitudes ----------

/// The aptitudes that matter for `h` on this course: (label, grade) for surface, distance and running style.
pub(super) fn key_apts(h: &HorseInput, cv: Option<&CourseView>) -> [(&'static str, i32); 3] {
    let (surf, dist) = cv
        .map(|c| ((c.info.surface - 1).clamp(0, 1) as usize, distance_type(c.info.distance)))
        .unwrap_or((0, 2));
    let st = (h.running_style - 1).clamp(0, 3) as usize;
    [
        (SURFACES[surf], h.proper_ground[surf]),
        (["Short", "Mile", "Medium", "Long"][dist], h.proper_distance[dist]),
        (STYLES[st], h.proper_running_style[st]),
    ]
}

/// "Turf G, Medium G" for aptitudes of E or worse here (they flatten speed and skill gains), None when fine.
pub(super) fn poor_apts(h: &HorseInput, cv: Option<&CourseView>) -> Option<String> {
    let bad: Vec<String> = key_apts(h, cv).iter().filter(|a| a.1 <= 3).map(|a| format!("{} {}", a.0, grade(a.1))).collect();
    (!bad.is_empty()).then(|| bad.join(", "))
}

// ---------- formatting ----------

pub(super) fn ft(t: f32) -> String {
    let m = (t / 60.0).floor();
    format!("{}:{:05.2}", m, t - m * 60.0)
}
pub(super) fn pct(x: f32) -> String {
    format!("{:.1}%", x * 100.0)
}
pub(super) fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
pub(super) fn style_name(race: &Race, h: &HorseInput) -> String {
    let s = style_label(h.running_style);
    if runaway(race, h) { format!("{s} (Runaway)") } else { s.to_string() }
}
pub(super) fn mood_name(m: i32) -> &'static str {
    MOODS.get(m as usize).copied().unwrap_or("?")
}
pub(super) fn grade(g: i32) -> &'static str {
    GRADES.get(g as usize).copied().unwrap_or("?")
}
pub(super) fn date(d: &str) -> String {
    if d.len() == 8 { format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]) } else { d.to_string() }
}

/// `▲`/`▼` with good/bad colouring. `d` is the change; `lower_better` flips the colour. A change that rounds to
/// zero in `txt` shows as "±0".
pub(super) fn delta(d: f32, lower_better: bool, txt: String) -> Element {
    if shows_zero(&txt) {
        return rsx! { span { class: "d flat", "±0" } };
    }
    let good = (d < 0.0) == lower_better;
    let arrow = if d > 0.0 { "▲" } else { "▼" };
    rsx! { span { class: if good { "d good" } else { "d bad" }, "{arrow} {txt}" } }
}

/// A formatted number that rounded to zero (every digit 0).
pub(super) fn shows_zero(txt: &str) -> bool {
    txt.chars().filter(|c| c.is_ascii_digit()).all(|c| c == '0')
}

/// A rate change in percentage points, unsigned: "3.8 pp".
pub(super) fn pp(d: f32) -> String {
    format!("{:.1} pp", d.abs() * 100.0)
}

/// `delta` of a rate from `old` to `new`: "▲ 3.8 pp".
pub(super) fn pp_delta(old: f32, new: f32, lower_better: bool) -> Element {
    delta(new - old, lower_better, pp(new - old))
}

/// Finish-time change, worded: "▼ 0.176s faster".
pub(super) fn time_delta(d: f32) -> Element {
    delta(d, true, format!("{:.3}s {}", d.abs(), if d < 0.0 { "faster" } else { "slower" }))
}

/// A race event (`span_kind`) as the results show it.
pub(super) struct RaceEvent {
    pub kind: u8,
    /// Table column.
    pub label: &'static str,
    /// Chart row.
    pub short: &'static str,
    pub hint: &'static str,
    /// More time in it is good for the uma (table arrow colour).
    pub more_good: bool,
    /// Clear of the chart lines (pink place, blue speed, green HP).
    pub color: &'static str,
    /// 24x24 stroke path.
    pub icon: &'static str,
}

/// The race events, in table order.
pub(super) const EVENTS: [RaceEvent; 5] = {
    use uma_race_sim::api::span_kind;
    [
        RaceEvent {
            kind: span_kind::DUEL, label: "Duel", short: "Duel", more_good: true, color: "#ff9b3d",
            hint: "Dueling: side by side on the final straight, pushing each other on",
            // Crossed swords.
            icon: "M14.5 17.5L3 6V3h3l11.5 11.5M13 19l6-6M16 16l4 4M19 21l2-2M14.5 6.5L18 3h3v3l-3.5 3.5M5 14l4 4M7 17l-3 3M3 19l2 2",
        },
        RaceEvent {
            kind: span_kind::SPOT_STRUGGLE, label: "Spot struggle", short: "Struggle", more_good: true, color: "#b48cff",
            hint: "Spot struggle: front runners fighting for the lead early on, moving them forward at an HP cost",
            // Two arrows racing for the front, one a nose ahead.
            icon: "M3 8h13M12 4l4 4-4 4M6 16h14M16 12l4 4-4 4",
        },
        RaceEvent {
            kind: span_kind::RUSHED, label: "Rushed", short: "Rushed", more_good: false, color: "#ff5f5f",
            hint: "Rushed: running too eagerly, burning extra HP",
            // Flame.
            icon: "M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.4-.5-2-1-3-1.1-2.1-.2-4 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.2.4-2.3 1-3a2.5 2.5 0 0 0 2.5 2.5z",
        },
        RaceEvent {
            kind: span_kind::BLOCKED, label: "Blocked", short: "Blocked", more_good: false, color: "#9aa3b5",
            hint: "An uma ahead in its lane caps its speed",
            // No entry.
            icon: "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18M5.6 5.6l12.8 12.8",
        },
        RaceEvent {
            kind: span_kind::CONSERVE_POWER, label: "Conserve power", short: "Conserve", more_good: true, color: "#f2c94c",
            hint: "The conserve-power accel boost released at the last spurt",
            // Lightning.
            icon: "M13 2L3 14h9l-1 8 10-12h-9l1-8z",
        },
    ]
};

/// Position keep modes, shown on the pinned course only: (label, colour, `span_kind`s, 24x24 stroke icon).
const POSITION_KEEP: [(&str, &str, &[u8], &str); 4] = {
    use uma_race_sim::api::span_kind as k;
    [
        // Double chevron.
        ("Speed up", "#4fd1c5", &[k::SPEED_UP], "M5 6l6 6-6 6M12 6l6 6-6 6"),
        // Arrow swinging round to the front.
        ("Overtake", "#7d93ff", &[k::OVERTAKE], "M4 19h6a4 4 0 0 0 4-4V5M10 9l4-4 4 4"),
        ("Pace up", "#e58fff", &[k::PACE_UP, k::PACE_UP_EX], "M12 19V5M5 12l7-7 7 7"),
        ("Pace down", "#8fb3c9", &[k::PACE_DOWN], "M12 5v14M19 12l-7 7-7-7"),
    ]
};

fn band(h: &HorseRun, label: &str, color: &str, kinds: &[u8], icon: &str) -> crate::charts::Band {
    crate::charts::Band {
        label: label.to_string(),
        color: color.to_string(),
        icon: icon.to_string(),
        stretches: h.spans.iter().filter(|s| kinds.contains(&s.0)).map(|s| (s.1, s.2)).collect(),
        secs: kinds.iter().map(|&k| h.state_time[k as usize]).sum(),
    }
}

/// One uma's race events in a single run as chart bands, one per event it was in.
pub(super) fn state_bands(h: &HorseRun) -> Vec<crate::charts::Band> {
    EVENTS.iter().map(|e| band(h, e.short, e.color, &[e.kind], e.icon)).filter(|b| !b.stretches.is_empty()).collect()
}

/// `state_bands` plus the position keep modes she was in, for the pinned course.
pub(super) fn course_bands(h: &HorseRun) -> Vec<crate::charts::Band> {
    let pk = POSITION_KEEP.iter().map(|&(label, color, kinds, icon)| band(h, label, color, kinds, icon));
    state_bands(h).into_iter().chain(pk.filter(|b| !b.stretches.is_empty())).collect()
}
