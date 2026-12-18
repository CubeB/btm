//! The live loop (engine-play.md 4.11): menus, a match paced by a clock, its end, and the menus again.
use super::super::present::display::LiveOp;
use super::super::routes::Module;
use super::super::run::setup_game_record;
use super::super::scenario;
use super::*;
use std::time::{Duration, Instant, SystemTime};

/// What one `Frame` call drew and asked for.
pub struct Packet {
    pub frame: u32,
    pub tick: u32,
    pub steps: u32,
    pub ops: Vec<LiveOp>,
    pub cursor: String,
    /// Lines of the sound log.
    pub sounds: Vec<String>,
    /// The map of a match that has just been loaded.
    pub map: Option<String>,
}

pub trait Front {
    /// The input of the next frame (at most one mouse and one key event).
    fn input(&mut self, frame: u32) -> Vec<FInput>;
    /// False ends the session.
    fn present(&mut self, p: Packet) -> bool;
    /// Blocks while the window has no focus; false ends the session.
    fn wait_active(&mut self) -> bool;
    /// False runs as fast as it can, one tick a frame.
    fn realtime(&self) -> bool;
    /// The wait for the frame's thirtieth of a second is over: its work starts.
    fn paced(&mut self) {}
    /// The first value of the display size option, which the matches are shown at; the menus are 640 by 480.
    fn display_size(&self) -> (i32, i32) {
        (640, 480)
    }
}

const UNIT: Duration = Duration::from_nanos(1_000_000_000 / 30);

struct Clock {
    start: Instant,
    last_frame: u64,
    last_pace: u64,
    owed: f32,
    streak: i16,
}

impl Clock {
    fn units(&self) -> u64 {
        (self.start.elapsed().as_millis() as u64) * 30 / 1000
    }

    fn ticks<C: AsContextMut<Data = Host>>(&mut self, c: &mut C) -> u32 {
        let now = self.units();
        let d = now - self.last_pace;
        self.last_pace = now;
        let h = host(c);
        let (s, game) = (h.g16(L::Game::effectiveGameSpeed), h.g16(L::Game::gameSpeed));
        let x = d as f64 * (s as f64 * 0.1) + self.owed as f64;
        let n = x.floor().max(0.0);
        self.owed = (x - n) as f32;
        if n > 5.0 {
            self.streak += 1;
            if self.streak > 10 {
                self.streak = 0;
                if s > 1 {
                    h.gw16(L::Game::effectiveGameSpeed, s - 1);
                }
            }
            return 5;
        }
        self.streak -= 1;
        if self.streak < -100 {
            self.streak = 0;
            if s < game {
                h.gw16(L::Game::effectiveGameSpeed, s + 1);
            }
        }
        n as u32
    }
}

/// The state before the first match, which each later match starts from. The presentation module's memory is not part of it.
struct Fresh {
    low: Vec<u8>,
    block: Vec<u8>,
    load: Vec<(u32, Vec<u8>)>,
    alloc_top: u32,
    alloc_live: std::collections::HashMap<u32, u32>,
    load_top: u32,
    load_mark: u32,
    regions: Vec<u32>,
    speed: u16,
}

const PRES_WINDOW: u32 = 688128;

impl Fresh {
    fn take(h: &Host) -> Fresh {
        Fresh {
            low: h.mem.read(0, PRES_WINDOW as usize),
            block: h.mem.read(BLOCK_BASE, (h.alloc_top - BLOCK_BASE) as usize),
            load: h.load_used().into_iter().map(|(a, n)| (a, h.mem.read(a, n as usize))).collect(),
            alloc_top: h.alloc_top,
            alloc_live: h.alloc_live.clone(),
            load_top: h.load_top,
            load_mark: h.load_mark,
            regions: h.mods.iter().map(|m| m.region).collect(),
            speed: h.g16(L::Game::gameSpeed),
        }
    }

    fn restore(&self, h: &mut Host) {
        h.mem.fill(BLOCK_BASE, (h.alloc_top - BLOCK_BASE) as usize, 0);
        for (a, n) in h.load_used() {
            h.mem.fill(a, n as usize, 0);
        }
        h.mem.write(0, &self.low);
        h.mem.write(BLOCK_BASE, &self.block);
        for (a, d) in &self.load {
            h.mem.write(*a, d);
        }
        h.alloc_top = self.alloc_top;
        h.alloc_live = self.alloc_live.clone();
        h.alloc_free.clear();
        h.load_top = self.load_top;
        h.load_mark = self.load_mark;
        h.load_depth = 0;
        for (m, r) in h.mods.iter_mut().zip(&self.regions) {
            m.region = *r;
        }
        h.sweet_memo.clear();
        h.pose_key.clear();
        h.tex_gafs.clear();
        h.arena_top = 0;
        h.queue = crate::events::Queue::new();
        h.collected.clear();
        for q in h.inbox.iter_mut() {
            q.clear();
        }
        h.set_game_tick(0);
    }
}

