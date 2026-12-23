//! Tests of the view: the serialisation S and its hash against the recorded views and the trace's `view` column, and the fill against
//! synthetic states built by the tests (there is no recorded state).
use super::layout::{self as lay, PlayerView as PV};
use super::*;
use crate::play::host::{BLOCK_BASE, VIEW_BASE};
use crate::play::layout_gen as G;
use crate::play::mem::Mem;

/// Loads the serialisation S into a view region image (the inverse of `ser::serialise`).
fn region_from_s(s: &[u8]) -> Vec<u8> {
    let mut v = vec![0u8; PV::SIZE];
    let mut at = 0usize;
    let mut take = |v: &mut Vec<u8>, to: usize, n: usize| {
        let n = n.min(s.len().saturating_sub(at));
        v[to..to + n].copy_from_slice(&s[at..at + n]);
        at += n;
    };
    let u32at = |v: &Vec<u8>, o: usize| u32::from_le_bytes(v[o..o + 4].try_into().unwrap()) as usize;
    take(&mut v, 0, PV::players);
    take(&mut v, PV::players, PV::players_N * lay::ViewPlayer::SIZE);
    let tables: [(usize, usize, usize, usize); 13] = [
        (PV::units, PV::unitCount, PV::units_N, lay::ViewUnit::SIZE),
        (PV::pieces, PV::pieceCount, PV::pieces_N, lay::ViewPiece::SIZE),
        (PV::orders, PV::orderCount, PV::orders_N, lay::ViewOrder::SIZE),
        (PV::blips, PV::blipCount, PV::blips_N, lay::ViewBlip::SIZE),
        (PV::features, PV::featureCount, PV::features_N, lay::ViewFeature::SIZE),
        (PV::projectiles, PV::projectileCount, PV::projectiles_N, lay::ViewProjectile::SIZE),
        (PV::debris, PV::debrisCount, PV::debris_N, lay::ViewDebris::SIZE),
        (PV::explodedPieces, PV::explodedPieceCount, PV::explodedPieces_N, lay::ViewExplodedPiece::SIZE),
        (PV::debrisVertices, PV::debrisVertexCount, PV::debrisVertices_N, lay::ViewDebrisVertex::SIZE),
        (PV::debrisFaces, PV::debrisFaceCount, PV::debrisFaces_N, lay::ViewDebrisFace::SIZE),
        (PV::debrisIndices, PV::debrisIndexCount, PV::debrisIndices_N, 2),
        (PV::textures, PV::textureCount, PV::textures_N, lay::ViewTexture::SIZE),
        (PV::messages, PV::messageCount, PV::messages_N, lay::ViewMessage::SIZE),
    ];
    for (off, cnt, cap, sz) in tables {
        let n = u32at(&v, cnt).min(cap);
        take(&mut v, off, n * sz);
    }
    let grid = (u32at(&v, PV::gridWidth) * u32at(&v, PV::gridHeight)).min(PV::sight_N);
    take(&mut v, PV::sight, grid);
    take(&mut v, PV::baseWidth, PV::unitsMore - PV::baseWidth);
    let units = u32at(&v, PV::unitCount).min(PV::units_N);
    take(&mut v, PV::unitsMore, units * lay::ViewUnitMore::SIZE);
    let orders = u32at(&v, PV::orderCount).min(PV::orders_N);
    take(&mut v, PV::orderFlags, orders * 4);
    let cells = u32at(&v, PV::cellCount).min(PV::cells_N);
    take(&mut v, PV::cells, cells * 2);
    take(&mut v, PV::chatNames, PV::SIZE - PV::chatNames);
    assert_eq!(at, s.len(), "the whole of S is consumed");
    v
}

fn hex(h: u64) -> String {
    format!("{h:016x}")
}

/// The view column of the trace line of `tick`.
fn trace_view(scenario: &str, tick: u32) -> Option<String> {
    let t = std::fs::read_to_string(format!("/data/reference/traces/{scenario}.txt")).ok()?;
    for l in t.lines() {
        let w: Vec<&str> = l.split(' ').collect();
        if w.len() == 4 && w[0].parse::<u32>().ok() == Some(tick) {
            return Some(w[3].to_string());
        }
    }
    None
}

#[test]
fn recorded_views_roundtrip_and_hash_like_the_trace() {
    let root = std::path::Path::new("/data/reference/views");
    let Ok(rd) = std::fs::read_dir(root) else {
        eprintln!("no recorded views here: skipped");
        return;
    };
    let (mut files, mut compared) = (0, 0);
    for sc in rd.flatten() {
        let name = sc.file_name().to_string_lossy().to_string();
        let Ok(inner) = std::fs::read_dir(sc.path()) else { continue };
        for f in inner.flatten() {
            let fname = f.file_name().to_string_lossy().to_string();
            let Some(tick) = fname.strip_suffix(".bin").and_then(|t| t.parse::<u32>().ok()) else { continue };
            let raw = std::fs::read(f.path()).unwrap();
            assert_eq!(&raw[..4], b"BTVW");
            let s = &raw[8..];
            files += 1;
            let region = region_from_s(s);
            // S again from the image
            let again = ser::serialise(&region);
            assert!(again == s, "{name}/{tick}: S differs after the roundtrip");
            let h = ser::hash_region(&region);
            if let Some(col) = trace_view(&name, tick) {
                assert_eq!(hex(h), col, "{name}/{tick}: the view hash differs from the trace's view column");
                compared += 1;
            }
        }
    }
    eprintln!("{files} recorded views, {compared} compared with the trace column");
    assert!(files == 0 || compared > 0);
}

#[test]
fn run_hash_equals_the_word_step_over_a_whole_buffer() {
    // pieces of any length give the hash of the concatenation
    let data: Vec<u8> = (0..1000u32).map(|i| (i * 7 + 3) as u8).collect();
    let mut whole = ser::RunHash::new();
    whole.feed(&data);
    let w = whole.finish();
    for cut in [1usize, 3, 7, 8, 9, 15, 500] {
        let mut h = ser::RunHash::new();
        for c in data.chunks(cut) {
            h.feed(c);
        }
        assert_eq!(h.finish(), w, "chunks of {cut}");
    }
    // the python's view_hash by hand: 8-byte words then bytes
    let mut x: u64 = 0xcbf29ce484222325;
    let whole8 = data.len() - data.len() % 8;
    for c in data[..whole8].chunks(8) {
        x = (x ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x100000001b3);
    }
    for b in &data[whole8..] {
        x = (x ^ *b as u64).wrapping_mul(0x100000001b3);
    }
    assert_eq!(x, w);
}

#[test]
fn view_row_hash_reads_the_view_region_of_the_memory() {
    let mut mem = vec![0u8; 0x1800_0000];
    let m = Mem::new(mem.as_mut_ptr(), mem.len());
    // an empty view: S is 1824 bytes of zeros but for what we write
    let h0 = view_row_hash(&m);
    m.w32(VIEW_BASE + PV::tick as u32, 5);
    assert_ne!(view_row_hash(&m), h0);
    assert_eq!(view_bytes(&m).len(), 1824);
}

