//! The field card: uma cards or compact rows, with duplicate / remove.

use super::*;

/// Skill rows shown per card (the drawer lists all).
const SKILLS_SHOWN: usize = 8;

fn duplicate_horse(mut s: S, i: usize) {
    let h = s.input.read().horses[i].clone();
    // The selection stays on the same uma.
    if *s.sel.peek() > i {
        *s.sel.write() += 1;
    }
    edit_race(s, |inp| inp.horses.insert(i + 1, h));
    let mut t = s.trainers.write();
    let at = (i + 1).min(t.len());
    t.insert(at, String::new());
    // Gates after `i` shift: a focus there would land on another uma.
    s.focus.set(None);
}

/// Uma `i`'s team as a pill that opens a menu of the teams, each in the colour it would get (muted while the field
/// would have under two teams). A popover: it escapes the row's clipping and closes on a click outside or Esc.
fn team_pick(s: S, input: &RaceInput, player: Option<usize>, i: usize) -> Element {
    let cur = input.horses[i].team_id;
    let choice = |v: i32| {
        let mut t = input.clone();
        t.horses[i].team_id = v;
        let tag = team_tag(&t, player, i);
        let color = tag.as_ref().map_or("var(--muted)", |x| x.1);
        (v, tag.map_or_else(|| if v == 0 { "No team".to_string() } else { format!("Team {v}") }, |x| x.0), color)
    };
    let (_, label, color) = choice(cur);
    let opts: Vec<_> = (0..=3).map(choice).collect();
    rsx! {
        button {
            class: "team pick",
            style: "--team: {color}; anchor-name: --tm{i}",
            "popovertarget": "tm-{i}",
            onclick: |e| e.stop_propagation(),
            ondoubleclick: |e| e.stop_propagation(),
            "{label}"
            {icon("down")}
        }
        div {
            id: "tm-{i}",
            class: "team-menu",
            style: "position-anchor: --tm{i}",
            "popover": "auto",
            onclick: |e| e.stop_propagation(),
            ondoubleclick: |e| e.stop_propagation(),
            for (v, l, c) in opts {
                button {
                    class: if v == cur { "on" },
                    style: "--team: {c}",
                    "popovertarget": "tm-{i}",
                    "popovertargetaction": "hide",
                    onclick: move |_| edit(s, i, |h| h.team_id = v),
                    span { class: "team", "{l}" }
                }
            }
        }
    }
}

fn remove_horse(mut s: S, i: usize) {
    if *s.sel.peek() > i {
        *s.sel.write() -= 1;
    }
    edit_race(s, |inp| {
        inp.horses.remove(i);
    });
    let mut t = s.trainers.write();
    if i < t.len() {
        t.remove(i);
    }
    s.focus.set(None);
}

/// Edit / duplicate / remove buttons of one uma (cards and compact rows).
fn uma_actions(mut s: S, i: usize, n: usize) -> Element {
    rsx! {
        div { class: "uma-act", ondoubleclick: |e| e.stop_propagation(),
            button {
                class: "btn icon",
                title: "Edit (or double-click the uma)",
                onclick: move |e| {
                    e.stop_propagation();
                    s.editing.set(Some(i));
                },
                {icon("edit")}
            }
            button {
                class: "btn icon",
                title: "Duplicate",
                disabled: n >= *s.field_size.read(),
                onclick: move |e| {
                    e.stop_propagation();
                    duplicate_horse(s, i);
                },
                {icon("dup")}
            }
            button {
                class: "btn icon",
                title: "Remove",
                disabled: n <= 1,
                onclick: move |e| {
                    e.stop_propagation();
                    remove_horse(s, i);
                },
                {icon("x")}
            }
        }
    }
}

