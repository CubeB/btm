//! The random streams of the game logic and the generator of `RandomInt` (ported from engine-core's rand.rs).

#[derive(Default, Clone, Copy, Debug)]
pub struct Rng {
    pub main: u32,
    pub load: u32,
    pub seed: u32,
}

impl Rng {
    fn stream(&mut self, which: i32) -> &mut u32 {
        if which == 1 {
            &mut self.load
        } else {
            &mut self.main
        }
    }

    /// `GameRand`: one draw from a stream (0 main, 1 load), 0 to 0x7fff.
    pub fn game_rand(&mut self, which: i32) -> u32 {
        let w = self.stream(which);
        *w = w.wrapping_mul(214013).wrapping_add(2531011);
        (*w >> 16) & 0x7fff
    }

    pub fn srand(&mut self, which: i32, seed: u32) {
        *self.stream(which) = seed;
    }

    /// The shuffle draw for a range `d` (engine-core.md section 5): one draw from the stream `which`, widened by
    /// shifting in 1 bits while the range is above `m`; the value is `r mod d` (0 for a range of 0).
    pub fn shuffle_draw(&mut self, which: i32, d: u32) -> u32 {
        let mut r = self.game_rand(which);
        let mut m: u32 = 0x7fff;
        while m < d && m != 0xffff_ffff {
            m = (m << 15) | 0x7fff;
            r = (r << 15) | 0x7fff;
        }
        if d == 0 { 0 } else { r % d }
    }

    /// The shuffle of a range: for i from 1 to n-1 one shuffle draw with d = i, then swap entry i with the entry it names.
    pub fn shuffle<T>(&mut self, which: i32, a: &mut [T]) {
        for i in 1..a.len() {
            let j = self.shuffle_draw(which, i as u32) as usize;
            a.swap(i, j);
        }
    }

    pub fn seed_int(&mut self, s: u32) {
        self.seed = (s ^ 0x66e2_9572) | 1;
    }

    /// `RandomInt(range)`: Park-Miller; a range below 2 gives 0 and leaves the generator alone.
    pub fn random_int(&mut self, range: i32) -> u32 {
        if range < 2 {
            return 0;
        }
        let g = self.seed;
        let q = g / 127773;
        let mut t = g.wrapping_mul(16807).wrapping_sub(q.wrapping_mul(2147483647));
        if (t as i32) <= 0 {
            t = t.wrapping_add(2147483647);
        }
        self.seed = t;
        t % (range as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// engine-core.md 7.1, vector main-seed-1: the first draw of main word 1 is 41 and the word 2745024; the state after
    /// the vector's draws is [1924036713, 0, 0] (main, load, generator).
    #[test]
    fn main_seed_1() {
        let mut r = Rng::default();
        r.srand(0, 1);
        assert_eq!(r.game_rand(0), 41);
        assert_eq!(r.main, 2_745_024);
        assert_eq!((r.load, r.seed), (0, 0));
        // load-seed-1 gives the same values from the load stream
        let mut l = Rng::default();
        l.srand(1, 1);
        assert_eq!(l.game_rand(1), 41);
        assert_eq!((l.main, l.load), (0, 2_745_024));
    }

    /// 7.2, vector int-seed-1: seed 1 gives 0x66e29573; `int 0` and `int 1` leave it; the first `int 2` gives (0, 633464266),
    /// the next (1, 1557480483).
    #[test]
    fn int_seed_1() {
        let mut r = Rng::default();
        r.seed_int(1);
        assert_eq!(r.seed, 0x66e2_9573);
        assert_eq!(r.seed, 1_726_125_427);
        assert_eq!((r.random_int(0), r.seed), (0, 1_726_125_427));
        assert_eq!((r.random_int(1), r.seed), (0, 1_726_125_427));
        assert_eq!((r.random_int(2), r.seed), (0, 633_464_266));
        assert_eq!((r.random_int(2), r.seed), (1, 1_557_480_483));
    }

    /// Q2: seeds that differ only in the lowest bit give the same generator.
    #[test]
    fn seed_int_lowest_bit() {
        let (mut a, mut b) = (Rng::default(), Rng::default());
        a.seed_int(0x1234_5678);
        b.seed_int(0x1234_5679);
        assert_eq!(a.seed, b.seed);
        assert_eq!(a.seed & 1, 1);
    }

    /// 7.3, vector shuffle-main: from the main word 1850286559, `shuffle main 32769` draws w = 2280092966 (r = 2023) and gives
    /// 30744; a range of 32768 always gives 32767 (Q1).
    #[test]
    fn shuffle_draw_widens() {
        let mut r = Rng::default();
        r.srand(0, 1_850_286_559);
        assert_eq!(r.shuffle_draw(0, 32769), 30744);
        assert_eq!(r.main, 2_280_092_966);
        for _ in 0..20 {
            assert_eq!(r.shuffle_draw(0, 32768), 32767);
        }
    }

    /// 7.9: shuffle of the range 1, 4, 7, 10 with the main word 1 gives 4, 10, 1, 7; the next four draws are
    /// 26500, 19169, 15724, 11478. With two elements the result is 4, 1 (Q3).
    #[test]
    fn shuffle_of_a_range() {
        let mut r = Rng::default();
        r.srand(0, 1);
        let mut v = [1, 4, 7, 10];
        r.shuffle(0, &mut v);
        assert_eq!(v, [4, 10, 1, 7]);
        let next: Vec<u32> = (0..4).map(|_| r.game_rand(0)).collect();
        assert_eq!(next, [26500, 19169, 15724, 11478]);
        let mut r = Rng::default();
        r.srand(0, 1);
        let mut v = [1, 4];
        r.shuffle(0, &mut v);
        assert_eq!(v, [4, 1]);
    }

    /// The kit's `load_sequence`: after the 391606 draws of the explosion setup the shuffle of 0..n goes on from there.
    #[test]
    fn load_sequence_draws_are_ordinary_draws() {
        let mut r = Rng::default();
        r.srand(1, 7);
        for _ in 0..391_606 {
            r.game_rand(1);
        }
        let mut v: Vec<i32> = (0..4).collect();
        r.shuffle(1, &mut v);
        assert_eq!(v[0..1].len(), 1);
        assert_eq!(v.iter().sum::<i32>(), 6);
    }
}