// ------------------------------------------------------------------ synthetic states for the fill

struct World {
    mem: Vec<u8>,
    game: u32,
    sim: u32,
    next: u32,
}

impl World {
    fn new() -> World {
        let mem = vec![0u8; 0x1800_0000];
        let game = BLOCK_BASE + 0x1000;
        World { mem, game, sim: BLOCK_BASE + 0x1000 + G::Game::SIZE + 0x100, next: BLOCK_BASE + 0x1000 + G::Game::SIZE + 0x1000 }
    }
    fn m(&mut self) -> Mem {
        Mem::new(self.mem.as_mut_ptr(), self.mem.len())
    }
    /// A zeroed allocation of the block, 8-aligned: returns its linear address.
    fn alloc(&mut self, n: u32) -> u32 {
        let a = self.next;
        self.next = (self.next + n + 7) & !7;
        a
    }
    fn off(a: u32) -> u32 {
        a - BLOCK_BASE
    }
    fn g32(&mut self, o: u32, v: u32) {
        let (m, g) = (self.m(), self.game);
        m.w32(g + o, v);
    }
    fn g16(&mut self, o: u32, v: u16) {
        let (m, g) = (self.m(), self.game);
        m.w16(g + o, v);
    }
    fn g8(&mut self, o: u32, v: u8) {
        let (m, g) = (self.m(), self.game);
        m.w8(g + o, v);
    }
    fn player(&self, i: u32) -> u32 {
        self.game + G::Game::players + G::Player::SIZE * i
    }
    /// Two players (0 viewer and controller, 1 enemy), a 16 by 8 map of cells with a 8 by 4 sight grid, `units` unit slots.
    fn basic(units: u32) -> World {
        let mut w = World::new();
        let m = w.m();
        w.g16(G::Game::numPlayers, 2);
        w.g8(G::Game::playerIndex, 0);
        w.g8(G::Game::localPlayer, 0);
        w.g32(G::Game::ticks, 77);
        w.g32(G::Game::width, 16);
        w.g32(G::Game::height, 8);
        w.g32(G::Game::baseX, 256);
        w.g32(G::Game::baseY, 128);
        w.g32(G::Game::mapWidth, 224);
        w.g32(G::Game::mapHeight, 96);
        w.g16(G::Game::mapFlags, 3);
        w.g16(G::Game::gameSpeed, 10);
        w.g16(G::Game::effectiveGameSpeed, 9);
        let vis = w.alloc(2 * 32);
        w.g32(G::Game::visibilityMask, World::off(vis));
        let cells = w.alloc(13 * 128);
        w.g32(G::Game::cells, World::off(cells));
        for i in 0..128u32 {
            m.w16(cells + 13 * i + G::Cell::feature, 0xffff);
        }
        for i in 0..2u32 {
            let p = w.player(i);
            m.w32(p + G::Player::active, 1);
            m.w8(p + G::Player::type_, if i == 0 { 1 } else { 2 });
            m.w32(p + G::Player::exploredWidth, 8);
            m.w32(p + G::Player::exploredHeight, 4);
            m.w32(p + G::Player::exploredSize, 32);
            let ex = w.alloc(32);
            m.w32(p + G::Player::explored, World::off(ex));
            m.w8(p + G::Player::allied + i, 1);
            m.w32(p + G::Player::metal, 1000f32.to_bits());
            m.w32(p + G::Player::energy, 2000f32.to_bits());
            m.w32(p + G::Player::metalCapacity, 5000f32.to_bits());
            m.w32(p + G::Player::metalIncome, 3f32.to_bits());
            m.w32(p + G::Player::displayTimer, 90);
            m.w16(p + G::Player::firstIndex, 1 + 10 * i as u16);
            m.w16(p + G::Player::lastIndex, 10 + 10 * i as u16);
            m.write(p + G::Player::name, if i == 0 { b"Alice" } else { b"Bob" });
            m.write(p + G::Player::fullName, if i == 0 { b"Alice F" } else { b"Bob F" });
            let info = w.alloc(G::PlayerInfo::SIZE);
            m.w8(info + G::PlayerInfo::side, i as u8);
            m.w8(info + G::PlayerInfo::color, 3 + i as u8);
            m.w8(info + G::PlayerInfo::flags_9b, 0x80);
            m.w32(p + G::Player::info, World::off(info));
        }
        // the unit pool
        let pool = units + 1;
        let ub = w.alloc(G::Unit::SIZE * pool);
        w.g32(G::Game::units, World::off(ub));
        w.g16(G::Game::poolCount, pool as u16);
        let defs = w.alloc(G::UnitDef::SIZE * 4);
        w.g32(G::Game::defs, World::off(defs));
        w.g32(G::Game::unitDefCount, 4);
        // projectiles and features
        let pj = w.alloc(G::Projectile::SIZE * 4);
        w.g32(G::Game::projectiles, World::off(pj));
        let feats = w.alloc(G::Feature::SIZE * 3);
        w.g32(G::Game::features, World::off(feats));
        w.g32(G::Game::featureCount, 3);
        let spots = w.alloc(G::FeatureSpot::SIZE * 0x800);
        w.g32(G::Game::spots, World::off(spots));
        w.mem.shrink_to_fit();
        w
    }
    fn unit(&mut self, slot: u32, owner: u8, x: i32, y: i32, z: i32) -> u32 {
        let m = self.m();
        let ub = BLOCK_BASE + m.r32(self.game + G::Game::units);
        let u = ub + slot * G::Unit::SIZE;
        m.w16(u + G::Unit::unitDefIndex, 1);
        m.w16(u + G::Unit::id, slot as u16);
        m.w8(u + G::Unit::playerIndex, owner);
        m.w32(u + G::Unit::flags, 0x1000_0021);
        m.w32(u + G::Unit::pos, x as u32);
        m.w32(u + G::Unit::pos + 4, y as u32);
        m.w32(u + G::Unit::pos + 8, z as u32);
        m.w16(u + G::Unit::health, 100);
        m.w16(u + G::Unit::heading, 0x4000);
        u
    }
    fn fill(&mut self) -> Vec<u8> {
        let m = self.m();
        let mut ctl = ViewCtl::new();
        let env = fill::Env { game: self.game, sim: self.sim, econ_region: 0 };
        ctl.fill_region(m, &env);
        view_bytes(&m)
    }
    fn fill_with(&mut self, ctl: &mut ViewCtl) -> Mem {
        let m = self.m();
        let env = fill::Env { game: self.game, sim: self.sim, econ_region: 0 };
        ctl.fill_region(m, &env);
        m
    }
}

fn rv(m: &Mem, o: usize) -> u32 {
    m.r32(VIEW_BASE + o as u32)
}
fn rv16(m: &Mem, o: usize) -> u16 {
    m.r16(VIEW_BASE + o as u32)
}
fn rv8(m: &Mem, o: usize) -> u8 {
    m.r8(VIEW_BASE + o as u32)
}