#[component]
pub(super) fn FieldCard() -> Element {
    let mut s = use_context::<S>();
    let Some(race) = s.race.cloned() else { return rsx! {} };
    let input = s.input.read();
    let base = s.baseline.cloned();
    let trainers = s.trainers.read();
    let cv = s.cview.cloned();
    let pairs = base.as_deref().map(|b| pairing(b, &input)).unwrap_or_default();
    let mask = edited_mask(base.as_deref(), &input);
    let n = input.horses.len();
    // What changed since the baseline: umas added, edited and removed (pairs to it by `pairing`).
    let changes = base.as_deref().map_or(String::new(), |b| {
        let paired = pairs.iter().flatten().count();
        let edited = pairs.iter().zip(input.horses.iter()).filter(|(p, h)| p.is_some_and(|j| !horse_same(&b.horses[j], h))).count();
        let parts = [(n - paired, "added"), (edited, "edited"), (b.horses.len() - paired, "removed")];
        parts.iter().filter(|p| p.0 > 0).map(|(k, w)| format!("{k} {w}")).collect::<Vec<_>>().join(", ")
    });
    let comparable_now = base.as_deref().is_none_or(|b| comparable(b, &input));
    let can_reset = base.as_deref().is_some_and(|b| differs(b, &input));
    let compact = *s.compact.read();
    let sel = (*s.sel.read()).min(n.saturating_sub(1));
    let player = player_now(&race, &input);
    // Team colours as the race runs: with rivals in the empty gates the field has their teams too (each its own, after
    // the umas'), so the umas' teams get their hues even when they are all one team.
    let teams_in = {
        let (npcs, size) = (s.npcs.read(), *s.field_size.read());
        let mut v = input.clone();
        if npcs.fill && npcs.rivals.on && size > n {
            let base = input.horses.iter().map(|h| h.team_id).max().unwrap_or(0) + 1;
            v.horses.extend((0..(size - n).div_ceil(TEAM_SIZE) as i32).map(|k| HorseInput { team_id: base + k, ..Default::default() }));
        }
        v
    };
    let cols = uma_colors(&teams_in, player);
    let rows = input.horses.iter().enumerate().map(|(i, h)| {
        let b = base.as_deref().zip(pairs.get(i).copied().flatten()).map(|(b, j)| &b.horses[j]);
        let (hs, bs) = (stats(h), stats(b.unwrap_or(h)));
        let apts = key_apts(h, cv.as_deref());
        let poor = poor_apts(h, cv.as_deref());
        let trainer = trainers.get(i).cloned().unwrap_or_default();
        let title = card_title(h.card_id);
        let sub = if trainer.is_empty() { title.clone() } else { format!("{title} · {trainer}") };
        let stat_cells = rsx! {
            for k in 0..5 {
                label { class: if hs[k] != bs[k] { "chg" }, title: if hs[k] != bs[k] { "was {bs[k]}" },
                    span { "{STATS_SHORT[k]}" }
                    // Edited in place: a click here doesn't select the uma, a double-click doesn't open the drawer.
                    input {
                        id: "fstat-{i}-{k}",
                        r#type: "number",
                        min: 1,
                        max: STAT_MAX,
                        value: "{hs[k]}",
                        onclick: |e| e.stop_propagation(),
                        ondoubleclick: |e| e.stop_propagation(),
                        oninput: move |e| {
                            if let Ok(v) = e.value().parse::<i32>() {
                                edit(s, i, |h| *stat_mut(h, k) = v.clamp(1, STAT_MAX));
                            }
                        },
                        onchange: move |_| resync(&format!("fstat-{i}-{k}"), stats(&s.input.peek().horses[i])[k]),
                    }
                }
            }
        };
        let tags = rsx! {
            span { title: "Running style and its aptitude", "{style_name(&race, h)} " b { "{grade(apts[2].1)}" } }
            span { title: "Surface aptitude", "{apts[0].0} " b { "{grade(apts[0].1)}" } }
            span { title: "Distance aptitude", "{apts[1].0} " b { "{grade(apts[1].1)}" } }
            span { "{mood_name(h.motivation)}" }
        };
        if compact {
            let unique = h.skills.iter().find(|k| skill_info(k.skill_id).is_unique()).copied();
            rsx! {
                div {
                    key: "{i}",
                    class: if sel == i { "umarow sel" } else { "umarow" },
                    style: "--ring: {cols[i]}",
                    onclick: move |_| select(s, i),
                    ondoubleclick: move |_| s.editing.set(Some(i)),
                    // On the top border, out of the layout: a tag in the name line would push the row taller.
                    if mask[i] { span { class: "tag edited-badge", if pairs.get(i).is_some_and(Option::is_some) { "edited" } else { "new" } } }
                    span { class: "gate", "{i + 1}" }
                    {horse_icon(h, Some(&cols[i]), "md")}
                    div { class: "uma-name",
                        div { class: "ell",
                            b { "{chara_name(h.chara_id)}" }
                        }
                        // Team tags on the second line: next to a long name they'd be cut by the ellipsis.
                        // Tags never truncate; the costume gives way first, then the trainer.
                        div { class: "muted small row2 fit", title: "{sub}",
                            {team_pick(s, &teams_in, player, i)}
                            span { class: "costume", "{title}" }
                            if !trainer.is_empty() { span { class: "trainer", "{trainer}" } }
                        }
                    }
                    div { class: "uma-tags", {tags} }
                    div { class: "uma-stats", {stat_cells} }
                    div { class: "uma-sk",
                        // Icon + level only (a truncated name helps nobody); the full name is in the tooltip.
                        if let Some(k) = unique { {skill_row(&skill_info(k.skill_id), Some(k.level), "iconly")} }
                        span { class: "muted small", "{h.skills.len()} skills" }
                        if let Some(p) = &poor { span { class: "warn-dot", title: "Poor aptitude here: {p}", "!" } }
                    }
                    {uma_actions(s, i, n)}
                }
            }
        } else {
            rsx! {
                div {
                    key: "{i}",
                    class: if sel == i { "uma sel" } else { "uma" },
                    style: "--ring: {cols[i]}",
                    onclick: move |_| select(s, i),
                    ondoubleclick: move |_| s.editing.set(Some(i)),
                    // On the top border, out of the layout: a tag in the name line would push the row taller.
                    if mask[i] { span { class: "tag edited-badge", if pairs.get(i).is_some_and(Option::is_some) { "edited" } else { "new" } } }
                    div { class: "uma-h",
                        {horse_icon(h, Some(&cols[i]), "lg")}
                        div { class: "uma-name",
                            b { "{chara_name(h.chara_id)}" }
                            {team_pick(s, &teams_in, player, i)}
                            div { class: "muted small", "{title}" }
                            div { class: "muted small", if trainer.is_empty() { "Gate {i + 1}" } else { "Gate {i + 1} · {trainer}" } }
                        }
                        div { class: "uma-tags", {tags} }
                        {uma_actions(s, i, n)}
                    }
                    if let Some(p) = &poor {
                        div { class: "warn", "Poor aptitude here: {p}. Speed and skill effects are heavily reduced." }
                    }
                    div { class: "uma-stats", {stat_cells} }
                    div { class: "muted small uma-sp", title: "Skill points the skills cost (lower tiers included)", "{h.skills.len()} skills · {thousands(skills_sp(&h.skills).max(0) as usize)} SP" }
                    {skill_list(s, i, h, b.unwrap_or(h), false)}
                }
            }
        }
    });
    let is_save = race.path.is_some();
    let mut fs = s.field_size;
    let cap = *fs.read();
    let (npc_fill, rivals) = { let n = s.npcs.read(); (n.fill, n.rivals.on) };
    rsx! {
        details { class: "card fold", open: true,
            summary { class: "card-h",
                h3 { "Field" }
                span { class: "muted fsize",
                    if npc_fill && cap > n { "{n} umas + {cap - n} " if rivals { "rivals" } else { "NPCs" } } else { "{n} umas" }
                    span { class: "small", "{FIELD_MIN}" }
                    div { class: "fs-slider", style: "--f: {(cap - FIELD_MIN) as f32 / (MAX_FIELD - FIELD_MIN) as f32}",
                        div { class: "fs-ticks",
                            for _ in FIELD_MIN..=MAX_FIELD {
                                i {}
                            }
                        }
                        input {
                            r#type: "range",
                            title: "Field size",
                            min: FIELD_MIN,
                            max: MAX_FIELD,
                            value: "{cap}",
                            oninput: move |e| {
                                if let Ok(v) = e.value().parse::<usize>() {
                                    fs.set(v.clamp(n.max(FIELD_MIN), MAX_FIELD));
                                }
                            },
                        }
                        b { "{cap}" }
                    }
                    span { class: "small", "{MAX_FIELD}" }
                }
                div { class: "seg small",
                    button { class: if !compact { "on" }, onclick: move |_| {
                            s.compact.set(false);
                            set_compact_pref(false);
                        }, "Cards" }
                    button { class: if compact { "on" }, onclick: move |_| {
                            s.compact.set(true);
                            set_compact_pref(true);
                        }, "Compact" }
                }
                div { class: "grow" }
                if !comparable_now {
                    span { class: "muted small", "No umas in common with the baseline, so runs are not compared." }
                } else if has_edits(base.as_deref(), &input) {
                    span { class: "muted small", if changes.is_empty() { "conditions edited" } else { "{changes}" } }
                }
                if can_reset {
                    button { class: "btn ghost", onclick: move |_| reset_to_baseline(s),
                        if is_save { "Reset to save" } else { "Reset to baseline" }
                    }
                }
                if !is_save {
                    if base.is_some() {
                        button { class: "btn ghost", onclick: move |_| s.baseline.set(None), "Unpin baseline" }
                    }
                    button {
                        class: "btn alt",
                        title: "Remember this setup; later runs show what your edits change compared with it.",
                        disabled: base.is_some() && !can_reset,
                        onclick: move |_| {
                            let cur = s.input.cloned();
                            s.baseline.set(Some(Arc::new(cur)));
                        },
                        "Pin as baseline"
                    }
                }
            }
            {npcs::npc_block(s, cap.saturating_sub(n))}
            div { class: if compact { "umas compact" } else { "umas" },
                {rows}
                if n < cap {
                    button { class: if compact { "umarow add" } else { "uma add" }, onclick: move |_| s.picker.set(true),
                        span { class: "plus", "+" }
                        "Add uma"
                    }
                }
            }
        }
    }
}

