// cards are 0..52: rank * 4 + suit, rank 0 = deuce
pub struct Rng(pub u64);
impl Rng {
    #[inline] pub fn next(&mut self) -> u64 { let mut x = self.0; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.0 = x; x.wrapping_mul(0x2545F4914F6CDD1D) }
    #[inline] pub fn below(&mut self, n: u32) -> u32 { (((self.next() >> 32) * n as u64) >> 32) as u32 }
    #[inline] pub fn unit(&mut self) -> f32 { (self.next() >> 40) as f32 / 16777216.0 }
}
#[inline] pub fn straight(m: u32) -> i32 { // highest rank of a straight in a rank mask, -1 for none (the wheel is 3)
    let w = (m << 1) | (m >> 12 & 1); let x = w & w >> 1 & w >> 2 & w >> 3 & w >> 4;
    if x == 0 { -1 } else { 31 - x.leading_zeros() as i32 + 3 }
}
#[inline] fn top(m: u32) -> u32 { 31 - m.leading_zeros() }
#[inline] fn best(mut m: u32, k: u32) -> u32 { let mut v = 0; for _ in 0..k { if m == 0 { v <<= 4; continue; } let t = top(m); v = v << 4 | t; m &= !(1 << t); } v }
// a number that grows with the strength of the best five cards out of the ones given (5 to 7)
pub fn rank(cs: &[u8]) -> u32 {
    let (mut n, mut s) = ([0u8; 13], [0u32; 4]);
    for &c in cs { n[(c >> 2) as usize] += 1; s[(c & 3) as usize] |= 1 << (c >> 2); }
    let m = s[0] | s[1] | s[2] | s[3];
    for f in s { if f.count_ones() >= 5 { let h = straight(f); return if h >= 0 { 8 << 20 | h as u32 } else { quads(&n, m).unwrap_or(5 << 20 | best(f, 5)) }; } }
    if let Some(q) = quads(&n, m) { return q; }
    let h = straight(m); if h >= 0 { return 4 << 20 | h as u32; }
    let (mut t, mut p) = (0u32, 0u32);
    for r in 0..13 { if n[r] == 3 { t |= 1 << r } else if n[r] == 2 { p |= 1 << r } }
    if t != 0 { let a = top(t); return 3 << 20 | a << 8 | best(m & !(1 << a), 2); }
    if p.count_ones() >= 2 { let a = top(p); let b = top(p & !(1 << a)); return 2 << 20 | a << 8 | b << 4 | best(m & !(1 << a) & !(1 << b), 1); }
    if p != 0 { let a = top(p); return 1 << 20 | a << 12 | best(m & !(1 << a), 3); }
    best(m, 5)
}
#[inline] fn quads(n: &[u8; 13], m: u32) -> Option<u32> { // four of a kind or a full house
    let (mut t, mut p) = (0u32, 0u32);
    for r in 0..13 { if n[r] == 4 { return Some(7 << 20 | (r as u32) << 4 | best(m & !(1 << r), 1)); } if n[r] == 3 { t |= 1 << r } else if n[r] == 2 { p |= 1 << r } }
    if t == 0 { return None; }
    let a = top(t); let r = (t & !(1 << a)) | p; if r == 0 { None } else { Some(6 << 20 | a << 4 | top(r)) }
}
// 169 starting hands: pairs on the diagonal, suited above it
#[inline] pub fn class(a: u8, b: u8) -> usize { let (x, y) = ((a >> 2).max(b >> 2) as usize, (a >> 2).min(b >> 2) as usize); if x == y || a & 3 != b & 3 { x * 13 + y } else { y * 13 + x } }
pub fn class_name(k: usize) -> (String, u32) { let r = b"23456789TJQKA"; let (i, j) = (k / 13, k % 13); let (h, l) = (i.max(j), i.min(j)); let s = format!("{}{}", r[h] as char, r[l] as char); if i == j { (s, 6) } else if i > j { (s + "o", 12) } else { (s + "s", 4) } }

