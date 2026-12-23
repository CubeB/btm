//! The live loop (engine-play.md 4.11): menus, a match paced by a clock, its end, and the menus again.
use super::super::present::display::LiveOp;
use super::super::routes::Module;
use super::super::run::setup_game_record;
use super::super::scenario;
use super::*;
use std::time::{Duration, Instant, SystemTime};

/// What one `Frame` call drew and asked for.
#[derive(Default)]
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
    /// What the unsynced scripts ask of the effects pass; None shows the frame as it is.
    pub fx: Option<Box<crate::play::fx::Fx>>,
    /// The sounds the unsynced scripts start; each has its line in `sounds` too, of the kind `client_sound`.
    pub client_sounds: Vec<crate::play::fx::ClientSound>,
}

pub trait Front {
    /// The input of the next frame (at most one mouse and one key event). `battle`: the frame has a view of a match not yet over, so a
    /// close request of the window is the module's, input kind 11; at any other time it ends the session (engine-play.md 4.11).
    fn input(&mut self, frame: u32, battle: bool) -> Vec<FInput>;
    /// False ends the session.
    fn present(&mut self, p: Packet) -> bool;
    /// Blocks while the window has no focus; false ends the session.
    fn wait_active(&mut self) -> bool;
    /// False runs as fast as it can, one tick a frame.
    fn realtime(&self) -> bool;
    /// A player sits at it, so the client mods keep their texts in the player's own folder (`specs/client-lua.md`, section 4.3); false for a
    /// run by a script.
    fn player(&self) -> bool {
        false
    }
    /// The wait for the frame's thirtieth of a second is over: its work starts.
    fn paced(&mut self) {}
    /// The first value of the display size option, which the matches are shown at; the menus are 640 by 480.
    fn display_size(&self) -> (i32, i32) {
        (640, 480)
    }
    /// The state of a match between people, in a few words for the player ("paused by a player"), or None when there is nothing to
    /// say. Called when it changes; a front with nowhere to show it ignores it.
    fn status(&mut self, _text: Option<&str>) {}
    /// The music player of a session that starts at the menus, asked for once, before the module's `Load`. None: nothing plays.
    fn music(&mut self) -> Option<Box<dyn present::MusicPlayer>> {
        None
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

/// The session of a live match or of its menus.
fn live_sess(sc: &Scenario) -> Sess<'_> {
    let mut s = new_sess(sc);
    s.view.follow_pictures();
    s
}

/// The state before the first match, which each later match starts from. The presentation module's memory is not part of it.
struct Fresh {
    low: Vec<u8>,
    block: Vec<u8>,
    load: Vec<(u32, Vec<u8>)>,
    regions: Vec<u32>,
    speed: u16,
}

const PRES_WINDOW: u32 = 688128;

impl Fresh {
    fn take(h: &Host) -> Fresh {
        Fresh {
            low: h.mem.read(0, PRES_WINDOW as usize),
            block: h.mem.read(BLOCK_BASE, (h.block_extent() - BLOCK_BASE) as usize),
            load: h.load_used().into_iter().map(|(a, n)| (a, h.mem.read(a, n as usize))).collect(),
            regions: h.mods.iter().map(|m| m.region).collect(),
            speed: h.g16(L::Game::gameSpeed),
        }
    }

    fn restore(&self, h: &mut Host) {
        // the block and the load region go back to what they held: the module's allocator, its load words, the queue and the arena are in them
        let used = h.load_used();
        // the two streams run on across matches: their words are in the block's head
        let streams = (h.head(crate::engine::HEAD_MAIN), h.head(crate::engine::HEAD_LOAD));
        h.mem.fill(BLOCK_BASE, (h.block_extent() - BLOCK_BASE) as usize, 0);
        for (a, n) in used {
            h.mem.fill(a, n as usize, 0);
        }
        h.mem.write(0, &self.low);
        h.mem.write(BLOCK_BASE, &self.block);
        h.set_head(crate::engine::HEAD_MAIN, streams.0);
        h.set_head(crate::engine::HEAD_LOAD, streams.1);
        for (a, d) in &self.load {
            h.mem.write(*a, d);
        }
        for (m, r) in h.mods.iter_mut().zip(&self.regions) {
            m.region = *r;
        }
        h.sweet_memo.clear();
        h.pose_key.clear();
        h.tex_gafs.clear();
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
    /// The last match between people was decided (not ended by a fault or by the player closing the window).
    decided: bool,
    /// The player left the last match between people by the exit question.
    left: bool,
    /// The session ends: the window was closed, or the player left a match for the desktop.
    closed: bool,
}

/// What the menus' frames ended with.
enum Menus {
    /// The module started a match (`StartMatch`).
    Start(present::MatchRecord),
    /// The host program's network side has fixed a match between people (netlobby.rs): it is played.
    Net(netlobby::NetStart),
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
        let inputs = self.front.input(s.frame + 1, view && ev != 2);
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
            fx: None,
            client_sounds: Vec::new(),
        };
        #[cfg(feature = "mods")]
        let p = Packet { fx: super::super::client::effects(host(c), &p.ops, tick), client_sounds: super::super::client::sounds(host(c)), ..p };
        if !self.front.present(p) {
            self.closed = true;
            return Ok(Next::Quit);
        }
        s.apply_requests(c, &out)?;
        Ok(Next::Go(out))
    }