#[test]
fn header_players_and_tail_of_an_empty_match() {
    let mut w = World::basic(10);
    let mut ctl = ViewCtl::new();
    let m = w.fill_with(&mut ctl);
    assert_eq!(rv16(&m, PV::versionMajor), 3);
    assert_eq!(rv16(&m, PV::versionMinor), 2);
    assert_eq!(rv(&m, PV::tick), 77);
    assert_eq!(rv(&m, PV::mapWidth), 16);
    assert_eq!(rv(&m, PV::gridWidth), 8);
    assert_eq!(rv(&m, PV::gridHeight), 4);
    assert_eq!(rv16(&m, PV::sightOptions), 3);
    assert_eq!(rv(&m, PV::baseWidth), 256);
    assert_eq!(rv(&m, PV::playHeight), 96);
    assert_eq!(rv16(&m, PV::gameSpeed), 10);
    assert_eq!(rv16(&m, PV::effectiveGameSpeed), 9);
    assert_eq!(rv(&m, PV::cellCount), 128);
    // the players: the viewer's economy is in, the other's is out
    let p0 = PV::players;
    let p1 = PV::players + lay::ViewPlayer::SIZE;
    assert_eq!(rv8(&m, p0 + lay::ViewPlayer::active), 1);
    assert_eq!(rv8(&m, p1 + lay::ViewPlayer::type_), 2);
    assert_eq!(rv8(&m, p0 + lay::ViewPlayer::allied), 1);
    assert_eq!(rv8(&m, p1 + lay::ViewPlayer::allied), 0);
    assert_eq!(rv8(&m, p0 + lay::ViewPlayer::color), 3);
    assert_eq!(rv8(&m, p1 + lay::ViewPlayer::color), 4);
    assert_eq!(rv8(&m, p0 + lay::ViewPlayer::watching), 1);
    assert_eq!(f32::from_bits(rv(&m, p0 + lay::ViewPlayer::metal)), 1000.0);
    assert_eq!(rv(&m, p1 + lay::ViewPlayer::metal), 0);
    assert_eq!(f32::from_bits(rv(&m, p1 + lay::ViewPlayer::metalCapacity)), 5000.0);
    assert_eq!(f32::from_bits(rv(&m, p0 + lay::ViewPlayer::metalIncome)), 3.0);
    assert_eq!(rv(&m, p0 + lay::ViewPlayer::displayTimer), 90);
    assert_eq!(rv(&m, p1 + lay::ViewPlayer::displayTimer), 0);
    assert_eq!(rv16(&m, p0 + lay::ViewPlayer::firstUnit), 1);
    assert_eq!(rv(&m, p0 + lay::ViewPlayer::unitSlots), 10);
    assert_eq!(rv16(&m, p1 + lay::ViewPlayer::firstUnit), 11);
    // the names
    assert_eq!(m.read(VIEW_BASE + PV::playerNames as u32, 6), b"Alice\0");
    assert_eq!(m.read(VIEW_BASE + PV::chatNames as u32 + 32, 7), b"Bob F\0\0");
    // S has the size of the sight grid and 128 cells besides the fixed parts
    assert_eq!(view_bytes(&m).len(), 1824 + 32 + 2 * 128 + 0);
}

#[test]
fn units_are_cut_by_owner_and_sight_and_carry_their_relations() {
    let mut w = World::basic(10);
    let m = w.m();
    // sight: the viewer sees the cell column 1 row 1 (x 32..64, row (z - y/2) 32..64)
    let vis = BLOCK_BASE + m.r32(w.game + G::Game::visibilityMask);
    for k in 0..32u32 {
        m.w16(vis + 2 * k, 1); // revealed to player 0
    }
    let ex0 = BLOCK_BASE + m.r32(w.player(0) + G::Player::explored);
    m.w8(ex0 + 8 + 1, 1);
    let fx = |v: i32| v << 16;
    let own = w.unit(1, 0, fx(10), 0, fx(10));
    let enemy_seen = w.unit(2, 1, fx(40), 0, fx(40));
    let _enemy_hidden = w.unit(3, 1, fx(200), 0, fx(100));
    let enemy_cloaked = w.unit(4, 1, fx(40), 0, fx(40));
    m.w8(enemy_cloaked + G::Unit::activateFlags, 4);
    let _ = (own, enemy_seen);
    let mut ctl = ViewCtl::new();
    let m = w.fill_with(&mut ctl);
    assert_eq!(rv(&m, PV::unitCount), 2);
    let u0 = PV::units;
    let u1 = PV::units + lay::ViewUnit::SIZE;
    assert_eq!(rv16(&m, u0 + lay::ViewUnit::id), 1);
    assert_eq!(rv8(&m, u0 + lay::ViewUnit::relation), 1 | 2 | 4 | 8);
    assert_eq!(rv16(&m, u1 + lay::ViewUnit::id), 2);
    assert_eq!(rv8(&m, u1 + lay::ViewUnit::relation), 8);
    // an enemy's flags are cut to its mode, sonar and alive bits; its group and stockpile are 0
    assert_eq!(rv(&m, u1 + lay::ViewUnit::flags), 0x1000_0001);
    assert_eq!(rv(&m, u0 + lay::ViewUnit::flags), 0x1000_0021);
    assert_eq!(rv8(&m, u0 + lay::ViewUnit::ground), 1);
    assert_eq!(rv(&m, u0 + lay::ViewUnit::x) as i32, 10 << 16);
    assert_eq!(rv16(&m, u0 + lay::ViewUnit::heading), 0x4000);
    // the blips: every unit while mapping and sight are... both on here, so only the radar-flagged and the viewer's own
    assert_eq!(rv(&m, PV::blipCount), 1);
    // the sight cell of the grid: row 1 col 1 is in sight, the others mapped
    assert_eq!(rv8(&m, PV::sight + 9), 2);
    assert_eq!(rv8(&m, PV::sight), 1);
}

