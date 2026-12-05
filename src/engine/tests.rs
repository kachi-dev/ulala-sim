use super::*;
use std::sync::atomic::Ordering::Relaxed;

#[test]
fn custom_race() {
    let mut race = new_race();
    assert_eq!(race_title(&race, &race.input), "February Stakes");
    assert_eq!(race.input.horses[0].skills[0].skill_id, 100521);
    let run = run_once(&race, &race.input);
    assert_eq!(verify_against_server(&race, &run).as_deref(), Some("no server replay"));
    assert_eq!(run.horses[0].place_by_progress, vec![1; 101]);
    let cs = cards();
    assert!(cs.len() > 100 && cs.windows(2).all(|w| (&w[0].name, w[0].card_id) < (&w[1].name, w[1].card_id)));
    let c = card_info(105202).unwrap();
    assert_eq!((c.chara_id, &*c.name, c.unique_skill), (1052, "Haru Urara", 110521));
    let mut h = new_horse(&race, 105201);
    assert_eq!((h.chara_id, h.running_style, h.proper_ground), (1052, 3, [1, 7]));
    h.skills.insert(0, SkillInput { skill_id: 200331, level: 1 });
    h.skills[1].level = 5;
    set_card(&mut h, 105202);
    assert_eq!((h.card_id, h.skills.clone()), (105202, vec![SkillInput { skill_id: 200331, level: 1 }, SkillInput { skill_id: 110521, level: 5 }]));
    // Already owning the new card's unique: the old one goes, nothing is duplicated.
    h.skills.push(SkillInput { skill_id: 100521, level: 3 });
    set_card(&mut h, 105201);
    assert_eq!(h.skills, vec![SkillInput { skill_id: 200331, level: 1 }, SkillInput { skill_id: 100521, level: 3 }]);
    for n in [2, 18] {
        race.input.horses = cs.iter().cycle().take(n).map(|c| new_horse(&race, c.card_id)).collect();
        let run = run_once(&race, &race.input);
        assert_eq!(run.horses.len(), n);
        assert!(run.horses.iter().all(|h| h.finish_time > 60.0 && h.finish_time < 200.0)); // default course: Tokyo dirt 1600m (~96 s)
        // Skill effects end where the sim stopped them: after they start, by the goal; timed ones cover some ground.
        assert!(run.activations.iter().all(|a| a.end >= a.distance && a.end <= run.goal && a.end_time >= a.time));
        assert!(run.activations.iter().any(|a| !a.passive && a.end > a.distance + 10.0));
    }
    let mut pop: Vec<i32> = custom_popularity(&race.input).horses.iter().map(|h| h.popularity).collect();
    pop.sort();
    assert_eq!(pop, (1..=18).collect::<Vec<_>>());
    // Off-course instance: generic title; set_course picks a G1 back.
    let mut input = race.input.clone();
    input.course_set_id = 10101;
    assert!(race_title(&race, &input).ends_with("m"));
    set_course(&race, &mut input, 10611);
    assert_eq!(race_title(&race, &input), "February Stakes");

    let cs = courses(&race);
    assert!(cs.len() > 50 && cs.iter().any(|c| c.id == 10606));
    let v = course_view(&race, 10606);
    assert_eq!((v.distance, v.final_leg_start), (2400.0, 1600.0));
    assert_eq!(v.phases, [0.0, 400.0, 1600.0, 2000.0]);
    let inside = |a: f32, b: f32| 0.0 <= a && a < b && b <= v.distance;
    assert!(!v.corners.is_empty() && v.corners.iter().chain(&v.straights).all(|s| inside(s.start, s.end)));
    assert!(!v.slopes.is_empty() && v.slopes.iter().all(|s| inside(s.start, s.end) && s.grade != 0.0));
    assert_eq!((v.elevation.len(), v.elevation[0]), (481, 0.0));
    // Tokyo: the climb on the home straight.
    assert!(v.elevation.iter().copied().fold(f32::MIN, f32::max) - v.elevation.iter().copied().fold(f32::MAX, f32::min) > 1.0);

    let w = Work::default();
    let cands = [200331, 100521, 201352]; // Professor of Curvature, Urara's unique (owned), Hydrate
    let g = skill_gains(&race, &new_race().input, None, 0, &cands, false, 8, &w).0;
    assert_eq!(w.done.load(Relaxed), 24);
    // Muted baseline: a skill that never activates changes nothing.
    assert!(g.iter().filter(|x| x.rate == 0.0).all(|x| x.samples.iter().all(|&v| v == 0.0)));
    assert!(g.len() == 3 && g.iter().all(|x| x.samples.len() == 8 && (0.0..=1.0).contains(&x.rate)));
    assert!(g.windows(2).all(|w| w[0].lengths.mean >= w[1].lengths.mean) && g.iter().all(|x| x.replaces.is_none()));
    // Same-group versions (○ ↔ ◎, white ↔ gold) are measured in place of the owned one, both ways; other groups
    // (Right-Handed Demon) and owned skills aren't.
    let swaps = |owned: &[i32], cands: &[i32]| {
        let mut inp = new_race().input;
        inp.horses[0].skills = owned.iter().map(|&skill_id| SkillInput { skill_id, level: 1 }).collect();
        let g = skill_gains(&race, &inp, None, 0, cands, false, 2, &w).0;
        let get = |id| g.iter().find(|x| x.skill_id == id).unwrap();
        cands.iter().map(|&id| get(id).replaces.map(|old| (old, get(id).upgrade))).collect::<Vec<_>>()
    };
    // Left-Handed ○, Sprint Corners ○, Corner Adept ○ owned
    let owned = [200022, 200972, 200332];
    // Left-Handed ◎, Sprint Corners ◎, Professor of Curvature, Right-Handed Demon, Corner Adept ○ (owned)
    let up = swaps(&owned, &[200021, 200971, 200331, 200014, 200332]);
    assert_eq!(up, [Some((200022, true)), Some((200972, true)), Some((200332, true)), None, None]);
    // Left-Handed ◎, Sprint Corners ◎, Professor of Curvature owned; their ○ versions are downgrades.
    let down = swaps(&[200021, 200971, 200331], &owned);
    assert_eq!(down, [Some((200021, false)), Some((200971, false)), Some((200331, false))]);
    // Left-Handed × owned: ○ is the upgrade.
    assert_eq!(swaps(&[200023], &[200022]), [Some((200023, true))]);
    w.cancel.store(true, Relaxed);
    assert!(skill_gains(&race, &race.input, None, 0, &cands, false, 8, &w).0.is_empty());

    // NPC lobby: the measured uma at gate 5 among 8 mob NPCs (no chara, costume or unique); the front-heavy end has 3
    // Runaways, which only have the Runaway skill.
    let npcs = NpcSetup::default();
    let front = NpcSetup { counts: LOBBIES[LOBBIES.len() - 1].1, ..npcs.clone() };
    let (f, i) = npc_field(&race, &new_race().input, 0, true, &front, FIELD_MIN);
    assert_eq!((f.horses.len(), i, f.horses[i].card_id), (FIELD_MIN, 4, 105201));
    assert_eq!(f.horses.iter().filter(|h| runaway(&race, h)).count(), 3);
    let mobs = |v: &[HorseInput]| v.iter().filter(|h| h.mob_id != 0).map(|h| h.mob_id).collect::<std::collections::HashSet<_>>().len();
    assert_eq!(mobs(&f.horses), FIELD_MIN - 1);
    assert!(f.horses.iter().filter(|h| h.mob_id != 0).all(|h| h.chara_id == 0 && h.card_id == 0 && h.skills.len() == runaway(&race, h) as usize));
    // Skillsets: on all NPCs plus their style's, each once.
    let sets = NpcSetup { skills: vec![200331], by_style: [vec![], vec![200431, 200331], vec![], vec![], vec![]], ..npcs.clone() };
    let (f2, _) = npc_field(&race, &new_race().input, 0, true, &sets, FIELD_MIN);
    let ids_of = |style: i32| f2.horses.iter().find(|h| h.mob_id != 0 && h.running_style == style).map(|h| h.skills.iter().map(|k| k.skill_id).collect::<Vec<_>>());
    assert_eq!((ids_of(1), ids_of(2)), (Some(vec![200331, 200431]), Some(vec![200331])));
    // Top-up: a 9-uma field stays as is, a 2-uma one gets 7 NPCs after it.
    let ids = |v: &[HorseInput]| v.iter().map(|h| (h.card_id, h.mob_id)).collect::<Vec<_>>();
    assert_eq!(ids(&npc_field(&race, &f, 2, false, &npcs, FIELD_MIN).0.horses), ids(&f.horses));
    let two = RaceInput { horses: f.horses[3..5].to_vec(), ..f.clone() };
    let (t, j) = npc_field(&race, &two, 1, false, &npcs, FIELD_MIN);
    assert_eq!((t.horses.len(), j, ids(&t.horses[..2])), (FIELD_MIN, 1, ids(&two.horses)));
    // A full 18 field: 17 distinct mob NPCs, the lobby mix repeated, the uma at the middle gate.
    let (big, k) = npc_field(&race, &new_race().input, 0, true, &npcs, 18);
    assert_eq!((big.horses.len(), k, big.horses[k].card_id, mobs(&big.horses)), (18, 8, 105201, 17));
    assert_eq!(lobby_styles(LOBBIES[2].1, 10), [1, 2, 3, 4, 1, 2, 3, 4, 1, 2]);
    assert_eq!(lobby_counts(LOBBIES[2].1, 9), [0, 3, 2, 2, 2]);
    assert!(lobby_styles([0; 5], 3).is_empty());
    // NPCs keep a full spurt on the longest course.
    let mut long = new_race().input;
    set_course(&race, &mut long, cs_long(&race));
    let (f, _) = npc_field(&race, &long, 0, true, &npcs, FIELD_MIN);
    for s in seeds(1, 4) {
        let run = run_once(&race, &RaceInput { random_seed: s, ..f.clone() });
        assert!(f.horses.iter().zip(&run.horses).all(|(h, r)| h.viewer_id != 0 || r.full_spurt), "seed {s}");
        // HP along the course ends at the goal HP; a full spurt needs some HP, less than the start's.
        assert!(run.horses.iter().all(|r| (r.hp_by_progress[100] - r.hp_at_goal).abs() < 1.0 && r.spurt_need_hp > 0.0 && r.spurt_need_hp < r.hp_by_progress[0]));
    }
}