    /// Frames with no match until the module starts one. None: the session ends.
    fn menus<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, s: &mut Sess, tick: u32) -> Result<Option<Menus>, String> {
        loop {
            if !self.pace() {
                return Ok(None);
            }
            let Next::Go(out) = self.frame(c, s, tick, 0, false, 0)? else { return Ok(None) };
            for r in out.requests {
                if let Request::StartMatch(m) = r {
                    return Ok(Some(Menus::Start(m)));
                }
            }
            // a match between people the network side has fixed (only when a backend is installed: the multiplayer build)
            if let Some(Some(n)) = netlobby::with(|b| b.take_match()) {
                return Ok(Some(Menus::Net(n)));
            }
            if out.ret != 0 {
                return Ok(None);
            }
        }
    }

    /// Plays a loaded match until it is over or the player leaves it for the menus. False: the session ends.
    fn play<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, sc: &Scenario, st: &Setup, s: &mut Sess) -> Result<bool, String> {
        let mut n = 0u32;
        self.clock.last_pace = self.clock.units();
        self.clock.owed = 0.0;
        self.clock.streak = 0;
        loop {
            if !self.pace() {
                return Ok(false);
            }
            let mut digest = Digest::unread();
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
                crate::play::lockstep::end_of_tick(c, n)?;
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
            let left = out.requests.iter().any(|r| matches!(r, Request::LeaveMatch));
            if over || left {
                removal::remove_match(c, &mut digest)?;
                s.push_outside(c, Outside::Removal);
                host(c).present.get_or_insert_with(Default::default).match_left();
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
    let mut m = Machine::new_live()?;
    m.init_state();
    let r = session(&mut m.store, game, front);
    // `CORE_PROFILE=1`: where the session's time went
    crate::play::run::print_profile(&mut m.store);
    r
}

fn session<F: Front>(c: &mut crate::wasm::Store<Host>, game: &str, front: &mut F) -> Result<(), String> {
    let mut files = files::vfs::GameFiles::new(game);
    mount_all(&mut files);
    #[cfg(feature = "mods")]
    crate::mods::session::layer(&mut files)?;
    let mut sc = scenario::parse("live", &format!("frontend 1\ngame_seed {}\ncrt_seed {}\nview_seed {}\nticks 1000\n", seed() >> 1, seed() >> 1, seed() >> 1))?;
    sc.after_end = Some(1);
    {
        let h = host(c);
        h.files = Some(files);
        h.seed_stream(0, sc.crt_seed);
        h.gw16(L::Game::uiOptionFlags, 0x000c);
    }
    setup::load_sides(c);
    setup::alloc_records(c)?;
    call_void(c, Module::Orders, "RegisterAllOrderTypes", &[]).map_err(|e| err(c, e))?;
    end_process_load(c);
    let fresh = Fresh::take(host(c));

    let sides = setup::load_sides(c);
    {
        let p = host(c).present.get_or_insert_with(Default::default);
        p.sides = sides.iter().map(|x| String::from_utf8_lossy(&x.name).into_owned()).collect();
        p.disp.live = Some(Vec::new());
        p.music = front.music();
    }
    let (width, height) = front.display_size();
    let rec = LoadRecord { view_seed: sc.view_seed as i32, width, height, crt_seed: sc.crt_seed as i32, ..Default::default() };
    present::load(c, &rec)?;
    let mut live = Live { front, clock: Clock { start: Instant::now(), last_frame: 0, last_pace: 0, owed: 0.0, streak: 0 }, next: Instant::now(), map: None, decided: false, left: false, closed: false };
    let mut s = live_sess(&sc);
    let mut last_tick = 0;
    let mut played = false;
    loop {
        let rec = match live.menus(c, &mut s, last_tick)? {
            None => return Ok(()),
            Some(Menus::Start(rec)) => rec,
            Some(Menus::Net(n)) => {
                // a match between people, from the multiplayer build's menus: played by a machine of its own, made as `run_match`
                // makes one, so that it is the match every peer and the record's replay compute; this machine and its menus wait
                let mut hook = n.hook;
                let m = NetMatch { scenario: n.scenario, hash_every: n.hash_every, dump_dir: n.dump_dir };
                let r = live.net_match(game, &m, hook.as_mut(), s.frame);
                let status = hook.status();
                // the hook says goodbye and the network thread ends before the backend is told
                drop(hook);
                // the menus' screen is back at the size this machine's module last made it (the match's machine made it the match's)
                if let Some(p) = host(c).present.as_mut() {
                    p.disp.ensure();
                    let (w, h) = (p.disp.surfaces[0].w, p.disp.surfaces[0].h);
                    p.disp.target_create(b"screen", w, h);
                }
                let (why, failed) = match &r {
                    Ok((why, frame)) => {
                        s.frame = *frame;
                        (format!("{why}; {status}"), !live.decided && !live.left)
                    }
                    Err(e) => (e.clone(), true),
                };
                eprintln!("lockstep: {why}");
                netlobby::with(|b| b.match_over(&why, failed));
                if live.closed {
                    return Ok(());
                }
                continue;
            }
        };
        let mut msc = scenario_from_record(&sc, &rec);
        msc.game_seed = seed();
        let mut map = msc.map.clone();
        let mut campaignside = None;
        if let (1, Some(camp)) = (rec.game_type, &rec.campaign) {
            let (name, file) = campaign_mission(host(c), camp, rec.los_type - 1).ok_or(format!("campaign {camp:?} has no mission number {}", rec.los_type))?;
            (msc.map, map) = (Some(name), Some(file));
            campaignside = Some(super::super::eslots_mission::campaign_side(c, camp.as_bytes()));
        }
        eprintln!("match: {:?}, {:?}, map {:?}", rec.campaign.as_deref().unwrap_or("skirmish"), msc.map.as_deref().unwrap_or(""), map.as_deref().unwrap_or(""));
        if played {
            fresh.restore(host(c));
        }
        played = true;
        let sides = setup::load_sides(c);
        if let Some(cs) = &campaignside {
            setup::menu_mission_sides(&mut msc.slots, &sides, cs.as_deref());
        }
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
        let mut digest = Digest::unread();
        load::load_match(c, &msc, &st, &mut digest)?;
        host(c).present.get_or_insert_with(Default::default).match_started();
        let mut ms = live_sess(&msc);
        ms.frame = s.frame;
        #[cfg(feature = "mods")]
        super::super::client::begin_match(host(c), map.as_deref().unwrap_or(""), live.front.player());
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
        #[cfg(feature = "mods")]
        super::super::client::end_match(host(c));
        last_tick = host(c).tick;
        s = live_sess(&sc);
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

// ---------------------------------------------------------------------------------------------------------------------------------
// A match between people (docs/multiplayer-implementation.md, sections 3.3 and 8.2)
use super::super::{lockstep, lockstep_hook, netlobby, viewer};

/// What a match between people is played from: the scenario every machine was given, with this machine's `local_player`.
pub struct NetMatch {
    pub scenario: String,
    /// the sync hash is given to the hook after every so many ticks
    pub hash_every: u32,
    /// where a desync's dump is written
    pub dump_dir: Option<String>,
}

impl<F: Front> Live<'_, F> {
    /// Plays a loaded match under a lockstep hook. The loop of `play`, with these differences: a tick runs when the hook has its
    /// commands, not when the clock says so, at most five a frame; what the player asks goes to the hook and comes back in a later
    /// tick's commands; the tick's logic runs with nobody viewed (viewer.rs) and the frame with this machine's player; and the match's
    /// end is the lockstep layer's to find. Returns why the match ended.
    fn play_net<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, sc: &Scenario, st: &Setup, s: &mut Sess, ls: &mut dyn lockstep_hook::Lockstep, m: &NetMatch) -> Result<String, String> {
        use lockstep_hook::{self as lh, Cmd, Command, Gate};
        let seat = sc.local_player.unwrap_or(0).min(9) as u8;
        viewer::enable(seat, viewer::NOBODY, viewer::NOBODY);
        let every = m.hash_every.max(1);
        #[cfg(feature = "mods")]
        {
            host(c).hash_every = every;
        }
        // the hash of the loaded match, before anyone has played
        let loaded = lockstep::sync_hash(c)?;
        ls.hash(0, loaded);
        let mut n = 0u32;
        let mut ending = lh::Ending::new(sc.ticks);
        // what the player is told of the session (waiting, paused), given to the front when it changes
        let mut said: Option<String> = None;
        loop {
            let notice = ls.notice();
            if notice != said {
                self.front.status(notice.as_deref());
                said = notice;
            }
            // a match between people does not stop while the window has no focus (engine-play.md, the live loop): the others play on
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
            let mut digest = Digest::unread();
            tick::drain(c, &mut digest, "outside");
            s.push_outside(c, Outside::Deferred);
            let mut steps = 0;
            let mut ended: Option<String> = None;
            let mut decided: Option<lh::Standing> = None;
            while steps < 5 && ended.is_none() && decided.is_none() {
                let cmds = match ls.gate(n + 1) {
                    Gate::Wait => break,
                    Gate::Ended(why) => {
                        ended = Some(why);
                        break;
                    }
                    Gate::Ready(v) => v,
                };
                n += 1;
                steps += 1;
                let h = host(c);
                h.set_game_tick(n);
                h.in_tick = false;
                tick::before_step(c, sc, st.game_type, n);
                // the scenario's fixtures, as a headless match under a hook applies them (`play_headless`): every machine alike, with
                // nobody viewed. Its `order` lines are not given: here the people give the orders
                viewer::as_player(c, viewer::NOBODY, |c| -> Result<(), String> {
                    for l in sc.spawns.iter().filter(|l| l.tick == n) {
                        cmds::spawn(c, &l.text).map_err(|e| format!("scenario line {}: {e}", l.line))?;
                    }
                    for l in sc.consoles.iter().filter(|l| l.tick == n) {
                        let t = l.text.strip_prefix('+').unwrap_or(&l.text);
                        cmds::console_line(c, t.as_bytes()).map_err(|e| format!("scenario line {}: {e}", l.line))?;
                    }
                    Ok(())
                })?;
                for cmd in &cmds {
                    if let Cmd::Send(p) = &cmd.cmd {
                        if let Err(why) = lh::validate(&lh::seats(host(c)), cmd.slot, p) {
                            eprintln!("lockstep: before tick {n} a command of slot {} is refused: {why}", cmd.slot);
                        }
                    }
                    lh::apply(c, cmd).map_err(|e| err(c, e))?;
                }
                tick::logic(c, &mut digest).map_err(|e| err(c, e))?;
                tick::drain(c, &mut digest, "sharing");
                crate::play::lockstep::end_of_tick(c, n)?;
                let (recs, radar) = take_collected(c);
                let i = Cell::new(0usize);
                s.view.end_of_tick(c, n, &recs, &|_, _| {
                    let k = i.get();
                    i.set(k + 1);
                    radar.get(k).cloned().unwrap_or_default()
                });
                let over = ending.after_tick(n, lh::standing(host(c)));
                if lockstep::is_sync_tick(n, every) || over {
                    let v = lockstep::sync_hash(c)?;
                    ls.hash(n, v);
                }
                if over {
                    decided = Some(ending.standing().clone());
                }
            }
            // the host went while the decided match waited for its end: it ends here, with its result
            if ending.waiting() && ended.as_deref().is_some_and(|why| ls.host_gone(why)) {
                if !lockstep::is_sync_tick(n, every) {
                    let v = lockstep::sync_hash(c)?;
                    ls.hash(n, v);
                }
                ended = None;
                decided = Some(ending.standing().clone());
            }
            if let Some(t) = ls.desync() {
                if let Some(dir) = &m.dump_dir {
                    lh::dump_desync(c, dir, t, seat, n);
                }
                ended = Some(format!("desync at tick {t}; stopped after tick {n}"));
                // the machines may not agree on who won: the desync is the match's end, not the result
                decided = None;
            }
            if let Some(stand) = &decided {
                // the players module would have set these for the local player; nobody is local while a tick runs, so they are set
                // here, after the last hash, for the display to show the match's end
                // (players.md: the match ends with v: bit 2 ended, and bit 5 won or bit 6 lost, and `endGameVictory` v)
                let h = host(c);
                let won = stand.plays[seat as usize] && !stand.out[seat as usize];
                let f = h.g16(L::Game::endGameFlags);
                h.gw16(L::Game::endGameFlags, f | 4 | if won { 0x20 } else { 0x40 });
                h.gw8(L::Game::endGameVictory, won as u8);
            }
            let over = decided.is_some();
            let ev = if over {
                2
            } else if s.first_view && steps > 0 {
                1
            } else {
                0
            };
            // The first view has to be of a tick that has run.
            if s.first_view && steps == 0 {
                if let Some(why) = ended {
                    return Ok(why);
                }
                // the others are still joining or loading: a frame with no view, as before the load, keeps the window alive and
                // lets the player close it
                if !self.front.realtime() {
                    std::thread::sleep(Duration::from_millis(2));
                }
                if let Next::Quit = self.frame(c, s, 0, 0, false, 0)? {
                    return Ok("the player closed the match".to_string());
                }
                s.net = Some(Vec::new());
                continue;
            }
            s.first_view = false;
            #[cfg(feature = "mods")]
            if let Some(cl) = host(c).client.as_deref_mut() {
                cl.room = Some(ls.room());
            }
            let Next::Go(out) = self.frame(c, s, n, steps, true, ev)? else { return Ok("the player closed the match".to_string()) };
            self.see_leave(&out);
            // what the player asked in this frame travels to every machine
            if let Some(asked) = s.net.replace(Vec::new()) {
                for cmd in asked {
                    ls.submit(Command { slot: seat, cmd });
                }
            }
            if let Some(stand) = decided {
                self.decided = true;
                // nobody is waited for any more
                if said.take().is_some() {
                    self.front.status(None);
                }
                removal::remove_match(c, &mut digest)?;
                s.push_outside(c, Outside::Removal);
                let left: Vec<String> = stand.remaining().iter().map(|p| p.to_string()).collect();
                // the match is over; the window stays, with what the module shows after a match, until the player closes it
                eprintln!("lockstep: the match is over after tick {n}");
                while !self.left {
                    if self.front.realtime() {
                        let now = Instant::now();
                        if now < self.next {
                            std::thread::sleep(self.next - now);
                        }
                        self.next = Instant::now() + UNIT;
                    }
                    self.front.paced();
                    // the others' hashes of the last ticks may come after the end: a desync they show undoes the result
                    if let Some(t) = ls.desync() {
                        self.decided = false;
                        return Ok(format!("desync at tick {t}, found after the match was decided at tick {n}"));
                    }
                    match self.frame(c, s, n, 0, false, 0)? {
                        Next::Quit => break,
                        // the multiplayer build's menus: the player left the score screen, and the session's menus take over
                        Next::Go(_) if netlobby::with(|b| b.left_score()).unwrap_or(false) => break,
                        Next::Go(out) => {
                            self.see_leave(&out);
                            s.net = Some(Vec::new());
                        }
                    }
                }
                return Ok(format!("the match is over after tick {n}; still in: slot {}", if left.is_empty() { "none".to_string() } else { left.join(", ") }));
            }
            if let Some(why) = ended {
                return Ok(why);
            }
            if self.left {
                ls.submit(Command { slot: seat, cmd: Cmd::Leave });
                return Ok("the player left the match".to_string());
            }
        }
    }
}

/// Plays one match between people against the game in `game`, with no menus: the match is the scenario every machine agreed on, and
/// `ls` carries the players' commands. Returns why the match ended.
pub fn run_match<F: Front>(game: &str, front: &mut F, m: &NetMatch, ls: &mut dyn lockstep_hook::Lockstep) -> Result<String, String> {
    let mut live = Live { front, clock: Clock { start: Instant::now(), last_frame: 0, last_pace: 0, owed: 0.0, streak: 0 }, next: Instant::now(), map: None, decided: false, left: false, closed: false };
    live.net_match(game, m, ls, 0).map(|(why, _)| why)
}

impl<F: Front> Live<'_, F> {
    /// One match between people on a machine of its own: made, loaded and played as a test-mode run of the scenario with no menus is
    /// (run.rs, then `play`), so that its record replays there. `frame` is the number of the session's frame before it (the menus'
    /// frames go on counting through it). Returns why the match ended and the session's last frame.
    fn net_match(&mut self, game: &str, m: &NetMatch, ls: &mut dyn lockstep_hook::Lockstep, frame: u32) -> Result<(String, u32), String> {
        (self.decided, self.left) = (false, false);
        let r = self.net_match_on(game, m, ls, frame);
        // the viewer handling was this match's: the thread goes back to the menus, whose next match may be a single-player one
        viewer::disable();
        // what the player was told of the match (paused, waiting) is over with it
        self.front.status(None);
        r
    }

    /// The exit question's Yes in a match between people: to the main menu (`LeaveMatch`), or to the desktop (`Frame` returned 1),
    /// which ends the session too.
    fn see_leave(&mut self, out: &present::FrameOutcome) {
        if out.ret != 0 || out.requests.iter().any(|r| matches!(r, Request::LeaveMatch)) {
            self.left = true;
            self.closed = out.ret != 0;
        }
    }

    fn net_match_on(&mut self, game: &str, m: &NetMatch, ls: &mut dyn lockstep_hook::Lockstep, frame: u32) -> Result<(String, u32), String> {
        #[cfg(feature = "mods")]
        let _set = crate::mods::session::enter_match(&m.scenario)?;
        let mut mach = Machine::new_live()?;
        mach.init_state();
        let c = &mut mach.store;
        host(c).test_mode = true;
        let mut files = files::vfs::GameFiles::new(game);
        mount_all(&mut files);
        #[cfg(feature = "mods")]
        crate::mods::session::layer(&mut files)?;
        let sc = scenario::parse("match", &m.scenario)?;
        {
            let h = host(c);
            h.files = Some(files);
            h.seed_stream(0, sc.crt_seed);
            h.gw16(L::Game::uiOptionFlags, 0x000c);
        }
        // the order of a test-mode run of a scenario with no menus (run.rs, then `play`), so that the match's record replays there
        let sides = setup::load_sides(c);
        setup::alloc_records(c)?;
            call_void(c, Module::Orders, "RegisterAllOrderTypes", &[]).map_err(|e| err(c, e))?;
        end_process_load(c);
        let mut st = setup::setup_match(c, &sc, sides)?;
        setup_game_record(c, &sc, &mut st)?;
        let side = {
            let h = host(c);
            let lp = h.g8(L::Game::localPlayer) as u32;
            cmds::side_of(h, lp) as i32
        };
        {
            let p = host(c).present.get_or_insert_with(Default::default);
            p.sides = st.sides.iter().map(|x| String::from_utf8_lossy(&x.name).into_owned()).collect();
            p.disp.live = Some(Vec::new());
        }
        let (width, height) = self.front.display_size();
        let rec = LoadRecord {
            view_seed: sc.view_seed as i32,
            width,
            height,
            crt_seed: sc.crt_seed as i32,
            map: sc.map.clone().unwrap_or_default().into_bytes(),
            difficulty: sc.difficulty as i32,
            side,
            debug_keys: sc.debug_keys as i32,
            ..Default::default()
        };
        present::load(c, &rec)?;
        // the screen takes the match's size. The module shows a match it was loaded into at the load's size and tells the host only
        // of a change of it (a match started from its menus begins at 640 by 480), so the host's screen is made that size here, as
        // the module will draw it (its limits: screen.rs)
        {
            let (w, h) = (width.clamp(640, 3840), height.clamp(480, 2160));
            let d = &mut host(c).present.get_or_insert_with(Default::default).disp;
            d.ensure();
            d.target_create(b"screen", w, h);
        }
        let mut s = live_sess(&sc);
        s.frame = frame;
        s.net = Some(Vec::new());
        let closed = |s: &Sess| Ok(("the player closed the match".to_string(), s.frame));
        if let Next::Quit = self.frame(c, &mut s, 0, 0, false, 0)? {
            return closed(&s);
        }
        host(c).collect = true;
        let mut digest = Digest::unread();
        load::load_match(c, &sc, &st, &mut digest)?;
        host(c).present.get_or_insert_with(Default::default).match_started();
        #[cfg(feature = "mods")]
        super::super::client::begin_match(host(c), sc.map.as_deref().unwrap_or(""), self.front.player());
        self.map = sc.map.clone();
        s.push_outside(c, Outside::Load);
        for _ in 0..2 {
            if let Next::Quit = self.frame(c, &mut s, 0, 0, false, 0)? {
                return closed(&s);
            }
        }
        let why = self.play_net(c, &sc, &st, &mut s, ls, m)?;
        Ok((why, s.frame))
    }
}
