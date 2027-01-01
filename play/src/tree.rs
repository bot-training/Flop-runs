// The whole hand as one tree: before the flop every seat, after it two players. Each end of a hand holds what every player's stack is worth then.
use std::collections::HashMap;
pub const F: u8 = 0; // names of actions, for reading the answers
#[derive(Clone, Debug)] pub struct Rules { pub n: usize, pub stacks: Vec<f32>, pub prizes: Vec<f32>, pub open: f32, pub sb_open: f32, pub jam_only: bool, pub limp: bool, pub three: bool, pub ante: f32, pub rake: [f32; 2], pub up: [f32; 3], pub squeeze: bool }
#[derive(Clone, Copy, Default)] pub struct Node { pub kind: u8, pub player: u8, pub street: u8, pub na: u8, pub child: [u32; 4], pub base: u32, pub who: [u8; 3], pub nw: u8 }
pub struct Tree { pub r: Rules, pub nodes: Vec<Node>, pub acts: Vec<[u8; 4]>, pub names: HashMap<u32, String>, pub lines: HashMap<u32, String>, pub pay: Vec<f32>, pub size: usize }
#[derive(Clone)] struct St { c: Vec<f32>, dead: f32, fold: u16, allin: u16, need: u16, cur: f32, lvl: u8, raiser: usize, prev: usize, flat: u8, limp: bool, line: String }
// Malmuth-Harville: what a set of stacks is worth in prizes. With no prizes given the answer is the chips themselves
pub fn icm(st: &[f32], prizes: &[f32]) -> Vec<f32> {
    if prizes.is_empty() { return st.to_vec(); }
    let n = st.len(); let p = |i: usize| *prizes.get(i).unwrap_or(&0.0) as f64;
    let live: Vec<usize> = (0..n).filter(|&i| st[i] > 1e-6).collect(); let m = live.len(); let mut out = vec![0f32; n];
    if m < n { let a = (m..n).map(p).sum::<f64>() / (n - m) as f64; for i in 0..n { if st[i] <= 1e-6 { out[i] = a as f32; } } }
    let tot: f64 = live.iter().map(|&i| st[i] as f64).sum(); let mut pr = vec![0f64; 1 << m]; pr[0] = 1.0; let mut ev = vec![0f64; m];
    for mask in 0..(1usize << m) - 1 { let q = pr[mask]; if q == 0.0 { continue; }
        let left = tot - (0..m).filter(|j| mask >> j & 1 == 1).map(|j| st[live[j]] as f64).sum::<f64>(); let place = p(mask.count_ones() as usize);
        for j in 0..m { if mask >> j & 1 == 0 { let x = q * st[live[j]] as f64 / left; ev[j] += x * place; pr[mask | 1 << j] += x; } } }
    for j in 0..m { out[live[j]] = ev[j] as f32; } out
}
impl Tree {
    pub fn new(r: Rules) -> Tree {
        let n = r.n; let mut t = Tree { r, nodes: vec![], acts: vec![], names: HashMap::new(), lines: HashMap::new(), pay: vec![], size: 0 };
        let mut c = vec![0f32; n]; c[n - 2] = 0.5f32.min(t.r.stacks[n - 2]); c[n - 1] = 1.0f32.min(t.r.stacks[n - 1] - t.r.ante);
        let s = St { c, dead: t.r.ante, fold: 0, allin: 0, need: (1 << n) - 1, cur: 1.0, lvl: 0, raiser: n - 1, prev: 99, flat: 0, limp: false, line: String::new() };
        t.pre(s, 0);
        let all: f32 = if t.r.prizes.is_empty() { t.r.stacks.iter().sum() } else { t.r.prizes.iter().take(n).sum() }; // every end of a hand shares out the same total
        for v in t.pay.chunks(n) { let x: f32 = v.iter().sum(); let e = 0.01 * all.max(1.0) / 10.0; assert!(x < all + e && x > all - t.r.rake[1] - e, "an end of a hand adds up to {} and not {}", x, all); }
        t
    }
    pub fn seat(&self, i: usize) -> &'static str { let n = self.r.n; if i == n - 1 { return "BB"; } if i == n - 2 { return "SB"; } ["BTN", "CO", "HJ", "LJ", "UTG2", "UTG1", "UTG"][n - 3 - i] }
    fn end(&mut self, s: &St, live: &[usize]) -> u32 { // the hand is over: one player left (kind 1), or the cards are shown (kind 2)
        let n = self.r.n; let base = self.pay.len() as u32; let k = live.len();
        let cases = if k == 1 { 1 } else { 3usize.pow((k * (k - 1) / 2) as u32) };
        for case in 0..cases { let mut fin: Vec<f32> = (0..n).map(|i| self.r.stacks[i] - s.c[i]).collect(); fin[n - 1] -= s.dead;
            let mut score = [0i32; 3]; if k > 1 { let mut q = case; for a in 0..k { for b in a + 1..k { match q % 3 { 0 => score[a] += 1, 2 => score[b] += 1, _ => {} } q /= 3; } } }
            // ties: with three players a tie of two shows as the same number of wins
            let mut lv: Vec<f32> = s.c.iter().cloned().filter(|&x| x > 0.0).collect(); lv.sort_by(|a, b| a.partial_cmp(b).unwrap()); lv.dedup();
            let mut prev = 0.0; let mut extra = s.dead;
            for l in lv { let pot = s.c.iter().map(|&x| (x.min(l) - prev).max(0.0)).sum::<f32>() + extra; prev = l;
                let el: Vec<usize> = (0..k).filter(|&j| s.c[live[j]] >= l - 1e-6).collect(); if el.is_empty() { extra = pot; continue; } extra = 0.0;
                let b = el.iter().map(|&j| score[j]).max().unwrap(); let w: Vec<usize> = el.into_iter().filter(|&j| score[j] == b).collect();
                for &j in &w { fin[live[j]] += pot / w.len() as f32; } }
            if extra > 0.0 { fin[live[0]] += extra; }
            // the house takes its share only from a hand that saw a flop: from what was matched, up to the cap, from the winners by their part
            if self.r.rake[0] > 0.0 && (k > 1 || s.line.contains('/')) { let mut m = s.c.clone(); m.sort_by(|a, b| b.partial_cmp(a).unwrap()); let pot = s.c.iter().map(|&x| x.min(m[1])).sum::<f32>() + s.dead; let cut = (pot * self.r.rake[0]).min(self.r.rake[1]);
                let b = (0..k).map(|j| score[j]).max().unwrap(); let w: Vec<usize> = (0..k).filter(|&j| score[j] == b).collect(); for &j in &w { fin[live[j]] -= cut / w.len() as f32; } }
            let v = icm(&fin, &self.r.prizes); self.pay.extend(v); }
        let mut who = [0u8; 3]; for (j, &p) in live.iter().enumerate() { who[j] = p as u8; }
        self.nodes.push(Node { kind: if k == 1 { 1 } else { 2 }, base, who, nw: k as u8, ..Default::default() }); self.acts.push([F; 4]); self.nodes.len() as u32 - 1
    }
    fn open_node(&mut self, player: usize, street: u8, na: usize, line: &str) -> usize {
        let id = self.nodes.len(); let h = if street == 0 { 169 } else { crate::cards::nb() };
        self.nodes.push(Node { kind: 0, player: player as u8, street, na: na as u8, base: self.size as u32, ..Default::default() }); self.acts.push([F; 4]); self.size += na * h;
        if street == 0 { self.names.insert(id as u32, line.trim().to_string()); } else { self.lines.insert(id as u32, line.trim().to_string()); } id
    }
    fn pre(&mut self, s: St, from: usize) -> u32 {
        let n = self.r.n; let live: Vec<usize> = (0..n).filter(|&i| s.fold >> i & 1 == 0).collect();
        if live.len() == 1 { return self.end(&s, &live); }
        if s.need == 0 {
            if s.allin != 0 || live.len() > 3 { return self.end(&s, &live); }
            if live.len() == 3 { let mut o = live.clone(); o.sort_by_key(|&i| (i + 2) % n); let m = live.iter().fold(0u16, |a, &i| a | 1 << i); let c = s.cur; let mut s = s; s.line.push_str(" /"); return self.post3(s, o, 1, 0, m, c, false, 0); }
            let (a, b) = (live[0], live[1]); // first to act after the flop: SB, BB, then the others; heads-up the BB
            let ord = |i: usize| if n == 2 { 1 - i } else { (i + 2) % n }; let (x, y) = if ord(a) < ord(b) { (a, b) } else { (b, a) };
            let mut s = s; s.line.push_str(" /"); return self.post(s, [x, y], 1, 0, 0.0, false, 0);
        }
        let p = (0..n).map(|k| (from + k) % n).find(|&i| s.need >> i & 1 == 1).unwrap(); let st = &self.r.stacks; let most = if p == n - 1 { st[p] - s.dead } else { st[p] };
        let deep = if p == n - 2 { most.min(st[n - 1]) } else { most }; // a short SB raises to 2 and not to 3, so that there is more than all-in or fold below 11 blinds too
        let (open, jo) = (if p == n - 2 { if deep < 14.0 { self.r.sb_open.min(2.0) } else { self.r.sb_open } } else { self.r.open }, self.r.jam_only); let eff = if s.lvl == 0 { most } else { most.min(st[s.raiser]) };
        let jams = if s.allin == 0 { 0 } else { (!(s.fold | s.need) & ((1 << n) - 1)).count_ones().max(1) }; let mut o: Vec<(u8, f32)> = vec![]; // f fold, c call or check, r raise, j all-in
        let free = s.cur <= s.c[p] + 1e-6; if !free { o.push((b'f', 0.0)); }
        if jams > 0 { if jams < 3 { o.push((b'c', most.min(s.cur))); } }
        else { match s.lvl {
            0 => { if free { o.push((b'c', s.cur)); } else if p == n - 2 && self.r.limp && !jo { o.push((b'c', 1.0)); }
                   let to = if free { if most.min(st[n - 2]) < 14.0 { 2.5 } else { 3.5 } } else { open }; if !jo && most >= to * 3.5 { o.push((b'r', to)); } if most <= 32.0 || jo { o.push((b'j', most)); } }
            1 => { if !jo && (s.flat == 0 || (self.r.three && s.flat == 1 && p == n - 1)) && eff >= s.cur + 1.5 { o.push((b'c', s.cur)); } let to = s.cur * (if p < n - 2 || eff <= 30.0 { 3.0 } else if s.raiser >= n - 2 { self.r.up[2] } else { self.r.up[p + 2 - n] } + s.flat as f32); // a blind against a seat that will act after it raises more, blind against blind less; one more open for a caller in between
                   if !jo && (s.flat == 0 || (self.r.squeeze && s.flat == 1)) && eff >= to * 2.6 { o.push((b'r', to)); } if eff <= 45.0 { o.push((b'j', most)); } }
            // against a 3-bet and more: with a deep stack a small raise (2.7 times from the seat that acts first after the flop, 2.2 from the other), and
            // all-in where the stacks are short, or where nothing smaller is left. Up to a 5-bet
            _ => { if p == s.prev { o.push((b'c', s.cur.min(most))); } let first = |i: usize| if n == 2 { 1 - i } else { (i + 2) % n }; let to = s.cur * if first(p) < first(s.raiser) && s.lvl == 2 { 2.7 } else { 2.2 };
                let small = eff > 45.0 && s.lvl <= 3 && eff >= to * 2.0; if small { o.push((b'r', to)); } if !small || eff <= 60.0 { o.push((b'j', most)); } } } }
        if o.len() < 2 { // no choice to make
            let mut t = s.clone(); t.need &= !(1 << p); if !free { t.fold |= 1 << p; } return self.pre(t, p + 1); }
        let id = self.open_node(p, 0, o.len(), &s.line);
        for (k, &(a, to)) in o.iter().enumerate() {
            let mut t = s.clone(); t.need &= !(1 << p); let nm = self.seat(p);
            match a { b'f' => t.fold |= 1 << p,
                b'c' => { if most <= to + 1e-6 && !free { t.allin |= 1 << p; } if s.lvl == 0 && !free { t.limp = true; } if s.lvl == 1 { t.flat += 1; } if !free { t.c[p] = to.min(most); } t.line = format!("{} {}-{}", s.line, nm, if free { "check" } else { "call" }); }
                _ => { t.c[p] = to; t.cur = to.max(s.cur); if a == b'j' { t.allin |= 1 << p; }
                    if to > s.cur { t.need = !(t.fold | t.allin | 1 << p) & ((1 << n) - 1); t.lvl = s.lvl + 1; t.prev = s.raiser; t.raiser = p; }
                    t.line = format!("{} {}-{}", s.line, nm, if a == b'j' { "allin".to_string() } else { format!("raise{:.1}", to) }); } }
            let c = self.pre(t, p + 1); self.nodes[id].child[k] = c; self.acts[id][k] = a;
        }
        id as u32
    }
    // two players after the flop. q: 0 first to act, 1 second; bet: what the one to act has to add; checked: the other one checked; nr: raises on this street
    fn post(&mut self, s: St, pl: [usize; 2], street: u8, q: usize, bet: f32, checked: bool, nr: u8) -> u32 {
        let (p, o) = (pl[q], pl[1 - q]); let (sk, last) = (self.r.stacks.clone(), self.r.n - 1); let left = |t: &St, i: usize| sk[i] - t.c[i] - if i == last { t.dead } else { 0.0 };
        let pot = s.c.iter().sum::<f32>() + s.dead; let eff = (left(&s, p) - bet).min(left(&s, o)); let mut a: Vec<(u8, f32)> = vec![];
        if bet > 0.0 { a.push((b'f', 0.0)); a.push((b'c', bet)); if eff > 0.3 && nr < 2 { let more = (pot + 2.0 * bet) * 0.6; if more < eff * 0.55 && nr == 0 { a.push((b'r', bet + more)); } else { a.push((b'j', bet + eff)); } } }
        else { a.push((b'c', 0.0)); for &z in if street == 1 { &[0.33f32, 0.75][..] } else { &[0.7f32][..] } { if pot * z < eff * 0.7 { a.push((b'r', pot * z)); } } if eff <= pot * if street == 3 { 2.2 } else { 1.5 } { a.push((b'j', eff)); } }
        let id = self.open_node(p, street, a.len(), &s.line);
        for (k, &(w, x)) in a.iter().enumerate() {
            let mut t = s.clone(); t.c[p] += x; t.line.push_str(&if w == b'r' && bet == 0.0 { format!(" r{:.0}", 100.0 * x / pot) } else { format!(" {}", w as char) });
            let c = match w { b'f' => { t.fold |= 1 << p; self.end(&t, &[o]) }
                b'c' if bet > 0.0 || checked => { if street == 3 || left(&t, o).min(left(&t, p)) < 0.05 { let mut z = pl; z.sort(); self.end(&t, &z) } else { t.line.push_str(" /"); self.post(t, pl, street + 1, 0, 0.0, false, 0) } }
                b'c' => self.post(t, pl, street, 1 - q, 0.0, true, 0),
                _ => self.post(t, pl, street, 1 - q, x - bet, false, nr + (bet > 0.0) as u8) };
            self.nodes[id].child[k] = c; self.acts[id][k] = w;
        }
        id as u32
    }
    // three players after the flop: one bet size, one raise. When one of them folds, the others go on from the next street as two
    #[allow(clippy::too_many_arguments)]
    fn post3(&mut self, s: St, pl: Vec<usize>, street: u8, from: usize, need: u16, cur: f32, bet: bool, nr: u8) -> u32 {
        let (sk, last) = (self.r.stacks.clone(), self.r.n - 1); let left = |t: &St, i: usize| sk[i] - t.c[i] - if i == last { t.dead } else { 0.0 };
        let live: Vec<usize> = pl.iter().cloned().filter(|&i| s.fold >> i & 1 == 0).collect(); if live.len() == 1 { return self.end(&s, &live); }
        if need == 0 {
            if street == 3 || live.iter().filter(|&&i| left(&s, i) > 0.05).count() < live.len() { return self.end(&s, &live); }
            let mut s = s; s.line.push_str(" /"); if live.len() == 2 { return self.post(s, [live[0], live[1]], street + 1, 0, 0.0, false, 0); }
            let m = live.iter().fold(0u16, |a, &i| a | 1 << i); let c = s.c[live[0]]; return self.post3(s, pl, street + 1, 0, m, c, false, 0);
        }
        let q = (0..3).map(|k| (from + k) % 3).find(|&k| need >> pl[k] & 1 == 1).unwrap(); let p = pl[q]; let pot = s.c.iter().sum::<f32>() + s.dead; let rest = left(&s, p);
        let others = live.iter().filter(|&&i| i != p).map(|&i| left(&s, i) + s.c[i]).fold(0.0, f32::max); let most = (s.c[p] + rest).min(others); // no use in betting more than the others have
        let mut a: Vec<(u8, f32)> = vec![];
        if bet { let to = cur.min(s.c[p] + rest); a.push((b'f', 0.0)); a.push((b'c', to)); if nr == 0 && most > cur + 0.3 { let up = cur + (pot + 2.0 * (to - s.c[p])) * 0.6; if up < s.c[p] + (most - s.c[p]) * 0.5 { a.push((b'r', up)); } else { a.push((b'j', most)); } } }
        else { let z = pot * if street == 1 { 0.45 } else { 0.65 }; a.push((b'c', s.c[p])); if s.c[p] + z < s.c[p] + (most - s.c[p]) * 0.7 { a.push((b'r', s.c[p] + z)); } if most - s.c[p] <= pot * 1.3 && most > s.c[p] + 0.05 { a.push((b'j', most)); } }
        if a.len() == 1 { return self.post3(s, pl, street, q + 1, need & !(1 << p), cur, bet, nr); }
        let id = self.open_node(p, street, a.len(), &s.line);
        for (k, &(w, to)) in a.iter().enumerate() {
            let mut t = s.clone(); let m = need & !(1 << p); t.line.push_str(&format!(" {}", w as char));
            let c = match w { b'f' => { t.fold |= 1 << p; self.post3(t, pl.clone(), street, q + 1, m, cur, bet, nr) }
                b'c' => { t.c[p] = to; self.post3(t, pl.clone(), street, q + 1, m, cur, bet, nr) }
                _ => { t.c[p] = to; let all = live.iter().filter(|&&i| i != p && left(&s, i) > 0.05).fold(0u16, |a, &i| a | 1 << i); self.post3(t, pl.clone(), street, q + 1, all, to, true, nr + bet as u8) } };
            self.nodes[id].child[k] = c; self.acts[id][k] = w;
        }
        id as u32
    }
}