/// The longest turf course.
fn cs_long(race: &Race) -> i32 {
    courses(race).iter().filter(|c| c.surface == 1).max_by_key(|c| c.distance).unwrap().id
}

#[test]
fn skill_filters() {
    let race = new_race();
    let all = all_skills(&race);
    let get = |id: i32| all.iter().find(|s| s.id == id).unwrap().clone();
    let lead = get(200531); // Taking the Lead: running_style==1&phase==0, accel
    assert_eq!((lead.effects.clone(), lead.tags.clone()), (vec!["Acceleration"], vec!["Front", "Early race"]));
    assert_eq!(get(201352).effects, vec!["Recovery"]); // Hydrate
    assert_eq!(get(200851).effects, vec!["Debuff"]); // Hesitant Front Runners
    assert_eq!(get(200771).effects, vec!["Debuff", "Stamina drain"]); // Trick (Front)
    assert_eq!(get(200431).effects, vec!["Start"]); // Concentration
    // phase==1&corner==0
    assert_eq!(all.iter().find(|s| s.name == "Breath of Fresh Air").unwrap().tags, vec!["Mid race", "Straight"]);
    let (u, inh) = (get(100521), get(900521));
    assert_eq!((u.owner_card, u.inherited, inh.owner_card, inh.inherited), (Some(105201), false, Some(105201), true));
    let ev = get(100101111); // Gluttonous Ruler, Special Week's Gourmand evolved at rank 3
    assert_eq!((ev.kind(), ev.owner_card, ev.is_unique()), (Rarity::Evolved, Some(100101), false));
    assert_eq!(skill_info(200531), lead);
    assert!(all.iter().all(|s| s.effects.iter().all(|e| SKILL_EFFECTS.contains(e)) && s.tags.iter().all(|t| SKILL_TAGS.contains(t))));
    assert_eq!(skill_info(10071).name, "Warning Shot!");
    assert_eq!(skill_info(-1).name, "Skill -1");
}