#[test]
fn a_controller_who_is_not_the_viewer_has_unseen_units_and_orders() {
    let mut w = World::basic(10);
    let m = w.m();
    w.g8(G::Game::localPlayer, 1);
    let vis = BLOCK_BASE + m.r32(w.game + G::Game::visibilityMask);
    for k in 0..32u32 {
        m.w16(vis + 2 * k, 3);
    }
    let fx = |v: i32| v << 16;
    let mine = w.unit(1, 0, fx(10), 0, fx(10));
    let theirs = w.unit(2, 1, fx(250), 0, fx(120));
    // one order in the controller's unit's first list
    let o = w.alloc(G::Order::SIZE);
    m.w8(o + G::Order::kind, 25);
    m.w32(o + G::Order::flags_42, 0x100508);
    m.w32(o + G::Order::ticks, 112);
    m.w32(o + G::Order::created, 5);
    m.w32(o + G::Order::pos, 1);
    m.w32(o + G::Order::pos + 4, 2);
    m.w32(o + G::Order::pos + 8, 3);
    m.w32(o + G::Order::target, World::off(mine));
    m.w32(theirs + G::Unit::list, World::off(o));
    let ex1 = BLOCK_BASE + m.r32(w.player(1) + G::Player::explored);
    m.w8(ex1, 1);
    let mut ctl = ViewCtl::new();
    let m = w.fill_with(&mut ctl);
    // the viewer's unit and the controller's unit are both in; the controller's is unseen (nothing of the viewer's sees it)
    assert_eq!(rv(&m, PV::unitCount), 2);
    let u1 = PV::units + lay::ViewUnit::SIZE;
    assert_eq!(rv8(&m, u1 + lay::ViewUnit::relation), 4 | 8 | 16);
    assert_eq!(rv(&m, u1 + lay::ViewUnit::pieceCount), 0);
    assert_eq!(rv(&m, u1 + lay::ViewUnit::orderCount), 1);
    assert_eq!(rv(&m, PV::orderCount), 1);
    let o0 = PV::orders;
    assert_eq!(rv8(&m, o0 + lay::ViewOrder::kind), 25);
    assert_eq!(rv16(&m, o0 + lay::ViewOrder::buildDefIndex), 112);
    assert_eq!(rv16(&m, o0 + lay::ViewOrder::target), 2);
    assert_eq!(rv(&m, PV::orderFlags), 0x100508);
    assert_eq!(rv(&m, o0 + lay::ViewOrder::created), 5);
    // the controller's own eye is on the cell (0,0)
    assert_eq!(rv8(&m, PV::sight) & 0x80, 0x80);
    assert_eq!(rv8(&m, PV::sight + 1) & 0x80, 0);
    // controllerAllied: player 1 is allied to itself
    assert_eq!(rv8(&m, PV::players + lay::ViewPlayer::SIZE + lay::ViewPlayer::controllerAllied), 1);
    // the controller's economy is in
    assert_eq!(f32::from_bits(rv(&m, PV::players + lay::ViewPlayer::SIZE + lay::ViewPlayer::metal)), 1000.0);
}

#[test]
fn a_projectile_in_sight_and_a_feature_are_listed() {
    let mut w = World::basic(2);
    let m = w.m();
    let vis = BLOCK_BASE + m.r32(w.game + G::Game::visibilityMask);
    for k in 0..32u32 {
        m.w16(vis + 2 * k, 1);
    }
    let ex0 = BLOCK_BASE + m.r32(w.player(0) + G::Player::explored);
    for k in 0..32u32 {
        m.w8(ex0 + k, 1);
    }
    // a weapon definition and a projectile of it
    let wd = w.game + G::Game::weapons + 5 * G::WeaponDef::SIZE;
    let pj = BLOCK_BASE + m.r32(w.game + G::Game::projectiles);
    w.g32(G::Game::projectileCount, 2);
    m.w32(pj + G::Projectile::type_, World::off(wd));
    m.w32(pj + G::Projectile::position, 64 << 16);
    m.w32(pj + G::Projectile::position + 4, 8 << 16);
    m.w32(pj + G::Projectile::position + 8, 40 << 16);
    m.w8(pj + G::Projectile::owner, 1);
    m.w32(pj + G::Projectile::spawnTick, 70);
    m.w32(pj + G::Projectile::time, 99);
    m.w16(pj + G::Projectile::groundHeightAvg, 0xfffe);
    // the second one is out of sight (x past the grid)
    let pj2 = pj + G::Projectile::SIZE;
    m.w32(pj2 + G::Projectile::position, 500 << 16);
    // a feature: the cell 3, 2 holds feature 1, a sprite with a spot of die
    let cells = BLOCK_BASE + m.r32(w.game + G::Game::cells);
    let c = cells + 13 * (2 * 16 + 3);
    m.w16(c + G::Cell::feature, 1);
    m.w8(c + G::Cell::flags, 1);
    m.w16(c + G::Cell::spot, 7);
    m.w8(c + G::Cell::height, 12);
    let feats = BLOCK_BASE + m.r32(w.game + G::Game::features);
    m.w16(feats + G::Feature::SIZE + G::Feature::flags16, 1);
    let spots = BLOCK_BASE + m.r32(w.game + G::Game::spots);
    m.w16(spots + 7 * G::FeatureSpot::SIZE + G::FeatureSpot::anim, 4);
    m.w16(spots + 7 * G::FeatureSpot::SIZE + G::FeatureSpot::shadow, 5);
    let mut ctl = ViewCtl::new();
    let m = w.fill_with(&mut ctl);
    assert_eq!(rv(&m, PV::projectileCount), 1);
    let p = PV::projectiles;
    assert_eq!(rv16(&m, p + lay::ViewProjectile::weaponIndex), 5);
    assert_eq!(rv8(&m, p + lay::ViewProjectile::owner), 1);
    assert_eq!(rv8(&m, p + lay::ViewProjectile::attackerOwner), 10);
    assert_eq!(rv(&m, p + lay::ViewProjectile::groundY) as i32, -2);
    assert_eq!(rv(&m, p + lay::ViewProjectile::time), 99);
    assert_eq!(rv(&m, PV::featureCount), 1);
    let f = PV::features;
    assert_eq!(rv16(&m, f + lay::ViewFeature::cellX), 3);
    assert_eq!(rv16(&m, f + lay::ViewFeature::cellZ), 2);
    assert_eq!(rv16(&m, f + lay::ViewFeature::featureIndex), 1);
    assert_eq!(rv8(&m, f + lay::ViewFeature::drawn), 1);
    assert_eq!(rv16(&m, f + lay::ViewFeature::frame), 4);
    assert_eq!(rv16(&m, f + lay::ViewFeature::shadowFrame), 5);
    assert_eq!(rv16(&m, f + lay::ViewFeature::spot), 7 | 0x800 | (2 << 12));
}