fn seed() -> u32 {
    let d = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    d.as_secs() as u32 ^ d.subsec_nanos()
}

struct Live<'f, F: Front> {
    front: &'f mut F,
    clock: Clock,
    next: Instant,
    map: Option<String>,
}

enum Next {
    Go(present::FrameOutcome),
    Quit,
}

impl<F: Front> Live<'_, F> {
    /// Waits for the next thirtieth of a second.
    fn pace(&mut self) -> bool {
        if !self.front.wait_active() {
            return false;
        }
        if self.front.realtime() {
            let now = Instant::now();
            if now < self.next {
                std::thread::sleep(self.next - now);
            } else if now - self.next > UNIT * 3 {
                self.next = now;
            }
            self.next += UNIT;
        }
        self.front.paced();
        true
    }

    fn frame<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, s: &mut Sess, tick: u32, steps: u32, view: bool, ev: i32) -> Result<Next, String> {
        let now = self.clock.units();
        s.frame_time = if self.front.realtime() { (now - self.clock.last_frame).min(30) as i32 } else { 1 };
        self.clock.last_frame = now;
        let inputs = self.front.input(s.frame + 1);
        s.pending_inputs.extend(inputs.into_iter().map(|e| (e, 0)));
        {
            let st = host(c).present.get_or_insert_with(Default::default);
            st.display.clear();
            st.sound.clear();
            st.ui.clear();
            st.commands.clear();
            st.scopes.clear();
        }
        let out = s.draw(c, tick, steps, view, ev)?;
        let st = host(c).present.get_or_insert_with(Default::default);
        let p = Packet {
            frame: s.frame,
            tick,
            steps,
            ops: st.disp.live.replace(Vec::new()).unwrap_or_default(),
            cursor: st.disp.frame.cursor.clone(),
            sounds: std::mem::take(&mut st.sound),
            map: self.map.take(),
        };
        if !self.front.present(p) {
            return Ok(Next::Quit);
        }
        s.apply_requests(c, &out)?;
        Ok(Next::Go(out))
    }

    /// Frames with no match until the module starts one. None: the session ends.
    fn menus<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, s: &mut Sess, tick: u32) -> Result<Option<present::MatchRecord>, String> {
        loop {
            if !self.pace() {
                return Ok(None);
            }
            let Next::Go(out) = self.frame(c, s, tick, 0, false, 0)? else { return Ok(None) };
            for r in out.requests {
                if let Request::StartMatch(m) = r {
                    return Ok(Some(m));
                }
            }
            if out.ret != 0 {
                return Ok(None);
            }
        }
    }

    /// Plays a loaded match. False: the session ends.
    fn play<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, sc: &Scenario, st: &Setup, s: &mut Sess) -> Result<bool, String> {
        let mut n = 0u32;
        self.clock.last_pace = self.clock.units();
        self.clock.owed = 0.0;
        self.clock.streak = 0;
        loop {
            if !self.pace() {
                return Ok(false);
            }
            let mut digest = Digest::new();
            tick::drain(c, &mut digest, "outside");
            s.push_outside(c, Outside::Deferred);
            let steps = if s.paused {
                self.clock.last_pace = self.clock.units();
                0
            } else if self.front.realtime() {
                self.clock.ticks(c)
            } else {
                1
            };
            for _ in 0..steps {
                n += 1;
                let h = host(c);
                h.set_game_tick(n);
                h.in_tick = false;
                tick::before_step(c, sc, st.game_type, n);
                tick::logic(c, &mut digest).map_err(|e| err(c, e))?;
                tick::drain(c, &mut digest, "sharing");
                let (recs, radar) = take_collected(c);
                let i = Cell::new(0usize);
                s.view.end_of_tick(c, n, &recs, &|_, _| {
                    let k = i.get();
                    i.set(k + 1);
                    radar.get(k).cloned().unwrap_or_default()
                });
            }
            let over = tick::match_over(host(c));
            let ev = if over {
                2
            } else if s.first_view && steps > 0 {
                1
            } else {
                0
            };
            // The first view has to be of a tick that has run.
            if s.first_view && steps == 0 {
                continue;
            }
            s.first_view = false;
            let Next::Go(out) = self.frame(c, s, n, steps, true, ev)? else { return Ok(false) };
            if out.ret != 0 {
                return Ok(false);
            }
            if over {
                removal::remove_match(c, &mut digest)?;
                s.push_outside(c, Outside::Removal);
                return Ok(true);
            }
        }
    }
}

/// Mounts every archive: one `mount` takes ten `.hpi` files, and the campaign menu reads maps before the mission module mounts the rest.
pub fn mount_all(files: &mut files::vfs::GameFiles) {
    let mut n = 0;
    while files.mount().mounted.len() > n {
        n = files.archive_count();
    }
}