// after the flop a hand is one of 1,890 groups (630 with "groups 3"): what it has made, what it can still make, and the kind of board
pub static KINDS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(9);
pub fn kinds() -> usize { KINDS.load(std::sync::atomic::Ordering::Relaxed) }
pub fn nb() -> usize { 14 * 5 * 3 * kinds() }
pub fn bucket(h: [u8; 2], b: &[u8]) -> usize {
    let (mut n, mut bs, mut bm) = ([0u8; 13], [0u32; 4], 0u32);
    for &c in b { n[(c >> 2) as usize] += 1; bs[(c & 3) as usize] |= 1 << (c >> 2); bm |= 1 << (c >> 2); }
    let (r0, r1) = ((h[0] >> 2).max(h[1] >> 2) as usize, (h[0] >> 2).min(h[1] >> 2) as usize);
    let mut s = bs; s[(h[0] & 3) as usize] |= 1 << (h[0] >> 2); s[(h[1] & 3) as usize] |= 1 << (h[1] >> 2);
    let all = bm | 1 << r0 | 1 << r1; let bt = top(bm) as usize; let river = b.len() == 5;
    let above = |r: usize| (bm >> (r + 1)).count_ones();
    let fl = s.iter().zip(&bs).find(|(f, g)| f.count_ones() >= 5 && f != g).map(|(f, g)| top(f & !g) as usize);
    let st = straight(all); let own_st = st >= 0 && st > straight(bm);
    let (c0, c1) = (n[r0], n[r1]); let pocket = r0 == r1; let bp = n.iter().any(|&x| x >= 2);
    let mut key = r0;
    let made = if (pocket && (c0 == 2 || (c0 == 1 && bp))) || (!pocket && ((c0 >= 2 && c1 >= 1) || (c1 >= 2 && c0 >= 1) || c0 == 3 || c1 == 3)) { 13 }
        else if let Some(k) = fl { key = k; 12 }
        else if own_st { 11 }
        else if (pocket && c0 == 1) || (!pocket && (c0 == 2 || c1 == 2)) { 10 }
        else if !pocket && c0 == 1 && c1 == 1 { 9 }
        else if pocket { if r0 > bt { 8 } else if above(r0) == 1 { 5 } else { 3 } }
        else if c0 == 1 || c1 == 1 { let (p, k) = if c0 == 1 { (r0, r1) } else { (r1, r0) }; key = k; match above(p) { 0 => if k >= 9 { 7 } else { 6 }, 1 => 5, _ => 4 } }
        else if r0 == 12 { 2 } else if r0 >= 9 { 1 } else { 0 };
    let side = if river { match key { 12 => 4, 10 | 11 => 3, 8 | 9 => 2, 5..=7 => 1, _ => 0 } } else {
        let fd = s.iter().zip(&bs).any(|(f, g)| f.count_ones() == 4 && f != g);
        let (mut outs, w) = (0, all); for r in 0..13 { if w >> r & 1 == 0 && straight(w | 1 << r) > straight(bm | 1 << r).max(st) { outs += 1; } }
        match (fd, outs) { (true, 0) => 3, (true, _) => 4, (_, 0) => 0, (_, 1) => 1, _ => 2 } };
    let ms = bs.iter().map(|x| x.count_ones()).max().unwrap();
    let suit = match (b.len(), ms) { (3, 1) | (4, 1..=2) | (5, 1..=2) => 0, (3, 2) | (4, 3) | (5, 3) => 1, _ => 2 };
    let k = kinds(); let near = (0..10).map(|i| ((bm << 1 | bm >> 12 & 1) >> i & 31).count_ones()).max().unwrap();
    let kind = if k == 9 { (if bt >= 11 { 6 } else if bt >= 8 { 3 } else { 0 }) + if bp { 2 } else if near >= 3 + river as u32 { 1 } else { 0 } } else if b.len() == 3 { if bt >= 11 { 2 } else if bt >= 9 { 1 } else { 0 } } else if bp { 2 } else { let c = (0..9).map(|i| (bm >> i & 31).count_ones()).max().unwrap(); if c >= 3 + river as u32 * 0 { 1 } else { 0 } };
    ((made * 5 + side) * 3 + suit) * k + kind
}