#[test]
fn events_are_judged_per_kind_at_the_end_of_the_tick() {
    use crate::events::Rec;
    let mut w = World::basic(10);
    let _own = w.unit(1, 0, 0, 0, 0);
    let _enemy = w.unit(2, 1, 0, 0, 0);
    let m = w.m();
    let rec = |kind: u16, a: [u32; 6]| Rec { kind, flags: 0, tick: 5, args: a };
    let rd = {
        let all = m.all();
        Rd::new(&all[..VIEW_BASE as usize], all)
    };
    let j = |r: &Rec| events::judge(&rd, w.game, 0, 0, r, false);
    assert!(j(&rec(1, [1, 0, 0, 0, 0, 0])), "the viewer's live unit speaks");
    assert!(!j(&rec(1, [2, 0, 0, 0, 0, 0])), "an enemy's does not");
    assert!(!j(&rec(1, [50, 0, 0, 0, 0, 0])), "a unit past the unit count does not");
    assert!(j(&rec(30, [0, 0, 0, 0, 1, 0])));
    assert!(!j(&rec(30, [0, 0, 0, 0, 2, 0])));
    assert!(j(&rec(31, [0, 0, 0, 0, 3, 0])));
    assert!(j(&rec(23, [0, 1, 0, 0, 0, 0])));
    assert!(!j(&rec(23, [1, 1, 0, 0, 0, 0])));
    assert!(j(&rec(12, [1, 1, 0, 0, 0, 0])));
    assert!(!j(&rec(12, [1, 1, 1, 0, 0, 0])));
    assert!(j(&rec(12, [1, 5, 0, 0, 0, 0])));
    assert!(!j(&rec(25, [1, 0, 0, 0, 0, 0])));
    assert!(j(&rec(26, [0, 0, 0, 0, 0, 0])));
    for k in [2u16, 13, 14, 21, 22, 33, 3, 11, 34, 35] {
        assert!(j(&rec(k, [9, 9, 9, 9, 9, 9])), "kind {k} always reaches");
    }
    // the removal's kind 1 needs only the owner
    m.w32(BLOCK_BASE + m.r32(w.game + G::Game::units) + G::Unit::SIZE + G::Unit::flags, 0);
    assert!(!events::judge(&rd, w.game, 0, 0, &rec(1, [1, 0, 0, 0, 0, 0]), false));
    assert!(events::judge(&rd, w.game, 0, 0, &rec(1, [1, 0, 0, 0, 0, 0]), true));
}

#[test]
fn frame_parts_hold_events_radar_index_poses_and_the_first_tick_messages() {
    use crate::events::Rec;
    use crate::play::frame_types::FPose;
    // a store whose Host is the world: build one around the memory
    let mut w = World::basic(10);
    let _own = w.unit(1, 0, 0, 0, 0);
    let m = w.m();
    // the unit has a model state whose pose is (bank, heading, pitch) = (1, 2, 3) and a kept picture
    let st = w.alloc(G::ModelState::SIZE);
    m.w16(st + G::ModelState::pos, 1);
    m.w16(st + G::ModelState::pos + 2, 2);
    m.w16(st + G::ModelState::pos + 4, 3);
    m.w32(st + G::ModelState::cacheDrawCount, 2);
    let ub = BLOCK_BASE + m.r32(w.game + G::Game::units);
    m.w32(ub + G::Unit::SIZE + G::Unit::state, World::off(st));

    let mut host = Host::new(m);
    host.game = w.game;
    host.sim = w.sim;
    let mut store = crate::wasm::Store::new(&crate::wasm::Engine::default(), host);
    let mut ctl = ViewCtl::new();
    let radar = |off: u32, kind: u16| vec![kind as u8, off as u8];
    let r = |kind: u16, flags: u16, tick: u32, a: [u32; 6]| Rec { kind, flags, tick, args: a };
    // the load's events: a speech of the viewer's unit and a radar snapshot, judged at once
    ctl.push_outside_events(&mut store, &[r(1, 0, 0, [1, 0, 0, 0, 0, 0]), r(34, 0, 0, [88, 0, 0, 0, 0, 0])], &radar, Outside::Load);
    // an event raised between frames, judged at the end of the next tick
    ctl.push_outside_events(&mut store, &[r(2, 0, 4, [7, 0, 0, 0, 0, 0])], &radar, Outside::Deferred);
    // the tick's events: a sound for the viewer, an unjudged particle kind, a radar snapshot, a sound of another player
    let recs = [r(30, 0, 5, [1, 0, 0, 0, 1, 0]), r(3, 0, 5, [4, 4, 4, 4, 4, 4]), r(35, 0, 5, [99, 0, 0, 0, 0, 0]), r(30, 0, 5, [2, 0, 0, 0, 2, 0])];
    ctl.end_of_tick(&mut store, 5, &recs, &radar);
    let parts = ctl.fill_frame(&mut store, 5, 1).unwrap();
    let kinds: Vec<(i32, u16)> = parts.events.iter().map(|e| (e.tick, u16::from_le_bytes([e.msg[0], e.msg[1]]))).collect();
    assert_eq!(kinds, vec![(0, 1), (0, 34), (4, 2), (5, 30), (5, 3), (5, 35)]);
    // the radar entries are numbered in the frame, their event's first argument is the index
    assert_eq!(parts.radar.len(), 2);
    assert_eq!(parts.radar[0].bytes, vec![34, 88]);
    assert_eq!(parts.radar[1].kind, 35);
    assert_eq!(u32::from_le_bytes(parts.events[1].msg[4..8].try_into().unwrap()), 0);
    assert_eq!(u32::from_le_bytes(parts.events[5].msg[4..8].try_into().unwrap()), 1);
    // the view's messages: the load's message kinds, the deferred sound and the tick's sound for the viewer
    let m = store.data().mem;
    assert_eq!(rv(&m, PV::messageCount), 3);
    assert_eq!(rv16(&m, PV::messages), 1);
    assert_eq!(rv16(&m, PV::messages + 28), 2);
    assert_eq!(rv16(&m, PV::messages + 56), 30);
    // the first scan of a unit with a model state lists a pose at its turn, with nothing dropped
    assert_eq!(parts.poses, vec![FPose { tick: 5, unit: 1, bank: 1, heading: 2, pitch: 3, dropped: 0 }]);
    // a second tick: nothing changed, no pose; the kept picture dropped: a pose with dropped
    ctl.end_of_tick(&mut store, 6, &[], &radar);
    assert!(ctl.take_parts().poses.is_empty());
    m.w32(st + G::ModelState::cacheDrawCount, 0);
    ctl.end_of_tick(&mut store, 7, &[], &radar);
    assert_eq!(ctl.take_parts().poses, vec![FPose { tick: 7, unit: 1, bank: 1, heading: 2, pitch: 3, dropped: 1 }]);
    // a draw moves the baseline: the turn the draw left is not listed afterwards
    m.w16(st + G::ModelState::pos, 9);
    ctl.after_draw(&mut store);
    ctl.end_of_tick(&mut store, 8, &[], &radar);
    assert!(ctl.take_parts().poses.is_empty());
}