/// Plays a session against the game in `game` until the player quits.
pub fn run<F: Front>(game: &str, front: &mut F) -> Result<(), String> {
    let mut m = Machine::new_with(true)?;
    m.init_state();
    let r = session(&mut m.store, game, front);
    // `CORE_PROFILE=1`: where the session's time went
    crate::play::run::print_profile(&mut m.store);
    r
}

fn session<F: Front>(c: &mut crate::wasm::Store<Host>, game: &str, front: &mut F) -> Result<(), String> {
    let mut files = files::vfs::GameFiles::new(game);
    mount_all(&mut files);
    let mut sc = scenario::parse("live", &format!("frontend 1\ngame_seed {}\ncrt_seed {}\nview_seed {}\nticks 1000\n", seed() >> 1, seed() >> 1, seed() >> 1))?;
    sc.after_end = Some(1);
    {
        let h = host(c);
        h.files = Some(files);
        h.rng.main = sc.crt_seed;
        h.gw16(L::Game::uiOptionFlags, 0x000c);
    }
    setup::load_sides(c);
    setup::alloc_records(c)?;
    host(c).load_depth += 1;
    call_void(c, Module::Orders, "RegisterAllOrderTypes", &[]).map_err(|e| err(c, e))?;
    let h = host(c);
    h.load_depth -= 1;
    h.load_mark = h.load_top;
    let fresh = Fresh::take(host(c));

    let sides = setup::load_sides(c);
    {
        let p = host(c).present.get_or_insert_with(Default::default);
        p.sides = sides.iter().map(|x| String::from_utf8_lossy(&x.name).into_owned()).collect();
        p.disp.live = Some(Vec::new());
    }
    let (width, height) = front.display_size();
    let rec = LoadRecord { view_seed: sc.view_seed as i32, width, height, crt_seed: sc.crt_seed as i32, ..Default::default() };
    present::load(c, &rec)?;
    let mut live = Live { front, clock: Clock { start: Instant::now(), last_frame: 0, last_pace: 0, owed: 0.0, streak: 0 }, next: Instant::now(), map: None };
    let mut s = new_sess(&sc);
    let mut last_tick = 0;
    let mut played = false;
    loop {
        let Some(rec) = live.menus(c, &mut s, last_tick)? else { return Ok(()) };
        let mut msc = scenario_from_record(&sc, &rec);
        msc.game_seed = seed();
        let mut map = msc.map.clone();
        if let (1, Some(camp)) = (rec.game_type, &rec.campaign) {
            let (name, file) = campaign_mission(host(c), camp, rec.los_type - 1).ok_or(format!("campaign {camp:?} has no mission number {}", rec.los_type))?;
            (msc.map, map) = (Some(name), Some(file));
        }
        eprintln!("match: {:?}, {:?}, map {:?}", rec.campaign.as_deref().unwrap_or("skirmish"), msc.map.as_deref().unwrap_or(""), map.as_deref().unwrap_or(""));
        if played {
            fresh.restore(host(c));
        }
        played = true;
        let sides = setup::load_sides(c);
        let mut st = setup::setup_match(c, &msc, sides)?;
        setup_game_record(c, &msc, &mut st)?;
        if st.game_type != 3 {
            host(c).gw16(L::Game::netGameFlags, 0x000c);
        }
        let speed = if fresh.speed == 0 { 10 } else { fresh.speed };
        if host(c).g16(L::Game::gameSpeed) == 0 {
            host(c).gw16(L::Game::gameSpeed, speed);
            host(c).gw16(L::Game::effectiveGameSpeed, speed);
        }
        host(c).collect = true;
        let mut digest = Digest::new();
        load::load_match(c, &msc, &st, &mut digest)?;
        host(c).present.get_or_insert_with(Default::default).match_started();
        let mut ms = new_sess(&msc);
        ms.frame = s.frame;
        live.map = map;
        ms.push_outside(c, Outside::Load);
        for _ in 0..2 {
            if let Next::Quit = live.frame(c, &mut ms, 0, 0, false, 0)? {
                return Ok(());
            }
        }
        if !live.play(c, &msc, &st, &mut ms)? {
            return Ok(());
        }
        last_tick = host(c).tick;
        s = new_sess(&sc);
        s.frame = ms.frame;
        s.view = ms.view;
    }
}

/// The name of a campaign's mission `index` and its map file's name without the extension.
fn campaign_mission(h: &Host, campaign: &str, index: i32) -> Option<(String, String)> {
    let files::vfs::LoadOutcome::Data(d) = h.files.as_ref()?.load(format!("camps\\{campaign}.tdf").as_bytes()) else { return None };
    let doc = files::tdf::Document::parse(&d).ok()?;
    let sec = doc.root().section(format!("MISSION{index}"))?;
    let text = |k: &str| sec.raw_value(k).map(|v| v.iter().map(|b| *b as char).collect::<String>());
    let file = text("missionfile")?;
    let base = file.rsplit('\\').next().unwrap_or(&file);
    Some((text("missionname")?, base.rsplit_once('.').map_or(base, |p| p.0).to_string()))
}