/// Every listed course runs a 1-horse race.
#[test]
#[ignore]
fn all_courses() {
    let race = new_race();
    for c in courses(&race) {
        let mut input = race.input.clone();
        set_course(&race, &mut input, c.id);
        let r = run_once(&race, &input);
        let v = course_view(&race, c.id);
        assert!(r.horses[0].finish_time > 0.0 && v.elevation.len() > 1, "{c:?}");
        println!("{} {} {} {}m {} corners {} straights {} slopes, elevation {:.1}..{:.1} m", c.id, race_title(&race, &input), c.track, c.distance, v.corners.len(), v.straights.len(), v.slopes.len(),
            v.elevation.iter().copied().fold(f32::MAX, f32::min), v.elevation.iter().copied().fold(f32::MIN, f32::max));
    }
}

#[test]
fn horseact_lookup() {
    assert_eq!(expand_env("%USERPROFILE%\\Documents"), format!("{}\\Documents", std::env::var("USERPROFILE").unwrap()));
    assert_eq!(expand_env("a%NO_SUCH_VAR_X%b"), "a%NO_SUCH_VAR_X%b");
}

#[test]
fn skill_outcomes() {
    assert_eq!(term_text("running_style==1"), "Front");
    assert_eq!(term_text("phase>=2"), "Late race or later");
    assert_eq!(term_text("running_style_count_oikomi_otherself>=1"), "Other End ≥1");
    assert_eq!(term_text("order_rate<=50"), "Order 1st-5th");
    assert_eq!(term_text("mystery_key==3"), "mystery_key==3");
    // Bounds on one keyword merge; order rates become places in a 9-uma field (the sim's rounding).
    let g = condition_groups("is_finalcorner==1&order_rate>=40&order_rate<=75&is_overtake==1@phase==3&order>1");
    assert_eq!(g, ["Final corner or later + order 4th-7th + overtaking", "Last spurt + order 2nd-9th"]);
    assert_eq!(term_text("remain_distance<=401&remain_distance>=399"), "399-401m left");
}