/// The simulation poses a unit that is aimed at and leaves its kept picture (scripts.md, `PoseUnitModel`): the poses of the ticks after it.
#[test]
fn a_live_session_drops_a_picture_of_another_turn() {
    let picture = |live: bool| {
        let mut w = World::basic(10);
        let _own = w.unit(1, 0, 0, 0, 0);
        let m = w.m();
        // a model whose root piece is in the kept picture, posed at 0 0 0
        let st = w.alloc(G::ModelState::SIZE);
        let root = w.alloc(G::ModelPiece::SIZE);
        m.w16(root + G::ModelPiece::flags, 7);
        m.w32(st + G::ModelState::root, World::off(root));
        let u = BLOCK_BASE + m.r32(w.game + G::Game::units) + G::Unit::SIZE;
        m.w32(u + G::Unit::state, World::off(st));
        m.w16(u + G::Unit::id, 1);
        let mut host = Host::new(m);
        host.game = w.game;
        host.sim = w.sim;
        let mut store = crate::wasm::Store::new(&crate::wasm::Engine::default(), host);
        let mut ctl = ViewCtl::new();
        if live {
            ctl.follow_pictures();
        }
        // a draw of the unit, then ticks that pose it: the turn each leaves, and what the module is told
        let draw = |ctl: &mut ViewCtl, store: &mut _, heading: i16, fresh: bool| {
            ctl.poses.drawn(1, 1, [0, heading, 0], fresh);
            m.w32(st + G::ModelState::cacheDrawCount, 1);
            ctl.after_draw(store);
        };
        let tick = |ctl: &mut ViewCtl, store: &mut _, heading: i16| {
            m.w16(st + G::ModelState::pos + 2, heading as u16);
            ctl.end_of_tick(store, 5, &[], &|_, _| Vec::new());
            ctl.take_parts().poses.iter().map(|p| (p.heading, p.dropped)).collect::<Vec<_>>()
        };
        draw(&mut ctl, &mut store, 0, true);
        let mut told = vec![tick(&mut ctl, &mut store, 7)];
        // small steps add up: the picture is still the one made at 0
        draw(&mut ctl, &mut store, 7, false);
        told.push(tick(&mut ctl, &mut store, 14));
        // not drawn since: told once
        told.push(tick(&mut ctl, &mut store, 500));
        draw(&mut ctl, &mut store, 500, false);
        told.push(tick(&mut ctl, &mut store, 500));
        told.push(tick(&mut ctl, &mut store, -500));
        // a root piece that is not in the picture leaves it
        draw(&mut ctl, &mut store, -500, false);
        m.w16(root + G::ModelPiece::flags, 5);
        told.push(tick(&mut ctl, &mut store, 900));
        told
    };
    assert_eq!(picture(true), [vec![(7, 0)], vec![(14, 1)], vec![(500, 0)], vec![], vec![(-500, 1)], vec![(900, 0)]]);
    // a scripted run lists the poses as the recordings have them
    assert_eq!(picture(false), [vec![(7, 0)], vec![(14, 0)], vec![(500, 0)], vec![], vec![(-500, 0)], vec![(900, 0)]]);
}

#[test]
fn debris_with_geometry_and_a_texture_name() {
    let mut w = World::basic(2);
    let m = w.m();
    let g = w.game;
    // debris slot 2 with 8 vertices and 6 faces: five textured (one by animation), one filled
    let slot = g + G::Game::slots + 2 * G::DebrisPiece::SIZE;
    m.w32(slot + G::DebrisPiece::vertexCount, 8);
    m.w32(slot + G::DebrisPiece::faceCount, 6);
    m.w32(slot + G::DebrisPiece::firstFace, 0xffff_ffff);
    for k in 0..8u32 {
        for c in 0..3u32 {
            m.w32(g + G::Game::vertices + 2 * 96 + 12 * k + 4 * c, (k * 10 + c) as u32);
        }
    }
    // an animation "stone2" with one frame, in a loaded GAF
    let seq = w.alloc(64);
    m.write(seq + 8, b"stone2");
    let idx = w.alloc(8);
    m.w16(idx, 0);
    m.w16(idx + 2, 1);
    m.w16(idx + 4, 2);
    m.w16(idx + 6, 3);
    for f in 0..6u32 {
        let face = g + G::Game::frames + 2 * 6 * 32 + f * 32;
        m.w32(face + G::Face::nverts, 4);
        m.w32(face + G::Face::vindex, idx);
        if f == 5 {
            m.w32(face + G::Face::flags, 1);
            m.w32(face + G::Face::color, 0x1234);
        } else {
            m.w32(face + G::Face::flags, 2);
            m.w32(face + G::Face::tex + G::GafRef::src, seq);
            m.w16(face + G::Face::tex, f as u16 + 3);
        }
    }
    m.w32(g + G::Game::debris + G::Debris::obj, World::off(slot));
    w.g32(G::Game::count_1491b, 1);
    // an explosion with a sprite: ref1.src = Game.src3 (index 3)
    w.g32(G::Game::src3, 0x5555);
    let d1 = g + G::Game::debris + G::Debris::SIZE;
    m.w32(d1 + G::Debris::ref1 + 8, 0x5555);
    m.w16(d1 + G::Debris::ref1, 9);
    w.g32(G::Game::count_1491b, 2);
    let mut ctl = ViewCtl::new();
    let m = w.fill_with(&mut ctl);
    assert_eq!(rv(&m, PV::debrisCount), 2);
    assert_eq!(rv(&m, PV::debrisVertexCount), 8);
    assert_eq!(rv(&m, PV::debrisFaceCount), 6);
    assert_eq!(rv(&m, PV::debrisIndexCount), 24);
    assert_eq!(rv(&m, PV::textureCount), 1);
    assert_eq!(m.read(VIEW_BASE + PV::textures as u32, 7), b"stone2\0");
    let d0 = PV::debris;
    assert_eq!(rv(&m, d0 + lay::ViewDebris::vertexCount), 8);
    assert_eq!(rv(&m, d0 + lay::ViewDebris::faceCount), 6);
    assert_eq!(rv16(&m, d0 + lay::ViewDebris::sprite), 0xffff);
    let d1o = PV::debris + lay::ViewDebris::SIZE;
    assert_eq!(rv16(&m, d1o + lay::ViewDebris::sprite), 3);
    assert_eq!(rv16(&m, d1o + lay::ViewDebris::frame), 9);
    assert_eq!(rv(&m, d1o + lay::ViewDebris::vertexCount), 0);
    let f0 = PV::debrisFaces;
    assert_eq!(rv8(&m, f0 + lay::ViewDebrisFace::kind), 2);
    assert_eq!(rv16(&m, f0 + lay::ViewDebrisFace::frame), 3);
    assert_eq!(rv16(&m, f0 + lay::ViewDebrisFace::texture), 0);
    let f5 = PV::debrisFaces + 5 * lay::ViewDebrisFace::SIZE;
    assert_eq!(rv8(&m, f5 + lay::ViewDebrisFace::kind), 1);
    assert_eq!(rv(&m, f5 + lay::ViewDebrisFace::colour), 0x34);
    assert_eq!(rv(&m, f5 + lay::ViewDebrisFace::firstIndex), 20);
    assert_eq!(rv16(&m, PV::debrisIndices + 2 * 3), 3);
    assert_eq!(m.r32(VIEW_BASE + PV::debrisVertices as u32 + 12 * 3 + 4), 31);
}


