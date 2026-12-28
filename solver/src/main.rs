// usage: flop-batch <jobs.txt> <out dir> <seconds> <done.txt: ids that are solved already> <most GB one flop may take>
// Solves flops one after another and writes one file for each as soon as it is done, so a batch that stops loses only the flop it was on,
// and the next batch goes on from there. A job line: id | first player's range | second player's range | pot | stack | flop | target % of pot
use postflop_solver::*;
use std::{fs, io::Write, path::Path, time::Instant};

fn node(g: &mut PostFlopGame, line: &str, out: &mut String) {
    g.cache_normalized_weights();
    let p = g.current_player();
    let acts: Vec<String> = g.available_actions().iter().map(|a| format!("\"{:?}\"", a)).collect();
    let cards = holes_to_strings(g.private_cards(p)).unwrap();
    let n = cards.len();
    let (st, ev) = (g.strategy(), g.expected_values_detail(p));
    let w = g.normalized_weights(p).to_vec();
    if !out.is_empty() { out.push(','); }
    out.push_str(&format!("{{\"line\":\"{}\",\"p\":{},\"acts\":[{}],\"h\":{{", line, p, acts.join(",")));
    let mut first = true;
    for i in 0..n {
        if w[i] <= 0.0005 { continue; }
        if !first { out.push(','); }
        first = false;
        let s: Vec<String> = (0..acts.len()).map(|a| format!("{:.0}", 1000.0 * st[a * n + i])).collect();
        let e: Vec<String> = (0..acts.len()).map(|a| format!("{:.0}", ev[a * n + i])).collect();
        out.push_str(&format!("\"{}\":[{:.3},[{}],[{}]]", cards[i], w[i], s.join(","), e.join(",")));
    }
    out.push_str("}}");
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (jobs, dir, sec) = (fs::read_to_string(&a[1]).unwrap(), a[2].clone(), a[3].parse::<u64>().unwrap());
    let ready: std::collections::HashSet<String> = fs::read_to_string(&a[4]).unwrap().lines().map(|x| x.trim().to_string()).collect();
    let most: f64 = a[5].parse().unwrap();
    let t0 = Instant::now();
    let (mut done, mut longest) = (0, 0u64);
    for l in jobs.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = l.split('|').map(|x| x.trim()).collect();
        let to = Path::new(&dir).join(format!("{}.json", f[0]));
        if to.exists() || ready.contains(f[0]) { continue; }
        if t0.elapsed().as_secs() + longest * 5 / 4 > sec { break; }
        let t = Instant::now();
        let (pot, stack) = (f[3].parse::<i32>().unwrap(), f[4].parse::<i32>().unwrap());
        let cc = CardConfig { range: [f[1].parse().unwrap(), f[2].parse().unwrap()], flop: flop_from_str(f[5]).unwrap(), turn: NOT_DEALT, river: NOT_DEALT };
        let b = |x: &str, r: &str| BetSizeOptions::try_from((x, r)).unwrap();
        // the first player checks the flop to the raiser: a lead is not part of this tree
        let tc = TreeConfig {
            initial_state: BoardState::Flop, starting_pot: pot, effective_stack: stack, rake_rate: 0.0, rake_cap: 0.0,
            flop_bet_sizes: [b("", "60%"), b("33%, 75%", "60%")],
            turn_bet_sizes: [b("66%", "60%"), b("66%, 130%", "60%")],
            river_bet_sizes: [b("75%", "a"), b("75%, a", "a")],
            turn_donk_sizes: None, river_donk_sizes: None,
            add_allin_threshold: 1.5, force_allin_threshold: 0.2, merging_threshold: 0.1,
        };
        let mut g = PostFlopGame::with_config(cc, ActionTree::new(tc).unwrap()).unwrap();
        let (_, small) = g.memory_usage();
        let gb = small as f64 / 1073741824.0;
        if gb > most { println!("a flop needs {:.1} GB, left out", gb); continue; }
        g.allocate_memory(true);
        let target = pot as f32 * f[6].parse::<f32>().unwrap() / 100.0;
        let ex = solve(&mut g, 400, target, false);
        let mut o = String::new();
        g.play(0); // check
        node(&mut g, "x", &mut o);
        let k = g.available_actions().len();
        for i in 1..k { g.play(i); node(&mut g, &format!("x-{}", i), &mut o); g.back_to_root(); g.play(0); }
        let s = t.elapsed().as_secs_f32();
        let text = format!("{{\"id\":\"{}\",\"flop\":\"{}\",\"pot\":{},\"stack\":{},\"left\":{:.3},\"sec\":{:.1},\"gb\":{:.2},\"nodes\":[{}]}}", f[0], f[5], pot, stack, 100.0 * ex / pot as f32, s, small as f64 / 1073741824.0, o);
        let tmp = to.with_extension("part");
        fs::File::create(&tmp).unwrap().write_all(text.as_bytes()).unwrap();
        fs::rename(&tmp, &to).unwrap();
        done += 1; longest = longest.max(s as u64 + 1);
        println!("{} left {:.2}% of the pot, {:.0} s, {:.2} GB", done, 100.0 * ex / pot as f32, s, small as f64 / 1073741824.0); // no hands, no ids: the log is public
    }
    println!("solved in this batch: {} in {} s", done, t0.elapsed().as_secs());
}