/// Uma `i`'s skills (`h`) against its baseline `b`: rows that expand on click, an X to remove, removed ones to click
/// back, "+ Add skill". The card (`full` false) lists `SKILLS_SHOWN`; the drawer lists all with unique level inputs.
/// Clicks stop here, so it can sit in the clickable card.
pub(super) fn skill_list(mut s: S, i: usize, h: &HorseInput, b: &HorseInput, full: bool) -> Element {
    let shown = if full { usize::MAX } else { SKILLS_SHOWN };
    let removed = removed_skills(b, h);
    rsx! {
        div { class: "skgrid", ondoubleclick: |e| e.stop_propagation(),
            for (pos, (j, k)) in game_order(&h.skills).into_iter().take(shown).enumerate() {
                {
                    let base_k = b.skills.iter().find(|x| x.skill_id == k.skill_id).copied();
                    let lvl_input = full && skill_info(k.skill_id).is_unique();
                    rsx! {
                        div { key: "{k.skill_id}", class: "skedit",
                            SkillX {
                                id: k.skill_id,
                                level: if lvl_input { None } else { Some(k.level) },
                                extra: if base_k.is_none() { "added" } else { "" },
                            }
                            if lvl_input {
                                label { class: if base_k.is_some_and(|x| x.level != k.level) { "lvl chg" } else { "lvl" }, title: "Unique skill level",
                                    "Lv"
                                    input {
                                        id: "lvl-{j}",
                                        r#type: "number",
                                        min: 1,
                                        max: 6,
                                        value: "{k.level}",
                                        oninput: move |e| {
                                            if let Ok(v) = e.value().parse::<i32>() {
                                                edit(s, i, |h| h.skills[j].level = v.clamp(1, 6));
                                            }
                                        },
                                        onchange: move |_| resync(&format!("lvl-{j}"), s.input.peek().horses[i].skills[j].level),
                                    }
                                }
                            }
                            if skill_info(k.skill_id).kind() == Rarity::Gold && !evolutions(k.skill_id, h.card_id).is_empty() {
                                EvoPick { i, gold: k.skill_id, card: h.card_id, flip: pos % 2 == 1 }
                            }
                            button {
                                class: "btn icon",
                                title: "Remove skill",
                                onclick: move |e| {
                                    e.stop_propagation();
                                    edit(s, i, |h| {
                                        h.skills.remove(j);
                                    });
                                },
                                {icon("x")}
                            }
                        }
                    }
                }
            }
            if h.skills.len() > shown {
                span { class: "more", "+{h.skills.len() - shown} more" }
            }
            for k in removed {
                div {
                    key: "{k.skill_id}",
                    class: "restore",
                    title: "Removed; click to restore",
                    onclick: move |e| {
                        e.stop_propagation();
                        add_skill(s, i, k);
                    },
                    {skill_row(&skill_info(k.skill_id), None, "removed")}
                }
            }
            button {
                class: "skadd",
                onclick: move |e| {
                    e.stop_propagation();
                    s.editing.set(Some(i));
                    s.skill_pick.set(true);
                },
                "+ Add skill"
            }
        }
    }
}