/// `cargo test --release fill_speed -- --ignored --nocapture`: the time of a fill of 5000 units on a 256 by 256 map.
#[test]
#[ignore]
fn fill_speed() {
    let mut w = World::basic(5000);
    let m = w.m();
    // a big enough map: the cells and the visibility of 256 x 256
    let cells = w.alloc(13 * 65536);
    w.g32(G::Game::cells, World::off(cells));
    for i in 0..65536u32 {
        m.w16(cells + 13 * i + G::Cell::feature, if i % 7 == 0 { 1 } else { 0xffff });
    }
    w.g32(G::Game::width, 256);
    w.g32(G::Game::height, 256);
    let vis = w.alloc(2 * 128 * 128);
    w.g32(G::Game::visibilityMask, World::off(vis));
    for k in 0..128 * 128u32 {
        m.w16(vis + 2 * k, 3);
    }
    for i in 0..2u32 {
        let p = w.player(i);
        m.w32(p + G::Player::exploredWidth, 128);
        m.w32(p + G::Player::exploredHeight, 128);
        let ex = w.alloc(128 * 128);
        m.w32(p + G::Player::explored, World::off(ex));
        for k in 0..128 * 128u32 {
            m.w8(ex + k, 1);
        }
    }
    for s in 1..=5000u32 {
        w.unit(s, (s % 2) as u8, ((s * 37) % 4000) as i32 * 65536, 0, ((s * 91) % 4000) as i32 * 65536);
    }
    let mut ctl = ViewCtl::new();
    let t = std::time::Instant::now();
    for _ in 0..20 {
        w.fill_with(&mut ctl);
    }
    let per = t.elapsed() / 20;
    let m = w.m();
    let t = std::time::Instant::now();
    let h = view_row_hash(&m);
    eprintln!("fill: {per:?} for {} units, {} features; hash {:?} ({h:x})", rv(&m, PV::unitCount), rv(&m, PV::featureCount), t.elapsed());
}

// ------------------------------------------------------------------ the recorded presentation inputs

struct RecFrame {
    frame: u32,
    tick: u32,
    steps: u32,
    events: Vec<(i32, [u8; 28])>,
    radar: usize,
    /// The S of the frame's view (None: no view).
    s: Option<Vec<u8>>,
}

/// Reads `presentation.bin.xz` of a scenario (unpacked by python3's lzma, for a test only); None when it is not there.
fn recording(scenario: &str) -> Option<Vec<RecFrame>> {
    let src = format!("/data/reference/presentation/{scenario}/presentation.bin.xz");
    if !std::path::Path::new(&src).exists() {
        return None;
    }
    let tmp = std::env::temp_dir().join(format!("view-test-{}-{scenario}.bin", std::process::id()));
    let st = std::process::Command::new("python3")
        .args(["-I", "-c", "import lzma,sys; open(sys.argv[2],'wb').write(lzma.open(sys.argv[1]).read())", &src, tmp.to_str().unwrap()])
        .status()
        .ok()?;
    if !st.success() {
        return None;
    }
    let d = std::fs::read(&tmp).ok()?;
    let _ = std::fs::remove_file(&tmp);
    let u32at = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    let mut at = 20300usize;
    let mut out = Vec::new();
    let mut prev: Option<Vec<u8>> = None;
    while at + 32 <= d.len() {
        let mode = d[at + 2];
        let (frame, tick, steps, ni, m, k, p) = (u32at(at + 4), u32at(at + 8), u32at(at + 12), u32at(at + 16) as usize, u32at(at + 20) as usize, u32at(at + 24) as usize, u32at(at + 28) as usize);
        at += 32 + 12 * ni;
        let mut events = Vec::new();
        for _ in 0..m {
            let t = i32::from_le_bytes(d[at..at + 4].try_into().unwrap());
            events.push((t, <[u8; 28]>::try_from(&d[at + 4..at + 32]).unwrap()));
            at += 32;
        }
        for _ in 0..k {
            at += 12 + u32at(at + 8) as usize;
        }
        at += 16 * p;
        let s = match mode {
            0 => None,
            1 => {
                let n = u32at(at) as usize;
                let v = d[at + 4..at + 4 + n].to_vec();
                at += 4 + n;
                Some(v)
            }
            2 => {
                let n = u32at(at) as usize;
                let r = u32at(at + 4) as usize;
                at += 8;
                let mut v = prev.clone().unwrap_or_default();
                v.resize(n, 0);
                for _ in 0..r {
                    let (o, l) = (u32at(at) as usize, u32at(at + 4) as usize);
                    v[o..o + l].copy_from_slice(&d[at + 8..at + 8 + l]);
                    at += 8 + l;
                }
                Some(v)
            }
            _ => prev.clone(),
        };
        if s.is_some() {
            prev = s.clone();
        }
        out.push(RecFrame { frame, tick, steps, events, radar: k, s });
    }
    Some(out)
}

#[test]
fn the_messages_of_a_recorded_view_are_the_message_kind_events_of_its_last_tick() {
    let mut frames_checked = 0;
    let mut with_messages = 0;
    for sc in ["load-input", "ui-message-keys", "ui-share-chat", "ui-click-select", "ui-dialogs", "view-speed", "ui-big-selection-b", "ui-watch-notice", "view-steps", "ui-score-panel"] {
        let Some(frames) = recording(sc) else { continue };
        let mut carry: Vec<[u8; 28]> = Vec::new();
        let mut seen_view = false;
        for f in &frames {
            // the radar events of a frame number the frame's snapshots from 0
            let mut next = 0u32;
            for (_, m) in &f.events {
                let kind = u16::from_le_bytes([m[0], m[1]]);
                if kind == 34 || kind == 35 {
                    assert_eq!(u32::from_le_bytes(m[4..8].try_into().unwrap()), next, "{sc} frame {}: radar index", f.frame);
                    next += 1;
                }
            }
            assert_eq!(next as usize, f.radar, "{sc} frame {}: a radar event for each snapshot", f.frame);
            let Some(s) = &f.s else {
                // the load's events: judged when raised, they are in the first view's messages too
                carry.extend(f.events.iter().filter(|(t, m)| *t == 0 && events::is_message_kind(u16::from_le_bytes([m[0], m[1]]))).map(|(_, m)| *m));
                continue;
            };
            if f.steps == 0 {
                continue;
            }
            let region = region_from_s(s);
            let n = u32::from_le_bytes(region[PV::messageCount..PV::messageCount + 4].try_into().unwrap()) as usize;
            // the events of the frame's last tick; with one step also those raised before it (tick - 1)
            // (a pass of several ticks holds them in its first tick's view, not in the frame's)
            let held = std::mem::take(&mut carry);
            let mut want: Vec<[u8; 28]> = if seen_view || f.steps > 1 { Vec::new() } else { held };
            seen_view = true;
            want.extend(f
                .events
                .iter()
                .filter(|(t, m)| events::is_message_kind(u16::from_le_bytes([m[0], m[1]])) && (*t as u32 == f.tick || (f.steps == 1 && *t as u32 == f.tick - 1) || f.frame == 0))
                .map(|(_, m)| *m));
            let got: Vec<[u8; 28]> = (0..n).map(|i| region[PV::messages + 28 * i..PV::messages + 28 * i + 28].try_into().unwrap()).collect();
            assert_eq!(got, want, "{sc} frame {} tick {}", f.frame, f.tick);
            frames_checked += 1;
            with_messages += (n > 0) as usize;
        }
    }
    eprintln!("{frames_checked} frames checked, {with_messages} with messages");
}

