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

// The turn: eight cards that stand for the 49, by what they do to the board. Every decision there is kept short: for each hand, in the order of
// "hands", one digit for each action (tenths of the time) and one letter for what the action gives up against the best one (a = nothing, then 1% of the pot a step)
fn turns(flop: &[u8]) -> Vec<(&'static str, u8)> {
    let (mut r, mut s) = (flop.iter().map(|c| c >> 2).collect::<Vec<_>>(), [0; 4]); r.sort(); for c in flop { s[(c & 3) as usize] += 1; }
    let used = |c: u8| flop.contains(&c); let two = (0..4u8).find(|&x| s[x as usize] == 2 || s[x as usize] == 3); let dull = (0..4u8).rev().find(|&x| Some(x) != two).unwrap();
    let run = |c: u8| { let m = r.iter().fold(1u32 << (c >> 2), |a, x| a | 1 << x); let w = m << 1 | (m >> 12 & 1); (0..10).map(|i| (w >> i & 31).count_ones()).max().unwrap() };
    let mut o: Vec<(&'static str, u8)> = vec![]; let mut add = |n, c: Option<u8>| if let Some(c) = c { if !o.iter().any(|x: &(&str, u8)| x.1 == c) { o.push((n, c)); } };
    let rank = |x: u8, su: u8| Some(x * 4 + su).filter(|&c| !used(c)).or_else(|| (0..4).map(|q| x * 4 + q).find(|&c| !used(c)));
    add("top pairs", rank(r[2], dull)); add("bottom pairs", rank(r[0], dull));
    if let Some(f) = two { add("flush, high", (0..13).rev().map(|x| x * 4 + f).find(|&c| !used(c))); add("flush, low", (0..13).map(|x| x * 4 + f).find(|&c| !used(c) && !r.contains(&(c >> 2)))); }
    let plain = |x: u8| if r.contains(&x) { None } else { Some(x * 4 + dull) };
    add("over", (r[2] + 1..13).rev().find_map(plain)); add("straight", (0..13).rev().filter_map(plain).max_by_key(|&c| (run(c), c)).filter(|&c| run(c) >= 4));
    let (blank, middle) = ((0..13).filter_map(plain).min_by_key(|&c| (run(c), c)), (5..10).filter_map(plain).min_by_key(|&c| (run(c), c))); add("blank", blank); add("middle", middle); o
}
fn short(g: &mut PostFlopGame, line: &str, pot: f32, out: &mut Vec<String>) {
    if g.is_terminal_node() || g.is_chance_node() { return; }
    g.cache_normalized_weights(); let p = g.current_player(); let n = g.private_cards(p).len(); let acts: Vec<String> = g.available_actions().iter().map(|a| format!("\"{:?}\"", a)).collect(); let k = acts.len();
    let (st, ev) = (g.strategy(), g.expected_values_detail(p)); let w = g.normalized_weights(p).to_vec(); let mut h = String::with_capacity(n * k * 2);
    let mut all = vec![0f32; k]; let mut tot = 0.0;
    for i in 0..n { if w[i] <= 0.0005 { h.push('.'); continue; } let b = (0..k).map(|a| ev[a * n + i]).fold(f32::MIN, f32::max); tot += w[i];
        for a in 0..k { let s = st[a * n + i]; all[a] += w[i] * s; h.push((b'0' + (s * 9.0).round() as u8) as char); h.push((b'a' + ((b - ev[a * n + i]) / pot * 100.0).round().clamp(0.0, 25.0) as u8) as char); } }
    if tot <= 0.0 { return; } let f: Vec<String> = all.iter().map(|x| format!("{:.1}", 100.0 * x / tot)).collect();
    out.push(format!("{{\"line\":\"{}\",\"p\":{},\"acts\":[{}],\"pct\":[{}],\"h\":\"{}\"}}", line, p, acts.join(","), f.join(","), h));
}
fn turn_part(g: &mut PostFlopGame, flop: &[u8], pot: i32, small: &mut Vec<String>) {
    for f in 0..g_actions(g, &[0]) { // the second player checks back, or bets and is called
        let path: Vec<usize> = if f == 0 { vec![0, 0] } else { vec![0, f, 1] };
        go(g, &path); if !g.is_chance_node() { continue; }
        let mut base = path.clone(); base.push(0); let put = g.total_bet_amount(); let now = (pot + put[0] + put[1]) as f32; let at = path.len();
        for (name, c) in turns(flop) { base[at] = c as usize; let tag = format!("{}|{}|{}", if f == 0 { "x-x".to_string() } else { format!("x-{}-c", f) }, card_to_string(c).unwrap(), name);
            go(g, &base); short(g, &format!("{}|", tag), now, small); let k = g.available_actions().len();
            for a in 0..k { let mut q = base.clone(); q.push(a); go(g, &q); short(g, &format!("{}|{}", tag, a), now, small);
                if a == 0 && !g.is_terminal_node() && !g.is_chance_node() { for b in 1..g.available_actions().len() { q.push(b); go(g, &q); short(g, &format!("{}|0-{}", tag, b), now, small); q.pop(); } } } } }
    g.back_to_root();
}
fn go(g: &mut PostFlopGame, path: &[usize]) { g.back_to_root(); for &a in path { if g.is_terminal_node() { return; } g.play(a); } }
fn g_actions(g: &mut PostFlopGame, path: &[usize]) -> usize { go(g, path); g.available_actions().len() }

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
        let mut tr: Vec<String> = vec![]; let flop = flop_from_str(f[5]).unwrap(); turn_part(&mut g, &flop, pot, &mut tr);
        let names: Vec<String> = (0..2).map(|p| format!("\"{}\"", holes_to_strings(g.private_cards(p)).unwrap().join(" "))).collect();
        let s = t.elapsed().as_secs_f32();
        let text = format!("{{\"id\":\"{}\",\"flop\":\"{}\",\"pot\":{},\"stack\":{},\"left\":{:.3},\"sec\":{:.1},\"gb\":{:.2},\"nodes\":[{}],\n\"hands\":[{}],\n\"turn\":[{}]}}", f[0], f[5], pot, stack, 100.0 * ex / pot as f32, s, small as f64 / 1073741824.0, o, names.join(","), tr.join(",\n"));
        let tmp = to.with_extension("part");
        fs::File::create(&tmp).unwrap().write_all(text.as_bytes()).unwrap();
        fs::rename(&tmp, &to).unwrap();
        done += 1; longest = longest.max(s as u64 + 1);
        println!("{} left {:.2}% of the pot, {:.0} s, {:.2} GB", done, 100.0 * ex / pot as f32, s, small as f64 / 1073741824.0); // no hands, no ids: the log is public
    }
    println!("solved in this batch: {} in {} s", done, t0.elapsed().as_secs());
}
