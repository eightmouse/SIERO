//! Our damage formula against real clears: for every wiki full-auto team with a
//! clear time, the damage it really does per turn (boss HP over the turns its clear
//! took) next to what our formula says it does.
//! Usage: cargo run --release --example calibrate [-- <seconds per full-auto turn>]
use rusqlite::Connection;
use siero_core::compare::compare_raid;

fn secs(t: &str) -> Option<f64> {
    let p: Vec<f64> = t.trim().split(':').filter_map(|x| x.trim().parse().ok()).collect();
    match p.as_slice() { [m, s] => Some(m * 60.0 + s), [h, m, s] => Some(h * 3600.0 + m * 60.0 + s), _ => None }
}

fn main() {
    let turn_secs: f64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(6.0);
    let game = Connection::open("pipeline/out/game.sqlite").unwrap();
    let raids: Vec<String> = game.prepare("SELECT DISTINCT raid_id FROM reference_teams WHERE setup = 'fa' AND clear_time IS NOT NULL").unwrap()
        .query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect();
    let (mut ratios, mut agree, mut pairs) = (Vec::new(), 0u32, 0u32);
    let mut ours_vs_real = Vec::new();
    for raid in &raids {
        // total HP: each distinct enemy once, at its largest (later phases repeat the same boss)
        let hp: f64 = game.prepare("SELECT MAX(hp) FROM raid_enemies WHERE raid_id = ?1 GROUP BY name").unwrap()
            .query_map([raid], |r| r.get::<_, Option<f64>>(0)).unwrap().filter_map(|x| x.ok().flatten()).sum();
        if hp <= 0.0 { continue; }
        let Ok(report) = compare_raid(&game, raid) else { continue };
        let mut rows = Vec::new();
        let mut raid_r = Vec::new();
        for t in report.iter().filter(|t| t.setup == "fa") {
            let Some(s) = secs(&t.clear_time) else { continue };
            let real = hp / (s / turn_secs).max(1.0);
            ratios.push(t.wiki_per_turn / real);
            ours_vs_real.push(t.our_per_turn / real);
            rows.push((s, t.wiki_per_turn));
            raid_r.push(t.wiki_per_turn / real);
        }
        // does our formula rank the faster clear higher?
        for i in 0..rows.len() {
            for j in i + 1..rows.len() {
                if (rows[i].0 - rows[j].0).abs() < 1.0 { continue; }
                pairs += 1;
                if (rows[i].0 < rows[j].0) == (rows[i].1 > rows[j].1) { agree += 1; }
            }
        }
        if !raid_r.is_empty() {
            raid_r.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!("RAID {raid:40} hp {:>14.0} teams {:2} median ratio {:.3}", hp, raid_r.len(), raid_r[raid_r.len() / 2]);
        }
    }
    let q = |v: &mut Vec<f64>, f: f64| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[((v.len() - 1) as f64 * f) as usize] };
    println!("\n{} full-auto clears, assuming {turn_secs}s per turn", ratios.len());
    println!("our formula / real damage, wiki teams: p10 {:.2} · median {:.2} · p90 {:.2}", q(&mut ratios, 0.1), q(&mut ratios, 0.5), q(&mut ratios, 0.9));
    println!("our pick by our formula / wiki team's real damage: median {:.2}", q(&mut ours_vs_real, 0.5));
    println!("faster clear ranked higher: {agree}/{pairs} pairs ({:.0}%)", 100.0 * agree as f64 / pairs.max(1) as f64);
}