#[test]
#[allow(clippy::erasing_op)] fn moved_weapon_build_order_target_and_resources_of_the_viewers_units() {
    let mut w = World::basic(10);
    let m = w.m();
    let vis = BLOCK_BASE + m.r32(w.game + G::Game::visibilityMask);
    for k in 0..32u32 {
        m.w16(vis + 2 * k, 3);
    }
    let a = w.unit(1, 0, 0, 0, 0);
    let b = w.unit(2, 0, 0, 0, 0);
    // unit 1 has a motion that moved at the tick that ended (77); unit 2 has a motion that moved before
    for (u, last) in [(a, 77u32), (b, 70)] {
        let mo = w.alloc(G::UnitMotion::SIZE);
        m.w32(mo + G::UnitMotion::lastMoveTick, last);
        m.w32(u + G::Unit::motion, World::off(mo));
    }
    // a weapon-build order in list2 of unit 1: slot 1, progress 30 of a reload of 60; a first order that targets unit 2
    let wd = w.game + G::Game::weapons + 3 * G::WeaponDef::SIZE;
    m.w16(wd + G::WeaponDef::reloadTime, 60);
    m.w32(a + G::Unit::weapon + 28, World::off(wd));
    let o2 = w.alloc(G::Order::SIZE);
    m.w8(o2 + G::Order::kind, 13);
    m.w32(o2 + G::Order::flags_42, 0xc0140);
    m.w32(o2 + G::Order::ticks, 1);
    m.w32(o2 + G::Order::progress, 30);
    m.w32(a + G::Unit::list2, World::off(o2));
    let o1 = w.alloc(G::Order::SIZE);
    m.w8(o1 + G::Order::kind, 6);
    m.w32(o1 + G::Order::flags_42, 0x280 | 0x8);
    m.w32(o1 + G::Order::target, World::off(b));
    m.w32(a + G::Unit::list, World::off(o1));
    // the economy's region: the account of slot 1 has made 25 energy and 1 metal at the last settlement
    let region = w.alloc(48 * 12);
    m.w32(region + 48 + 16, 25f32.to_bits());
    m.w32(region + 48 + 40, 1f32.to_bits());
    m.w32(region + 48 + 44, 2f32.to_bits());
    let mut ctl = ViewCtl::new();
    let env = fill::Env { game: w.game, sim: w.sim, econ_region: region };
    ctl.fill_region(m, &env);
    let u0 = PV::units;
    let u1 = PV::units + lay::ViewUnit::SIZE;
    assert_eq!(rv8(&m, u0 + lay::ViewUnit::moved), 1);
    assert_eq!(rv8(&m, u1 + lay::ViewUnit::moved), 0);
    assert_eq!(rv8(&m, u0 + lay::ViewUnit::weaponBuild), 50);
    assert_eq!(rv8(&m, u0 + lay::ViewUnit::orderKind), 6);
    assert_eq!(rv16(&m, u0 + lay::ViewUnit::orderTarget), 3);
    assert_eq!(f32::from_bits(rv(&m, u0 + lay::ViewUnit::energyMake)), 25.0);
    assert_eq!(f32::from_bits(rv(&m, u0 + lay::ViewUnit::metalMake)), 1.0);
    assert_eq!(f32::from_bits(rv(&m, u0 + lay::ViewUnit::metalUse)), 2.0);
    assert_eq!(rv8(&m, u0 + lay::ViewUnit::stockpile), 0);
    // the controller's unit rows list both order lists: first list at 0, second at 1
    assert_eq!(rv(&m, PV::orderCount), 2);
    assert_eq!(rv(&m, PV::units + lay::ViewUnit::SIZE * 0 + lay::ViewUnit::firstOrder), 0);
    assert_eq!(rv(&m, PV::unitsMore + lay::ViewUnitMore::firstOrder2), 1);
    assert_eq!(rv(&m, PV::unitsMore + lay::ViewUnitMore::orderCount2), 1);
    assert_eq!(rv8(&m, PV::orders + lay::ViewOrder::SIZE + lay::ViewOrder::kind), 13);
    assert_eq!(rv(&m, PV::orderFlags + 4), 0xc0140);
    assert_eq!(rv16(&m, PV::orders + lay::ViewOrder::SIZE + lay::ViewOrder::buildDefIndex), 1); // a stockpile order (flags 0x100): the weapon slot
}

#[test]
fn a_view_above_the_stock_unit_limit_holds_every_unit_and_says_the_same() {
    use super::tables::{self, Tables};
    let fx = |v: i32| v << 16;
    // `n` units of the viewer, each with an order, in a memory of the host's whole size
    let world = |n: u32, limit: u16| {
        let mut w = World::basic(n);
        w.mem.resize(crate::play::host::HOST_PAGES as usize * 65536, 0);
        w.g16(G::Game::maxUnits, limit);
        for i in 1..=n {
            let u = w.unit(i, 0, fx(i as i32 % 200), 0, fx(10));
            let o = w.alloc(G::Order::SIZE);
            let m = w.m();
            m.w8(o + G::Order::kind, 25);
            m.w32(o + G::Order::flags_42, i);
            m.w32(u + G::Unit::list, World::off(o));
        }
        w
    };
    // the same state: S is the same bytes wherever the tables are
    let stock = world(40, 250).fill();
    let mut w = world(40, 3200);
    assert_eq!(w.fill(), stock);
    // the record says where they are, and goes when the next match of the machine is a stock one
    let m = w.m();
    let t = Tables::of_limit(3200);
    assert_eq!(rv(&m, tables::RECORD), tables::MARK);
    assert_eq!(rv16(&m, t.units + 39 * lay::ViewUnit::SIZE), 40);
    assert_eq!(rv(&m, t.order_flags + 39 * 4), 40);
    w.g16(G::Game::maxUnits, 250);
    assert_eq!(w.fill(), stock);
    assert_eq!(rv(&w.m(), tables::RECORD), 0);
    // more units than the kit's view holds
    let mut w = world(6000, 600);
    let s = w.fill();
    let m = w.m();
    assert_eq!((rv(&m, PV::unitCount), rv(&m, PV::orderCount), rv(&m, PV::blipCount)), (6000, 6000, 6000));
    let last = Tables::of_limit(600).units + 5999 * lay::ViewUnit::SIZE;
    assert_eq!(rv16(&m, last), 6000);
    let h = view_row_hash(&m);
    m.w16(VIEW_BASE + last as u32, 1);
    assert_ne!(view_row_hash(&m), h, "the hash reads the far tables");
    assert_eq!(s.len(), stock.len() + 5960 * (lay::ViewUnit::SIZE + lay::ViewOrder::SIZE + lay::ViewBlip::SIZE + lay::ViewUnitMore::SIZE + 4));
}
