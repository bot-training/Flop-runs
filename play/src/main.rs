// Players that learn by playing against themselves: a full table before the flop, two or three players after it, all-ins of up to three.
// Every hand is played by all seats; after each one the seat whose turn it is to learn checks what each of its other choices would have
// been worth, and the next hands lean to what it regrets not doing (Monte Carlo counterfactual regret minimisation).
// usage: table-play <job.txt> <seconds> <threads> <out.json>    job lines: key value...
mod cards; mod tree;
use cards::*; use std::{cell::UnsafeCell, fs, sync::atomic::{AtomicU64, AtomicBool, Ordering::Relaxed}, time::Instant}; use tree::*;
struct Table(UnsafeCell<Vec<f32>>); unsafe impl Sync for Table {} // several threads write here at once: a lost update now and then only adds noise
impl Table { fn new(n: usize) -> Table { Table(UnsafeCell::new(vec![0.0; n])) } #[inline] #[allow(clippy::mut_from_ref)] fn at(&self, i: usize, n: usize) -> &mut [f32] { unsafe { std::slice::from_raw_parts_mut((*self.0.get()).as_mut_ptr().add(i), n) } } }
struct Hand { h: Vec<[u8; 2]>, b: [u8; 5], pre: Vec<usize>, bk: Vec<[u32; 3]>, rk: Vec<u32> }
#[inline] fn sigma(r: &[f32]) -> [f32; 4] { let mut s = [0f32; 4]; let mut t = 0.0; for (i, &x) in r.iter().enumerate() { if x > 0.0 { s[i] = x; t += x; } } if t > 0.0 { for x in &mut s { *x /= t; } } else { for x in s.iter_mut().take(r.len()) { *x = 1.0 / r.len() as f32; } } s }
struct Play<'a> { t: &'a Tree, reg: &'a Table, avg: &'a Table, rng: Rng, hd: Hand, me: usize, w: f32 }
impl Play<'_> {
    fn deal(&mut self) { let n = self.t.r.n; let mut d: [u8; 52] = std::array::from_fn(|i| i as u8); for i in 0..2 * n + 5 { let j = i + self.rng.below((52 - i) as u32) as usize; d.swap(i, j); }
        for p in 0..n { self.hd.h[p] = [d[2 * p], d[2 * p + 1]]; self.hd.pre[p] = class(d[2 * p], d[2 * p + 1]); self.hd.bk[p] = [u32::MAX; 3]; self.hd.rk[p] = 0; } self.hd.b.copy_from_slice(&d[2 * n..2 * n + 5]); }
    fn group(&mut self, p: usize, street: u8) -> usize { if street == 0 { return self.hd.pre[p]; } let k = street as usize - 1; if self.hd.bk[p][k] == u32::MAX { self.hd.bk[p][k] = bucket(self.hd.h[p], &self.hd.b[..k + 3]) as u32; } self.hd.bk[p][k] as usize }
    fn rank(&mut self, p: usize) -> u32 { if self.hd.rk[p] == 0 { let (h, b) = (self.hd.h[p], self.hd.b); self.hd.rk[p] = 1 + rank(&[h[0], h[1], b[0], b[1], b[2], b[3], b[4]]); } self.hd.rk[p] }
    fn walk(&mut self, id: u32) -> f32 {
        let nd = self.t.nodes[id as usize]; let n = self.t.r.n;
        if nd.kind == 1 { return self.t.pay[nd.base as usize + self.me]; }
        if nd.kind == 2 { let k = nd.nw as usize; let mut r = [0u32; 3]; for j in 0..k { r[j] = self.rank(nd.who[j] as usize); } let (mut c, mut m) = (0, 1); for a in 0..k { for b in a + 1..k { c += m * if r[a] > r[b] { 0 } else if r[a] == r[b] { 1 } else { 2 }; m *= 3; } } return self.t.pay[nd.base as usize + c * n + self.me]; }
        let (p, na) = (nd.player as usize, nd.na as usize); let at = nd.base as usize + self.group(p, nd.street) * na; let s = sigma(self.reg.at(at, na));
        if p == self.me { let mut v = [0f32; 4]; let mut e = 0.0; for a in 0..na { v[a] = self.walk(nd.child[a]); e += s[a] * v[a]; } let r = self.reg.at(at, na); for a in 0..na { r[a] += self.w * (v[a] - e); } e }
        else { let g = self.avg.at(at, na); for a in 0..na { g[a] += self.w * s[a]; } let mut x = self.rng.unit(); let mut a = 0; while a + 1 < na && x >= s[a] { x -= s[a]; a += 1; } self.walk(nd.child[a]) }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let job = fs::read_to_string(&a[1]).unwrap(); let (sec, th) = (a[2].parse::<f32>().unwrap(), a[3].parse::<usize>().unwrap());
    let get = |k: &str| job.lines().find(|l| l.split_whitespace().next() == Some(k)).map(|l| l.split_whitespace().skip(1).map(|x| x.parse::<f32>().unwrap()).collect::<Vec<_>>()); let one = |k: &str, d: f32| get(k).map(|v| v[0]).unwrap_or(d);
    let st = get("stacks").unwrap(); let r = Rules { n: st.len(), stacks: st, prizes: get("prizes").unwrap_or_default(), open: one("open", 2.1), sb_open: one("sbopen", 3.0), jam_only: one("jamonly", 0.0) > 0.0, limp: one("limp", 1.0) > 0.0, three: one("three", 1.0) > 0.0 };
    let t = Tree::new(r); let (reg, avg) = (Table::new(t.size), Table::new(t.size)); let hands = AtomicU64::new(0); let stop = AtomicBool::new(false); let t0 = Instant::now();
    eprintln!("{} places in the tree, {:.0} MB", t.nodes.len(), t.size as f64 * 8.0 / 1048576.0);
    std::thread::scope(|sc| {
        for k in 0..th { let (t, reg, avg, hands, stop, t0) = (&t, &reg, &avg, &hands, &stop, &t0);
            sc.spawn(move || { let n = t.r.n; let mut p = Play { t, reg, avg, rng: Rng(0x9E3779B97F4A7C15u64.wrapping_mul(k as u64 + 1) ^ 0x1234567), hd: Hand { h: vec![[0; 2]; n], b: [0; 5], pre: vec![0; n], bk: vec![[0; 3]; n], rk: vec![0; n] }, me: 0, w: 1.0 };
                while !stop.load(Relaxed) { let f = t0.elapsed().as_secs_f32() / sec; if f >= 1.0 { stop.store(true, Relaxed); break; } p.w = 0.02 + f; // later hands count more: the first ones were played badly
                    for _ in 0..500 { p.deal(); for m in 0..n { p.me = m; p.walk(0); } } hands.fetch_add(500 * n as u64, Relaxed); } }); }
    });
    let h = hands.load(Relaxed); eprintln!("{} hands in {:.0} s, {:.2} million an hour", h, t0.elapsed().as_secs_f32(), h as f64 / t0.elapsed().as_secs_f64() * 0.0036);
    let mut o = format!("{{\"hands\":{},\"nodes\":[", h); let mut first = true; let mut ids: Vec<_> = t.names.keys().cloned().collect(); ids.sort();
    for id in ids { let nd = t.nodes[id as usize]; let na = nd.na as usize; let mut tot = [0f64; 4]; let mut all = 0f64; let mut hs = String::new(); let mut seen = 0f64;
        for k in 0..169 { let g = avg.at(nd.base as usize + k * na, na); let s: f32 = g.iter().sum(); seen += s as f64; let (nm, c) = class_name(k); if s <= 0.0 { continue; } all += c as f64; let v: Vec<String> = (0..na).map(|x| { tot[x] += c as f64 * (g[x] / s) as f64; format!("{:.2}", g[x] / s) }).collect(); hs.push_str(&format!("{}\"{}\":[{}]", if hs.is_empty() { "" } else { "," }, nm, v.join(","))); }
        if all == 0.0 { continue; } let acts: String = t.acts[id as usize][..na].iter().map(|&x| x as char).collect(); let f: Vec<String> = (0..na).map(|x| format!("{:.1}", 100.0 * tot[x] / all)).collect();
        o.push_str(&format!("{}\n{{\"seat\":\"{}\",\"after\":\"{}\",\"acts\":\"{}\",\"pct\":[{}],\"seen\":{:.0},\"h\":{{{}}}}}", if first { "" } else { "," }, t.seat(nd.player as usize), t.names[&id], acts, f.join(","), seen, hs)); first = false; }
    o.push_str("]}\n"); fs::write(&a[4], o).unwrap();
}