/// "Evo" next to a gold that has evolved versions: lists them (the uma's own card's first, each with the card it
/// belongs to); picking one evolves the gold into it. The list hangs off the row: `flip` (right column) opens it leftwards.
#[component]
fn EvoPick(i: usize, gold: i32, card: i32, flip: bool) -> Element {
    let s = use_context::<S>();
    let mut open = use_signal(|| false);
    rsx! {
        span { class: "evo",
            button {
                class: if open() { "evo-btn on" } else { "evo-btn" },
                onclick: move |e| {
                    e.stop_propagation();
                    open.toggle();
                },
                "Evo"
            }
            if open() {
                div {
                    class: "menu-catch",
                    onclick: move |e| {
                        e.stop_propagation();
                        open.set(false);
                    },
                }
                div { class: if flip { "upick-list evo-list flip" } else { "upick-list evo-list" },
                    for (id, c) in evolutions(gold, card) {
                        button {
                            key: "{id}",
                            class: if c == card { "on" },
                            onclick: move |e| {
                                e.stop_propagation();
                                open.set(false);
                                add_skill(s, i, SkillInput { skill_id: id, level: 1 });
                            },
                            {uma_icon(c, card_info(c).map_or(0, |x| x.chara_id), None, "sm")}
                            div { class: "evo-opt",
                                {skill_row(&skill_info(id), None, "")}
                                span { class: "muted small", "{card_title(c)}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Skills in `base` that `h` no longer has (by id: a level change is not a removal).
fn removed_skills(base: &HorseInput, h: &HorseInput) -> Vec<SkillInput> {
    base.skills.iter().filter(|k| !h.skills.iter().any(|x| x.skill_id == k.skill_id)).copied().collect()
}