#[test]
fn veterans() {
    let row = r#"[{"trained_chara_id":7,"card_id":105201,"speed":1148,"stamina":600,"power":800,"guts":400,"wiz":900,
        "running_style":3,"proper_distance_short":5,"proper_distance_mile":6,"proper_distance_middle":4,"proper_distance_long":2,
        "proper_running_style_nige":1,"proper_running_style_senko":3,"proper_running_style_sashi":7,"proper_running_style_oikomi":6,
        "proper_ground_turf":1,"proper_ground_dirt":8,"skill_array":[{"skill_id":100521,"level":3}],"rarity":3,"talent_level":3,
        "rank":14,"rank_score":13445,"fans":165394,"wins":12,"create_time":"2026-10-11 17:13:40","extra":null}]"#;
    let v = &parse_veterans(row.as_bytes()).unwrap()[0];
    assert_eq!((v.id, v.rating, v.horse.chara_id, v.horse.pow, v.horse.proper_ground, v.horse.final_grade), (7, 13445, 1052, 800, [1, 8], 14));
    assert_eq!(v.horse.skills, vec![SkillInput { skill_id: 100521, level: 3 }]);
    let labels: Vec<String> = [1, 2, 14, 18, 19, 20, 28, 29, 89].map(rank_label).into();
    assert_eq!(labels, ["G", "G+", "A+", "SS+", "UG", "UG1", "UG9", "UF", "US"]);
    let stats: Vec<String> = [0, 399, 400, 1099, 1100, 1200, 1201, 1234, 1999].map(|x| rank_label(stat_rank(x))).into();
    assert_eq!(stats, ["G", "D+", "C", "S", "SS", "SS+", "UG", "UG3", "US9"]);
}

#[test]
fn cm_from_save() {
    let id = |course, date| cm_of_save(course, date).map(|p| p.id);
    // Taurus Cup ran twice on Tokyo 2400m (CM 1 and CM 13): the save date picks the round.
    assert_eq!((id(10606, "2025-09-01"), id(10606, "2026-05-20")), (Some(1), Some(13)));
    assert_eq!((id(11103, "2026-08-14"), id(10606, "2025-01-01")), (Some(17), None));
}

#[test]
fn change_uma() {
    let race = new_race();
    let cs = cards();
    let a = &cs[0];
    let b = cs.iter().find(|c| c.chara_id != a.chara_id).unwrap();
    let mut h = new_horse(&race, a.card_id);
    h.proper_ground = [1, 1];
    h.speed = 1500;
    // A costume of the same uma keeps edited aptitudes; another uma brings its own. Stats stay either way.
    if let Some(a2) = cs.iter().find(|c| c.chara_id == a.chara_id && c.card_id != a.card_id) {
        set_card(&mut h, a2.card_id);
        assert_eq!(h.proper_ground, [1, 1]);
    }
    set_card(&mut h, b.card_id);
    let fresh = new_horse(&race, b.card_id);
    assert_eq!((h.chara_id, h.proper_ground, h.proper_distance, h.running_style), (b.chara_id, fresh.proper_ground, fresh.proper_distance, fresh.running_style));
    assert_eq!(h.speed, 1500);
}

#[test]
fn blob_sha_matches_git() {
    // `printf 'hello\n' | git hash-object --stdin`
    assert_eq!(blob_sha(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
}

#[test]
fn stamina_debuffs() {
    let race = new_race();
    let mut input = race.input.clone();
    // Urara (Late Surger) and an uma with Subdued Late Surgers (drains a Late Surger's HP early in the race).
    let mut owner = new_horse(&race, cards()[0].card_id);
    owner.skills.push(SkillInput { skill_id: 200891, level: 1 });
    input.horses = vec![new_horse(&race, 105201), owner];
    assert!(drains_hp(&race, 200891) && !drains_hp(&race, 200331));
    // A teammate's debuff can't hit her: not measured.
    let mut team = input.clone();
    (team.horses[0].team_id, team.horses[1].team_id) = (1, 1);
    assert!(field_debuffs(&race, &team, 0).is_empty());
    team.horses[1].team_id = 2;
    assert_eq!(field_debuffs(&race, &team, 0), vec![(1, 200891)]);
    let st = stamina(&race, &input, None, 0, &seeds(1, 8), true, &Work::default());
    assert_eq!((st.loss.len(), st.stats.times.len(), st.debuffs.len()), (8, 8, 1));
    let d = &st.debuffs[0];
    assert_eq!((d.owner, d.skill_id), (1, 200891));
    // Hits only when it activates; when it hits it takes HP, once per hit.
    assert!(d.hit_rate > 0.0 && d.hit_rate <= d.rate && d.hp_lost > 0.0 && d.hit_at.len() == (d.hit_rate * 8.0).round() as usize);
    assert!(st.all_muted.is_some() && (0.0..=1.0).contains(&st.full_at_max));
    // Low stamina on the longest course: it costs lengths, and max stamina spurts more often.
    set_course(&race, &mut input, cs_long(&race));
    input.horses[0].stamina = 400;
    let st = stamina(&race, &input, None, 0, &seeds(1, 8), true, &Work::default());
    // Per seed it's noisy (the runs diverge, and with them later RNG draws); on average it costs.
    assert!(st.loss.iter().map(|x| x.0).sum::<f32>() < -0.5 && st.full_at_max > st.stats.full_spurt_rate);
}

#[test]
fn wit_mechanics() {
    let race = new_race();
    let mut input = race.input.clone();
    input.horses = vec![new_horse(&race, 105201), new_horse(&race, cards()[0].card_id)];
    input.horses[0].wiz = 1200;
    // The same Wit as the old one: nothing changes.
    let w = wit(&race, &input, None, 0, 1200, &seeds(1, 4), &Work::default());
    assert_eq!(w.rows.len(), WIT_MECHANICS.len());
    assert!(w.rows.iter().chain([&w.all]).all(|r| r.len() == 4) && w.rows.iter().flatten().chain(&w.all).all(|p| p.gain == 0.0 && p.new == p.old));
    // 1200 vs 200: the section rolls move every race, and all at once costs the old Wit lengths on average.
    let w = wit(&race, &input, None, 0, 200, &seeds(1, 16), &Work::default());
    let sections = uma_race_sim::api::wiz_mechanic::SECTIONS.trailing_zeros() as usize;
    assert!(w.rows[sections].iter().all(|p| p.gain != 0.0));
    assert!(w.all.iter().map(|p| p.gain).sum::<f32>() > 0.0);
    // Every row starts from the same baseline race.
    assert!(w.rows.iter().chain([&w.all]).all(|r| r.iter().zip(&w.all).all(|(p, q)| p.old == q.old)));
}

#[test]
fn other_mechanics() {
    let race = new_race();
    let mut input = race.input.clone();
    input.horses = vec![new_horse(&race, 105201), new_horse(&race, cards()[0].card_id)];
    // Power 1000: nothing to conserve, so muting it changes nothing.
    input.horses[0].pow = 1000;
    let m = mechanics(&race, &input, None, 0, &seeds(1, 4), &Work::default());
    assert_eq!(m.len(), MECHANICS.len());
    assert!(m.iter().flatten().all(|p| p.gain == 0.0 && p.new == p.old));
    // Power 1600: the boost is released (never when muted), and it gains lengths on average.
    input.horses[0].pow = 1600;
    let m = mechanics(&race, &input, None, 0, &seeds(1, 16), &Work::default());
    assert!(m[0].iter().any(|p| p.new.conserve > 0.0) && m[0].iter().all(|p| p.old.conserve == 0.0));
    assert!(m[0].iter().map(|p| p.gain).sum::<f32>() > 0.0);
}

/// Fingerprint of `skill_gains` (every non-unique candidate that can activate, 16 seeds, NPC field, two courses, with
/// owned ○ skills so swaps are covered): one line per skill, samples as f32 bits. Written to `$GAINS_FP`; diff two
/// files to check a speed-up changed nothing.
#[test]
#[ignore]
fn gains_fingerprint() {
    let race = new_race();
    let mut out = String::new();
    for course in [race.input.course_set_id, cs_long(&race)] {
        let mut input = race.input.clone();
        set_course(&race, &mut input, course);
        // Corner Adept ○, Left-Handed ○, Right-Handed ○
        input.horses[0].skills.extend([200332, 200022, 200012].map(|skill_id| SkillInput { skill_id, level: 1 }));
        let (input, i) = npc_field(&race, &input, 0, true, &NpcSetup::default(), FIELD_MIN);
        let ids: Vec<i32> = all_skills(&race).iter().filter(|k| !k.is_unique()).map(|k| k.id).collect();
        let cands = can_activate(&race, &input, i, ids);
        let w = Work::default();
        let t = std::time::Instant::now();
        let mut g = skill_gains(&race, &input, None, i, &cands, false, 16, &w).0;
        println!("course {course}: {} skills in {:.1?}", g.len(), t.elapsed());
        g.sort_by_key(|x| x.skill_id);
        for x in g {
            let bits: Vec<String> = x.samples.iter().map(|v| format!("{:08x}", v.to_bits())).collect();
            out += &format!("{course} {} {:?} {} {}\n", x.skill_id, x.replaces, x.rate, bits.join(" "));
        }
    }
    std::fs::write(std::env::var("GAINS_FP").expect("GAINS_FP"), out).unwrap();
}

/// Fingerprint and timing of the shared-run measurements: `skill_gains` of owned skills (All skills, Blank, and a
/// list mixing owned, unowned and upgrade candidates) and `stamina` in debuff fields, on two courses. Every result
/// `{:?}` (f32 Debug round-trips exactly), written to `$OPT_FP`; diff two files to check a speed-up changed nothing.
#[test]
#[ignore]
fn shared_run_fingerprint() {
    let race = new_race();
    let mut out = String::new();
    let mut time = |label: String, f: &mut dyn FnMut() -> String| {
        let t = std::time::Instant::now();
        let s = f();
        println!("{label}: {:.2?}", t.elapsed());
        out += &format!("== {label}\n{s}\n");
    };
    // The ones that hit her (a Late Surger) first: the 4-debuff field is a realistic CM one.
    let hit = [200901, 200891, 200771, 201441];
    let rest = all_skills(&race).iter().filter(|k| !k.is_unique() && drains_hp(&race, k.id) && !hit.contains(&k.id)).map(|k| k.id).collect::<Vec<_>>();
    let drains: Vec<i32> = hit.into_iter().chain(rest).collect();
    for course in [race.input.course_set_id, cs_long(&race)] {
        let mut input = race.input.clone();
        set_course(&race, &mut input, course);
        let (field, i) = npc_field(&race, &input, 0, true, &NpcSetup::default(), FIELD_MIN);
        let ids: Vec<i32> = all_skills(&race).iter().filter(|k| !k.is_unique()).map(|k| k.id).collect();
        let able = can_activate(&race, &field, i, ids);
        // 10 owned skills that can activate here, spread over the list.
        let mut owned = field.clone();
        owned.horses[i].skills.extend(able.iter().step_by(able.len() / 10).take(10).map(|&skill_id| SkillInput { skill_id, level: 1 }));
        let cur: Vec<i32> = owned.horses[i].skills.iter().map(|s| s.skill_id).collect();
        for blank in [false, true] {
            time(format!("course {course} gains owned={} blank={blank}", cur.len()), &mut || format!("{:?}", skill_gains(&race, &owned, None, i, &cur, blank, 64, &Work::default())));
        }
        // Owned, unowned and an upgrade (Corner Adept ◎ while owning ○) together.
        let mut mixed = owned.clone();
        if !cur.contains(&200332) {
            mixed.horses[i].skills.push(SkillInput { skill_id: 200332, level: 1 });
        }
        let cands: Vec<i32> = cur.iter().copied().take(4).chain([200331, 201352]).collect();
        time(format!("course {course} gains mixed"), &mut || format!("{:?}", skill_gains(&race, &mixed, None, i, &cands, false, 16, &Work::default())));
        for k in [4, drains.len()] {
            let mut f = field.clone();
            let npcs: Vec<usize> = (0..f.horses.len()).filter(|&h| h != i).collect();
            for (j, &id) in drains.iter().take(k).enumerate() {
                f.horses[npcs[j % npcs.len()]].skills.push(SkillInput { skill_id: id, level: 1 });
            }
            time(format!("course {course} stamina debuffs={k}"), &mut || {
                let st = stamina(&race, &f, None, i, &seeds(7, 128), true, &Work::default());
                let hits: Vec<String> = st.debuffs.iter().map(|d| format!("{}:{:.2}", d.skill_id, d.hit_rate)).collect();
                println!("  hit rates {}", hits.join(" "));
                format!("{st:?}")
            });
        }
        time(format!("course {course} stamina no debuffs"), &mut || format!("{:?}", stamina(&race, &field, None, i, &seeds(7, 128), false, &Work::default())));
    }
    std::fs::write(std::env::var("OPT_FP").expect("OPT_FP"), out).unwrap();
}

/// Batch runs draw gates uniformly; a drawn run is the field entered in drawn order, read back in field order; a
/// forked run still matches the full one.
#[test]
fn gate_draw() {
    let mut seen = [[0u32; 9]; 9];
    for s in seeds(3, 9000) {
        let o = gate_order(s, 9);
        assert_eq!({ let mut v = o.clone(); v.sort(); v }, (0..9).collect::<Vec<_>>());
        o.iter().enumerate().for_each(|(g, &u)| seen[u][g] += 1);
    }
    assert!(seen.iter().flatten().all(|&k| (850..1150).contains(&k)), "{seen:?}");
    let race = new_race();
    let npcs = NpcSetup { skills: vec![200331, 200771], ..NpcSetup::default() };
    let (mut f, i) = npc_field(&race, &race.input, 0, true, &npcs, FIELD_MIN);
    // Distinct stat totals: popularity doesn't depend on the order.
    f.horses.iter_mut().enumerate().for_each(|(k, h)| h.speed += 7 * k as i32);
    let d = sim_input(&race, &f, true);
    assert_ne!(d.order, (0..FIELD_MIN).collect::<Vec<_>>());
    let (drawn, fixed) = (run_drawn(&race, &f), run_once(&race, &d.input));
    for (g, &u) in d.order.iter().enumerate() {
        assert_eq!(drawn.horses[u], fixed.horses[g]);
        assert_eq!(drawn.out.frames[40].horses[u], { let mut h = fixed.out.frames[40].horses[g]; h.block_front_horse_index = (h.block_front_horse_index >= 0).then(|| d.order[h.block_front_horse_index as usize] as i8).unwrap_or(-1); h });
    }
    let gate_of = |u: usize| d.order.iter().position(|&x| x == u).unwrap();
    assert_eq!(drawn.activations.len(), fixed.activations.len());
    assert!(drawn.activations.iter().any(|a| a.targets != 0));
    for a in &drawn.activations {
        let t = (0..FIELD_MIN).filter(|&u| a.targets >> u & 1 == 1).fold(0u32, |m, u| m | 1 << gate_of(u));
        assert!(fixed.activations.contains(&Activation { horse: gate_of(a.horse), targets: t, ..a.clone() }), "{a:?}");
    }
    // Resuming the same input from a fork = the full drawn run.
    let id = f.horses[i].skills[0].skill_id;
    let (b, forks) = run_forking(&race, &d, &[vec![(i, id)]]);
    assert_eq!(b.horses, drawn.horses);
    assert_eq!(resume(forks.into_iter().next().flatten().expect("her unique activated"), &d).horses, drawn.horses);
}

/// A skill only the drawn gate rules out: its wit losses stay wit losses (the gate might have allowed it). Gate and
/// post skills are green (no wit roll) except the luck one.
#[test]
fn gate_skill_outcomes() {
    let race = new_race();
    let (mut f, i) = npc_field(&race, &race.input, 0, true, &NpcSetup::default(), FIELD_MIN);
    f.horses[i].wiz = 300;
    f.horses[i].skills.push(SkillInput { skill_id: 201562, level: 1 }); // random_lot==50&post_number==7
    let b = run_batch(&race, &f, None, &seeds(1, 200), true, &Work::default());
    let o = b.horses[i].skills.iter().find(|k| k.skill_id == 201562).unwrap().outcomes;
    let (wit, cant) = (o[OutcomeKind::WitCheck as usize], o[OutcomeKind::CantHere as usize]);
    assert!(wit > 0.1 && cant > 0.4, "{o:?}");
}


#[test]
fn dense_frames_and_track() {
    let mut race = new_race();
    race.input.horses = cards().iter().take(9).map(|c| new_horse(&race, c.card_id)).collect();
    let (a, b) = (run_once(&race, &race.input), run_once_dense(&race, &race.input));
    // Recording every step changes only the frames: the same race, the replay cadence's frames among them. Activation
    // distances, interpolated from frames, move by mm.
    assert_eq!((&a.out.results, &a.out.events), (&b.out.results, &b.out.events));
    assert!(a.activations.iter().zip(&b.activations).all(|(x, y)| x.time == y.time && (x.distance - y.distance).abs() < 0.05));
    assert!(b.out.frames.windows(2).all(|w| w[1].time - w[0].time < 0.07) && a.out.frames.windows(2).any(|w| w[1].time - w[0].time > 0.9));
    assert!(a.out.frames.iter().all(|f| b.out.frames.contains(f)));
    let f = &b.out.frames[200];
    assert_eq!(horses_at(&b.out.frames, f.time), f.horses);
    let t = track(&race, &race.input);
    assert_eq!(t.goal, 1600.0); // Tokyo dirt 1600m
    assert!(t.width > 0.5 && t.metre > 0.5 && t.loop_span.is_some());
    // 100 m of lane 0 is ~100 m of world, the outer rail `width` lanes out.
    let (p, q) = (t.at(500.0, 0.0), t.at(600.0, 0.0));
    let len = (p.0 - q.0).hypot(p.1 - q.1) / t.metre;
    assert!((len - 100.0).abs() < 1.0, "{len}");
    let o = t.at(500.0, t.width);
    assert!(((p.0 - o.0).hypot(p.1 - o.1) - t.width * 11.25).abs() < 0.01);
}

/// Every save in a folder loads and replays bit-exact: `UMA_SAVES=<dir> cargo test --release saves_match_replay -- --ignored`.
#[test]
#[ignore]
fn saves_match_replay() {
    let dir = std::env::var("UMA_SAVES").expect("UMA_SAVES");
    let saves: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    let bad: Vec<String> = saves
        .iter()
        .filter_map(|p| match load_race(p) {
            Err(e) => Some(e),
            Ok(race) => verify_against_server(&race, &run_once(&race, &race.input)).map(|d| format!("{}: {d}", p.display())),
        })
        .collect();
    assert!(bad.is_empty(), "{} of {} saves differ:\n{}", bad.len(), saves.len(), bad.join("\n"));
}

#[test]
fn skill_versions() {
    let race = new_race();
    let g = |id| version_group(&race, id);
    // Mr. C.B. [Clear Bliss]: Straightaway Spurt (white) -> Encroaching Shadow (gold) -> Spring from the Earth (evolved)
    assert!(g(200641) != 0 && g(200642) == g(200641) && g(105701211) == g(200641));
    assert_ne!(g(105701111), g(200641)); // Soaring Steps evolves Beautiful Form instead
    // In Body and Mind evolves on several cards: the uma's own card's version first.
    let evos = evolutions(200511, 100101);
    assert!(evos.len() > 1 && evos[0] == (100101211, 100101) && evos.iter().all(|&(id, _)| names().skill_evolve[&id].2 == 200511));
}
