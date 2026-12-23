# host-window

This is the contract of the windowed Linux host: the part of the native host that shows the game's frames in a window,
plays its sound and music through the machine's audio device, and takes the keyboard and the mouse. It sits below
`specs/host-display.md`, which owns the rasteriser, what a sound, stream and music request means, and the raw input as
presentation receives it. This spec adds the window, the path from a finished frame to the screen, the live input and the
audio output, and changes nothing that `host-display.md` judges.

A reference to "section Audio" or "section Input" without a file name is to `specs/host-display.md` (the subsections of its
section 4 with those titles). A title in this spec is matched as in that file.

## 1. Role

`host-display.md` defines a host that makes frames from display lists for the core gate and takes scripted input. This
host is the one a player uses: it opens a window, shows each finished 640 by 480, 8-bit frame in it, plays the mixed sound
and the music, and turns the keyboard, the mouse and the window's own events into the events and the polled state of
`kit:interfaces/host.h` (`kit:docs/ui-log.md`, "Scripted input", is the same events in a script).

The frame's pixels are the ones `host-display.md` judges. The window changes none of them: it shows each pixel as exactly
the palette entry of its index, so a frame on the screen is the judged frame, made larger by a whole factor. What is on the
screen outside the frame (the border, the cursor, the window's decoration) and what comes out of the audio device is free,
as far as this spec says (section 2.5).

## 2. Interface

### 2.1 What the host is given and what it gives

| Direction | What | Where the kit and the other specs state it |
| --- | --- | --- |
| In | A finished frame: the 640 by 480 pixels of the target `screen`, one palette index each, with the 256-entry palette of the frame, once at the end of each frame, and the frame's `cursor` line | `host-display.md`, sections "The presenting path" and "The frame model and the targets"; `kit:docs/display-log.md`, "Frames" |
| In | The display slots of `kit:interfaces/host.h`: `host_display_*`, `host_frame_*`, `host_palette_*` | `host-display.md`, "The presenting path" |
| In | The sound requests, the stream request, and the `host_sound_*`, `host_music_*` and `host_mixer_*` slots | `host-display.md`, section Audio |
| In | The game directory, to read the sound files and the music files through the files layer | `kit:interfaces/files.h`, `kit:docs/files-gate.md` |
| Out | The events and the polled state of the window, input and focus slots | `kit:interfaces/host.h` ("Event type", `host_event_next`, `host_key_state`, `host_cursor_get`), `host-display.md`, section Input |
| Out | The frame on the screen, the cursor over it, and the sound | section 4 below |

How the display list, the sound requests and the stream request reach the host is the interface that `host-display.md`
leaves open (its section 2.1, "How the other requests reach the host"); this spec takes a finished frame and the requests as
given.

The host provides these slots of `kit:interfaces/host.h`, as section 4 says for each: `host_window_open`, `host_window_close`,
`host_window_has_focus`, `host_window_place`, `host_window_resize`, `host_window_raise`, `host_window_set_topmost`,
`host_window_post`, `host_window_client_origin`, `host_pump_events`, `host_post_quit`, `host_event_next`,
`host_key_state`, `host_cursor_get`, `host_cursor_set`, `host_display_mode_set`, `host_display_close`,
`host_display_is_open`, `host_display_has_back_buffer`, `host_display_mode_list`, `host_display_screen_size`,
`host_frame_text`, `host_frame_lock`, `host_frame_unlock`, `host_frame_present`, `host_frame_present_rect`, `host_frame_is_lost`,
`host_frame_restore`, `host_frame_fill`, `host_frame_pixel_format`, `host_frame_read`, `host_palette_create`,
`host_palette_set`, `host_palette_get`, `host_palette_system`, `host_palette_apply`, the `host_sound_*` slots, the
`host_mixer_*` slots and the `host_music_*` slots. `host_inject_event` does nothing (it is for a headless host).
Every other slot of `kit:interfaces/host.h` is provided as its comment there says, with these answers where the comment names a Windows thing:

| Slot | Answer |
| --- | --- |
| `host_message` | Writes the title and the text to the log and to standard error, and returns at once. |
| `host_fatal` | Writes the text as `host_message` does (when it is not NULL) and ends the program with exit code 1. |
| `host_alert`, `host_debug_break`, `host_crash_install`, `host_crash_set_cleanup`, `host_crash_report` | Do nothing. |
| `host_debug_helper` | Returns `value`. |
| `host_instance_running` | Returns 0. |
| `host_user_name` | Stores the login name of the user and returns its length with the terminator, or returns 0 when it does not fit. |
| `host_media_version_get`, `host_image_range`, `host_clipboard_text_get` | Return 0. |
| `host_lib_open`, `host_lib_symbol` | Return NULL; `host_lib_close` does nothing. |
| `host_setting_get`, `host_setting_set` | The settings live in memory for the life of the program: a set is read back by a get of the same scope, section, name and type; a get of anything else returns 0; a set returns 1. An integer setting is 4 bytes, and its get may pass a NULL `size`, which the host then does not write; a string set takes its length from the text and ignores `size`; a blob set uses `size`. A string is stored and read back with its terminator: its length counts the terminator, and it fits when that length is at most the capacity. A string or blob get writes at most `size` bytes (the capacity), returns 0 when the value does not fit, and stores the length in `size`. |
| `host_command_line` | The command line the program was started with, as one string. |

The window crate provides, besides the slots above, the time slots (`host_time_ms`, `host_time_counter`, `host_wall_seconds`, `host_sleep_ms`), `host_log` and `host_exit`, which
the events, the music clock and the log need. The files, threads, memory, event-object, ini-file and network slots are not part of the window crate: no slot of them is called by it (it reads the music and sound files of the game directory through the files layer, as section 4.7 says, however the fixtures of section 7.1 give the host that directory), and a program
that links the crate with the rest of the host gets those slots from there.

### 2.2 Kept apart from the gate host

The window, the GPU path and the audio output live in a crate of their own (or behind a cargo feature that is off by
default) that no gate build compiles:

- A build of the gate host (`CORE raster`, `CORE raster-made`), of the engine core and of every module has no dependency on
  `winit`, `wgpu` or `cpal` or on a crate that only they need, in its `Cargo.lock` or in the tree `cargo tree` prints for it.
- The crates are `winit` 0.30 and `wgpu` and `cpal` at the versions current when the work starts, pinned in the window crate's `Cargo.lock`.
- The gate host's behaviour, its dependencies and its executable are what they were before the window crate was added: the
  `raster` and `raster-made` groups are `equal` on the same commit.
- The window crate uses the rasteriser's code, and does not change what it makes. Moving that code into a library that the gate host
  and the window crate share is allowed, when the gate host's executable behaves as before and its groups stay `equal`.

### 2.3 The manifest entry

None. The host is native code, not a WASM module: it has no manifest entry, no slots of its own and no fuel.

### Events

None.

### 2.4 How it is judged

- **The windowed smoke check (section 7.1).** Under a virtual X server with a software adapter, the window host presents
  frames made from stored display lists and receives a script of keys and mouse events, and (1) the frames it presents
  equal the frames the gate host makes for the same lists and ticks, (2) each pixel the screen shows is the palette entry
  of its index, (3) the host events it makes are the ones the script says, (4) the music device plays tracks made for the
  check as section 4.7 says, across the end of a track and from a position, (5) a thread that did not open the window waits as section 4.3 says,
  (6) a change of palette is shown with no pump, and (7) a lost, outdated or timed-out surface is made again and an adapter lost for good ends
  the program. It runs in btm's CI on Linux, and by hand as the notes of the crate say. What it does not judge is stated in section 7.4.
- **The gate host's own gates**, unchanged: the core gate, with the `raster` and `raster-made` groups `equal`, on the same
  commit.
- **After the whole clean-room game is judged `equal`** (#1292): the suite of #1292 on `main` with the window crate merged is
  still `equal`, since the crate is not part of any gate build.

### 2.5 What is free

Everything about the window and the audio that this spec does not state is free, and nothing in the kit judges it: the
window's title, its decoration and its first size (within section 4.3), the colour of the border and of the letterbox, the
look and animation of the system's own pointer, the audio device chosen, its format and rate, the latency, the resampling,
the exact moment a voice starts, the loudness beyond the gains stated in section 4.7, the music decoder, and the
text of the host's log lines and error messages.

## 3. State

The host keeps no state in the shared state block. Between calls it keeps (informative):

- **The window.** Its inner size in physical pixels, its scale factor to the frame (section 4.3), whether it has the focus.
- **The frame.** The last frame presented (640 by 480 indices and its palette), the display palette, the last `cursor` line.
- **The input.** The queue of events not yet taken, the held state of each key of "Key state", the held buttons, the pointer's
  position in frame coordinates.
- **The audio.** The voices that play, the music and its volume, the stream, the mixer lines' values.

## 4. Behaviour

Within one call of a slot, only the order of its effects on the window and the events it makes is observable.

### 4.1 Starting

The program is the engine core's executable with the host and the window crate linked into it, and it carries every module and
the presentation module (`specs/engine-play.md`, section 2, "Inputs"). `CORE live --game DIR` starts a live session
(`specs/engine-play.md`, 4.11, "The program"): `DIR` is the player's install, read through the files layer. The program opens the
window with `host_window_open` (section 4.3) and the display with `host_display_mode_set`, loads the modules, and calls the
presentation module until it returns 1 or the player quits (section 4.8). The first frames are the menus' (`specs/engine-play.md`,
4.7). The exit status is 0 after a quit, and the host's own failures are section 4.9's.

### 4.2 Pacing

The host paces the loop as `specs/engine-play.md`, 4.11, says. Each pass sees *d*, the clock units (`floor(host_time_ms * 30 / 1000)`) since the previous pass, and the pacing rule of that
section decides how many ticks it runs, 0 to 5; at 30 passes a second *d* is 1. Between passes the core waits with `host_sleep_ms` or `host_pump_events`. It does not repeat a pass it missed: a late pass
runs the ticks the pacing rule owes it, up to 5. With no window focus and no network game it makes no pass at all
(`specs/engine-play.md`, 4.11, step 2). The window presents one frame for each pass that draws one (`host_frame_present`); a faster
display presents the last frame again and calls nothing. Game logic reads time as ticks only.

**The camera in live play.** The module scrolls the camera on edge and arrow input, in the module, and not the host: at the pace
above a pass is one clock unit, so the frame call's `frameTime` is 1 and the module scrolls `scrollSpeed` pixels in a pass (at most 128; `frameTime` is the clock units since the previous `Frame`, more after a late one) while the pointer is on an edge
of the frame or an arrow key is held (`specs/engine-play.md`, 4.11, "Scrolling": the frame call's `frameTime` is 1 in a live pass). The host delivers the pointer position in frame
coordinates and the key events (sections 4.5 and 4.6) and nothing else about the camera. The host asks the window system to confine the pointer to the
window (section 4.5), so that the edge can reach the frame's edge.

### 4.3 The window

The host opens one window when the game calls `host_window_open`; before that call it has none.

- **Size.** `host_window_open` (given a title, a width, a height and a fullscreen flag) opens a window whose inner size is a whole multiple of 640 by
  480, the largest multiple that fits the monitor the window is on, and at least 640 by 480: a 1280 by 960 inner area on a
  monitor of 1920 by 1080, and 640 by 480 where nothing larger fits. (The host may open the window at 640 by 480 and set that size once the window system has said which monitor it is on, before the first `host_pump_events` returns 1.) The window can be resized by the player, and cannot be
  made smaller than 640 by 480 inner pixels. `title` is the window's title. `fullscreen` nonzero may be ignored. The
  arguments `width` and `height` are the size of the frame, always 640 and 480 in the game, and do not change what is shown
  (section 4.4).
- **Its handle.** `host_window_open` returns a non-null value that stands for the window (the value is not read by the host's
  caller as a pointer to anything); it returns NULL when no window could be opened (section 4.9).
- **`host_window_place`, `host_window_resize`, `host_window_set_topmost`.** The host ignores them: the window keeps the size and the place
  the player gave it. `host_window_raise` may raise the window or do nothing. None of them changes the frame or the events.
- **`host_window_has_focus`** is 1 while the window has the keyboard focus, as the host last saw it.
- **`host_window_client_origin`** stores 0 and 0: the host's screen coordinates are frame coordinates (section 4.5).
- **`host_window_close`** destroys the window, and queues `HOST_EVENT_DESTROY`.
- **`host_window_post(type)`** queues an event of that type with `a`, `b`, `x`, `y` and `buttons` 0 after the events that the
  window-system messages already received have made.
- **Before and after.** Before the first `host_window_open` and after `host_window_close`, `host_pump_events` takes no messages and
  returns 1 (0 after `host_post_quit`), `host_event_next` gives the events still queued, `host_window_post` queues its event,
  `host_cursor_get` stores the last position it had (320 and 240 before any) and `host_cursor_set` only changes that position, and the display,
  frame and palette slots work as section 4.4 says, whether or not a window is open. A second `host_window_open` after a close opens a new window.
- **Threads.** Any thread may call the slots that queue (`host_window_post`, `host_post_quit`); the events are taken, and the window
  system's messages pumped, by the thread that opened the window. A call of `host_pump_events` from another thread, with a window open, takes no
  message from the window system, and waits and returns by the rule of `host_pump_events(wait)` below: with `wait` nonzero it does not return
  until an event is queued, `host_post_quit` is called, or the program is asked to close, and it is not busy while it waits (the processor time it uses is a small part of the wait: part E of section 7.1 bounds it). A message of the window system ends the wait of the thread that opened the window, and does not end the wait of another thread.
- **The focus at the start.** A window that opens with the keyboard focus queues `HOST_EVENT_FOCUS` with `a` 1 once the focus is known;
  a window that opens without it queues that event when the focus is granted. `host_window_has_focus` is the focus as the last such event left it.
- **The other events' fields.** `x`, `y` and `buttons` of an event that is not a mouse event are 0, and `time_ms` is set as for every event.
- **`host_display_screen_size`** stores 640 and 480, whatever the monitor is (a deliberate difference from the header's "the screen the window is on": the game uses it only to decide whether it lists window sizes above 1024 by 768).
- **`host_pump_events(wait)`** takes the window system's waiting messages and makes the events of section 4.6 from them. When `wait` is nonzero
  and no event is queued and no quit is pending, it first waits until a message arrives (on the opener's thread), an event is queued (by `host_window_post` or by the
  audio thread), `host_post_quit` is called, or the program is asked to close (section 4.8). It returns 0 when `host_post_quit` was called since
  its last return of 0 (section 4.8), at once and without waiting, and 1 otherwise. With no window open it never waits.
- **The redraw.** The window shows the last frame again, with the cursor, whenever the window system asks it to be drawn (it
  is exposed, resized, or un-minimised), and when the palette changes (section 4.4), without a new frame.

### 4.4 The frame on the screen

**What is shown.** At the end of each frame the host has a 640 by 480 array of palette indices and a palette of 256 entries
of four bytes (red, green, blue, 0), as `host-display.md` makes them. The host shows the frame when
`host_frame_present` is called (the back frame), when `host_frame_present_rect` is called (the windowed bitmap, with the palette in force), and
at the end of a finished frame of a display list.

**The picture the player sees is the frame, converted and made larger:**

1. **The conversion.** A pixel of index `i` becomes the three bytes red, green and blue of palette entry `i`, with no change:
   the colour on the screen of a pixel is the entry's three bytes taken as 8-bit values, with no gamma, no colour-space
   conversion and no filtering of any kind. The byte 0 of the entry is not used.
2. **The factor.** With the window's inner size `W` by `H` in physical pixels, the factor is
   `f = max(1, min(W div 640, H div 480))`, a whole number.
3. **The scaling.** Each pixel of the frame becomes a block of `f` by `f` pixels of its colour, with nearest-neighbour
   sampling: no interpolation, no sharpening. The picture is 640*f by 480*f, placed at the offset
   `ox = max(0, (W - 640*f) div 2)`, `oy = max(0, (H - 480*f) div 2)` from the window's top left corner.
4. **The border.** The rest of the window is a flat colour of the host's choice (free).

The conversion and the scaling take place on the graphics adapter through `wgpu`, in two steps (the smoke check reads back the product of each, so the two are named here; the code that makes them is the host's own). The 8-bit frame is sent to the adapter
as one 640 by 480 texture of one byte a pixel, and the palette as a 256-entry table, once per presented frame (and the
palette alone again when only the palette changes). The conversion step draws, for each pixel, the three bytes of the table entry its
index names, with alpha 255, into a texture of 640 by 480 pixels of four 8-bit unsigned normalised components (the
*frame texture*), writing the bytes as they are. The scaling step draws the frame texture, nearest-neighbour, into the window's
surface at the factor and offset above, and writes the frame texture's bytes as they are too: the format of the
surface and of the targets is one that makes no conversion between the byte and the value written. The rasteriser stays on the CPU
and is not changed.

**A picture under the frame.** A frame can come with a second picture of palette indices, of a size of its own, which lies in a rectangle of the frame: a
scaled battle view (`specs/client-lua.md`, section 4.14). It takes the same palette. Where the frame's pixel is what the picture alone had made
there, the window shows the picture, stretched from its own size to the rectangle's place in the window; everywhere else it shows the frame, and the cursor over both. A picture
pixel larger than a window pixel is drawn as a block, with only its edges blended; of smaller ones a window pixel has the mean. A frame with no such
picture is shown as above.

**Effects and finer models.** Two things that a program with this window may ask for change the picture, and without both all is as above. A frame may come with the effects
that client mods ask for (`specs/client-lua.md`, section 4.15): the effects pass then draws them over the frame texture between the two steps, on
the adapter, and the scaling step shows its picture. Where they move the picture, the pointer in frame coordinates (section 4.5) is the place of the frame
that is seen under it. And a frame may come with *k* by *k* pixels for each of its own, 2 to 4, in which its 3D models alone are drawn finer: it
is shown at the size and place the frame would have, and the frame coordinates stay the frame's own. A frame
with a picture under it has neither.

**Palette changes.** A call of `host_palette_create`, `host_palette_set` or `host_palette_apply` changes the palette the next
redraw uses; the host redraws within the next 100 ms of its clock or at the next presented frame, whichever is first; the redraw needs no call of `host_pump_events` and no present.
`host_palette_get` stores the entries last given (four bytes each, the fourth as given). `host_palette_system` stores 256
entries of four bytes, all zero.

**The display slots.**

- `host_display_mode_set(640, 480, flags, palette)` returns `HOST_DISPLAY_OK` and sets a back frame of 640 by 480 and the palette
  (NULL leaves the palette as it is). A mode of another size or depth returns `HOST_DISPLAY_FAILED`, and so does a call with
  `HOST_DISPLAY_PRIMARY_ONLY` (video is out of this spec's scope).
- With `HOST_DISPLAY_WINDOWED` the back frame is an 8-bit bitmap of 640 by 480. Its rows follow each other with a pitch of exactly
  640 bytes, and its storage stays valid, at the same address, from the first `host_frame_lock` until the next `host_display_mode_set`
  or `host_display_close`: the caller keeps drawing into it after `host_frame_unlock`, and `host_frame_present_rect` shows the whole
  of that storage.
- Without it, the back frame and the frame on the screen are two frames of 640 by 480, with a pitch of at least 640.
  `host_frame_present(1)` shows the back frame and swaps the two; `host_frame_present(0)` copies the back frame to the screen and
  keeps it. `host_frame_lock(HOST_FRAME_FRONT)` locks the frame on the screen, which holds what was last shown.
- `host_frame_present` (with either argument) returns `HOST_FRAME_OK` whenever a display is set up, and under `HOST_DISPLAY_WINDOWED` shows the
  windowed bitmap; `host_frame_present_rect` returns `HOST_FRAME_OK` under `HOST_DISPLAY_WINDOWED` and `HOST_FRAME_FAILED` without it; both return
  `HOST_FRAME_FAILED` when no display is set up. `host_frame_is_lost` is 0 and `host_frame_restore` returns 1 and changes nothing.
- `host_display_is_open` is 1 while a display other than the frame of `HOST_DISPLAY_WINDOWED` is set up, and 0 otherwise.
  `host_display_has_back_buffer` is 1 while a display has a back frame of either kind. Both are 0 before a mode set and after `host_display_close`.
- Under `HOST_DISPLAY_WINDOWED` there is no frame on the screen: `host_frame_lock(HOST_FRAME_FRONT)` returns `HOST_FRAME_FAILED`,
  `host_frame_unlock(HOST_FRAME_FRONT)` returns 0, and `host_frame_fill` of it does nothing and returns 0. `host_frame_unlock` of a frame that
  exists returns 1 whether or not it is locked, and 0 for a frame that does not exist. What the caller wrote into the frame on the screen is shown at the next `host_pump_events` or the next present, and in any case within 100 ms of the host's clock while the program pumps.
- `host_frame_read` copies the frame last presented, 640 by 480, to `pixels` and its 256 entries to `palette`
  (all zero before any present, with a display set up).
- `host_frame_present(1)` under `HOST_DISPLAY_WINDOWED` shows the windowed bitmap and returns `HOST_FRAME_OK`; `host_frame_present_rect` without it returns `HOST_FRAME_FAILED`. `host_frame_present_rect`
  shows the whole windowed bitmap whatever rectangle it is given (an empty or out-of-range rectangle included) and returns `HOST_FRAME_OK`.
  With a display set up, `host_palette_get` before any palette was set stores 256 zero entries; `host_palette_set` takes only the entries below 256; `host_frame_fill`
  uses the low 8 bits of the colour; a `host_display_mode_set` with `HOST_DISPLAY_WINDOWED` releases the frames of the display before it.
- With no display set up, `host_frame_fill`, `host_frame_text`, `host_frame_read`, `host_palette_create`, `host_palette_set`, `host_palette_get`
  and `host_palette_apply` return 0 and do nothing, `host_frame_lock` returns `HOST_FRAME_FAILED`, and `host_palette_system` works as always.
- `host_frame_pixel_format` gives 8 bits and the masks 0. `host_display_mode_list` stores one mode, 640 by 480 at 8 bits with refresh 0,
  and gives a count of 1. `host_frame_fill` fills a frame with the index.
- `host_frame_text` writes the string in a font of the host's own into the frame, in the 0xrrggbb colour as the nearest entry of the
  palette (free).

**The cursor.** A frame's `cursor <picture> <x> <y>` line is shown as `host-display.md` says (its "cursor" item): after the frame is
complete, in the picture shown to the player only, one frame of the GAF entry (or the picture, when it is not a GAF entry) is drawn as a `sprite` item would draw it,
with its origin at `x y`, clipped to the 640 by 480 frame, and made larger with the frame. Which frame of the entry is drawn is the host's own choice (`host-display.md` leaves it free; the entry's frames are in file order, and
number `(t div 33) mod n`, with `t` the value of `host_time_ms` when the frame is shown, is one that does). `cursor - - -`
draws none. The picture shown is the frame texture with the sprite's pixels, converted through the same palette, put over it in
blocks of the same size; the frame texture itself, `host_frame_read` and what the smoke check compares have no cursor in them. The window system's own pointer is hidden while it is over the window, except under `HOST_DISPLAY_WINDOWED`, which has no `cursor` line: there it is shown, and the host draws no sprite.

### 4.5 The pointer in frame coordinates

The pointer's position in the window's inner area, in physical pixels, `(px, py)` (fractions allowed), is the position in the
frame:

    x = clamp(floor((px - ox) / f), 0, 639)
    y = clamp(floor((py - oy) / f), 0, 479)

(`f`, `ox`, `oy` of section 4.4). A pointer in the border is the nearest pixel of the frame's edge. These `x` and `y` are
the `x` and `y` of every mouse event (`host-display.md`, section Input, "The mouse"), and the screen coordinates of
`host_cursor_get`, which stores them (320 and 240 before the pointer has been over the window), and of `host_cursor_set(x, y)`, which queues no event (the move it makes is not reported as a `MOUSE_MOVE` either, and `host_cursor_get` called right after gives the position set) and moves the pointer to the centre of pixel `(x, y)`
of the frame when the platform lets a program move the pointer; when it does not, `host_cursor_get` gives the position set until the pointer next moves.
When the frame takes another size (a match at a size other than 640 by 480 starts or ends), the host works out the position in the new frame of
a pointer that has been over the window, and queues it as a `MOUSE_MOVE` though the pointer lies still: else the game would show its cursor, and take a click, at a place of the old frame.

**Confinement.** While the window has the focus the host asks the window system to keep the pointer inside the window's inner
area (`winit`'s `CursorGrabMode::Confined`), for the pointer at the edge of the frame. The host
asks again when the focus returns, the window is shown again or the window system has dropped the request, and gives it up
when the focus is lost and when the program ends. Where the request is refused (an error result), the host goes on without
it, writes one line to its log, and gives the game the pointer as it is: a pointer that leaves the window gives no events
until it returns, and the last event is where it left the area (a held button excepted: section 4.6).

(Informative.) `winit` 0.30's documentation marks `Confined` as not implemented only on macOS, iOS, Android and the web. The error result of
the request is the host's only report of whether it holds on a given desktop; this spec makes no promise about one it was not tried on.

### 4.6 The events

The host makes the events of `host-display.md`, section Input, "The events", from the window system's, and puts them in one
queue in the order they happened, for `host_event_next` to take. `host_event_next` takes the oldest and returns 1, or returns 0
when the queue is empty. The queue holds at least 1024 events: an event that arrives at a full queue is dropped, except a
`HOST_EVENT_CLOSE`, `HOST_EVENT_DESTROY`, `HOST_EVENT_FOCUS` and `HOST_EVENT_MEDIA_NOTIFY`, which are never dropped.

**Time.** `time_ms` of each event is `host_time_ms()` when the host received the event.

**Buttons.** `buttons` of a mouse event is built from the buttons and the modifiers as the host tracks them: bit 0x01 while
the left button is held, 0x02 the right, 0x10 the middle, 0x04 while a Shift key is held (either), 0x08 while a Ctrl key is
held (either). Alt has no bit. Every button event carries the state after the event: a press has its own button's bit set and a release has its own button's bit clear (a left
press carries `LEFT`, a left release does not), the other buttons and the modifiers as they are held.

**Mouse events.**

| Window system | Event | Notes |
| --- | --- | --- |
| The pointer moves inside the window | `HOST_EVENT_MOUSE_MOVE` | `x y` of section 4.5. The host may drop a move that a later move follows with no button event between them |
| Left button pressed, released | `HOST_EVENT_LBUTTON_DOWN`, `HOST_EVENT_LBUTTON_UP` | at the pointer's position |
| Right button pressed, released | `HOST_EVENT_RBUTTON_DOWN`, `HOST_EVENT_RBUTTON_UP` | |
| Middle button pressed, released | none | the `MIDDLE` bit of `buttons` is kept (the game ignores the events) |
| The wheel and the other buttons | none | |

With the `mods` feature and a script mod in the session, the wheel and the middle button also reach the mod menu and the client scripts, and only
them (`specs/client-lua.md`, section 2, "Input kinds 64 to 66"); the game still gets no event for them.

The host sends no `HOST_EVENT_LBUTTON_DOUBLE` or `HOST_EVENT_RBUTTON_DOUBLE`: the second press of a quick pair is an ordinary
press (`host-display.md`, section Input, "Double click").

**Keys.**

- A key goes down: `HOST_EVENT_KEY_DOWN`, or `HOST_EVENT_SYS_KEY_DOWN` when an Alt key is held at that moment (the Alt key's own press
  included) or the key is F10. A key goes up: `HOST_EVENT_KEY_UP`, or `HOST_EVENT_SYS_KEY_UP` by the same rule (Alt's own release included). `a` is the key's
  virtual-key code (below). A key held down repeats as the window system repeats it: each repeat is another `KEY_DOWN`
  (`SYS_KEY_DOWN`) and, for a key that makes text, another `CHAR`.
- **The virtual-key code.** For a key whose layout character, with no modifier, is a letter `A` to `Z` or a digit `0` to `9`
  (so for the key the player's layout calls that letter or digit, wherever it is on the keyboard), the code is that
  character's code (65 to 90, 48 to 57); the numpad keys are not among them. For any other key it is the code of this table, by the key's position
  (`winit`'s `KeyCode`):

  | Key | Code | Key | Code |
  | --- | --- | --- | --- |
  | Backspace | 8 | F1 to F12 | 112 to 123 |
  | Tab | 9 | F13 to F24 | 124 to 135 |
  | Enter, Numpad Enter | 13 | NumLock | 144 |
  | Shift (left or right) | 16 | ScrollLock | 145 |
  | Ctrl (left or right) | 17 | `;` | 186 |
  | Alt (left or right) | 18 | `=` | 187 |
  | Pause | 19 | `,` | 188 |
  | CapsLock | 20 | `-` | 189 |
  | Escape | 27 | `.` | 190 |
  | Space | 32 | `/` | 191 |
  | PageUp, PageDown | 33, 34 | `` ` `` | 192 |
  | End, Home | 35, 36 | `[` | 219 |
  | Left, Up, Right, Down | 37, 38, 39, 40 | `\` | 220 |
  | PrintScreen | 44 | `]` | 221 |
  | Insert, Delete | 45, 46 | `'` | 222 |
  | Numpad 0 to 9 | 96 to 105 | Numpad `*` and `+` | 106 and 107 |
  | Numpad `-` | 109 | Numpad `.` | 110 |
  | Numpad `/` | 111 | | |

  A key not in the table, and not a letter or digit of the layout, makes no key event. So a layout that has the digits or the letters of the game's keys on no key gives no key event for them (the `CHAR` events still arrive); this is intended.
- **Characters.** When a key press makes text, the host queues one `HOST_EVENT_CHAR` after the `KEY_DOWN` for each character of
  the text, in order, with `a` the character's code in the single-byte set of "The code of a character" below. A press makes no `CHAR` while an
  Alt key is held, unless the layout composes the text with the Alt Gr key (the right Alt key where the layout names it so). A control
  character makes a `CHAR` only when it is 8 (Backspace), 9 (Tab), 13 (Enter), 27 (Escape), or a 1 to 26 that a letter makes with
  Ctrl held. While a Ctrl key is held a press makes no `CHAR` other than 8, 9, 13 and 27, and the letters `A` to `Z` (whatever text the window system reports for them) make
  the `CHAR` of the letter's code and 0x1F (1 to 26). A character with no code in the set makes none.
- **The code of a character.** U+0001 to U+007E and U+00A0 to U+00FF are their own code; U+0080 to U+009F make none; the 27 other characters
  of the Windows 1252 set map to their codes 0x80 to 0x9F (U+20AC 0x80, U+201A 0x82, U+0192 0x83, U+201E 0x84, U+2026 0x85,
  U+2020 0x86, U+2021 0x87, U+02C6 0x88, U+2030 0x89, U+0160 0x8A, U+2039 0x8B, U+0152 0x8C, U+017D 0x8E, U+2018 0x91, U+2019 0x92,
  U+201C 0x93, U+201D 0x94, U+2022 0x95, U+2013 0x96, U+2014 0x97, U+02DC 0x98, U+2122 0x99, U+0161 0x9A, U+203A 0x9B, U+0153 0x9C,
  U+017E 0x9E, U+0178 0x9F); every other character, and U+007F, make none. A code is never 0 and never above 255.

**The key state.** `host_key_state(vk)` for `vk` 16, 17, 18, 32, 37, 38, 39 and 40 has bit 15 set while a key of that code is
held (for 16, 17 and 18, either of the two keys), and bit 0 set when the key was pressed since the last call of
`host_key_state` for that `vk` (the call clears it). The state is the state at the moment of the call, updated when the host
receives each key event, not when the game takes the event. Every other `vk` gives 0. When the window loses the focus, every key is
taken as released and every button as released, with no key or button event: the key-up and key-down events that the window system itself makes
for the keys held when the focus goes and comes are dropped.

**A button held across the edge.** While a button is held the host goes on receiving the pointer when it leaves the window (the window system keeps it
captured), and queues its moves and the button's release with positions that section 4.5 clamps; with no button held a pointer outside the window
gives no events.

**Focus.** The host's focus state is 0 when the window opens. Each time the state changes, the host queues `HOST_EVENT_FOCUS` with `a` the new state, 1 or 0; a report from
the window system that leaves the state as it is queues nothing, so a window that opens without the focus queues no `FOCUS` 0. When the window
has the focus at the moment it opens, or gets it later, one `HOST_EVENT_FOCUS` with `a` 1 is queued then.

**The fields.** `a` of a key event is the key's code and `b` is 0; `a` of a `CHAR` is the character's code and `b` is 0; `a` and `b` of the mouse events, of `CLOSE`,
`DESTROY` and `FOCUS` (`b`) are 0; `x` and `y` of events that are not mouse events are 0. `HOST_EVENT_MOUSE_MOVE` carries the `buttons` bits as they are held.

**Other events.** `HOST_EVENT_CLOSE` and `HOST_EVENT_DESTROY` are section 4.8's. No `HOST_EVENT_PALETTE_QUERY`,
`HOST_EVENT_PALETTE_CHANGED`, `HOST_EVENT_DEVICE_CHANGE` or `HOST_EVENT_MEDIA_NOTIFY` is made, except `MEDIA_NOTIFY` by the music
(section 4.7).

### 4.7 Audio

**The mixer.** The host plays the sound requests of `host-display.md`, section Audio, as that section states them: the
sound table, the files, the voices and their counts and cuts, the volume factor `10 ^ (v / 2000)`, the placement, the plain path, the
master volumes, the stream and the music. The mixer is a function from the requests and the clock to a stream of stereo
samples, and it has no dependency on the audio device: it can be run without one (section 7.2).

**Samples.** A source sample of 8 bits is `(s - 128) * 256` as a 16-bit signed value; a 16-bit sample is as it is. A voice's
output sample is the source sample times the voice's gain (the product of the request's volume factor, the effects master
`value / 65535`, and for a placed voice the distance gain and the pan gain of its channel), rounded to the nearest integer
(a tie away from zero). The mixed sample of a channel is the sum of the voices' output samples, saturated to -32768 to 32767.
An unplaced voice has the same gain in both channels. Music and the stream are mixed in the same way, with the gain of the
music master line and the effects master line respectively.

**The rate.** The mixer runs at the audio device's sample rate. When it is the source's rate (11025 Hz for the retail files)
no resampling is done and the rule above holds exactly. At any other rate the host resamples by a method of its choice, and
the rule holds for the gain only.

**Playing.** The host plays the mixed stream through the system's default audio output device (through `cpal`), as 16-bit or 32-bit float,
as the device takes it, with two channels (the first two of a device with more, both of them equal for a device with one). A
request takes effect within 100 ms of the host's clock after the call that made it. The mixer's work runs apart from the game's
thread: no slot of `kit:interfaces/host.h` waits for the audio.

**The music device.** The tracks are the files `music/0.mp3`, `music/1.mp3`, ... of the game directory, up to the first number with no
file or up to `music/98.mp3`: track `k` (counted from 1) is `music/<k-1>.mp3`. The files are read through the files layer and decoded as MPEG audio layer III
(the retail files are). The slots:

| Slot | What the host does |
| --- | --- |
| `host_music_open` | Returns 1 when `music/0.mp3` exists, else 0. |
| `host_music_track_count` | The number of tracks (-1 when the device is not open). |
| `host_music_track_is_audio(k)` | 1 for a track `1` to the count, -1 for any other `k`. |
| `host_music_track_length(k)`, `host_music_track_start(k)` | The track's length in milliseconds, and the sum of the lengths of the tracks before it; -1 for a `k` out of range. The start of track `count + 1` is the sum of all the lengths. |
| `host_music_play_tracks(first, last)` | Plays from the start of track `first` up to the start of track `last` (to the end of the last track when `last` is 0 or above the count). A `first` below 1 or above the count returns 0, starts nothing and queues no `MEDIA_NOTIFY`. |
| `host_music_play_range(from_ms, to_ms)` | Plays from `from_ms` (the current position when -1) to `to_ms` (the end of the last track when -1). A position is the milliseconds from the start of track 1, the scale of `host_music_track_start`. A `from_ms` at or past the sum of the lengths returns 0, starts nothing and queues no `MEDIA_NOTIFY`. |
| both plays | Return 1 when playing starts and 0 when a file cannot be read or decoded or the device is not open. A play replaces the one in progress, with no `MEDIA_NOTIFY` for it. |
| `host_music_pause` | Stops the sound and keeps the position, and returns 1. The play can go on with `host_music_play_range(position, ...)`. |
| `host_music_stop` | Stops the sound and returns 1. No `MEDIA_NOTIFY` is queued for a stop, a pause or a replaced play. |
| `host_music_playing` | 1 while the sound plays, 0 otherwise (stopped, paused or ended), -1 when the device is not open. |
| `host_music_current_track` | The number (from 1) of the track that holds the play position, kept while the play is paused; -1 when nothing has played since the device was opened or after `host_music_stop`. |
| `host_music_position` | The play position in milliseconds from the start of track 1, kept while paused; -1 as `host_music_current_track` gives -1. |
| `host_music_close` | Stops the sound and closes the device. |
| `host_music_disc_serial`, `host_music_find_cd_player`, `host_music_close_cd_player` | 0, NULL, nothing. |

When a play reaches its end by itself, the host first makes `host_music_playing` return 0, then queues `HOST_EVENT_MEDIA_NOTIFY` with `a` 1
and `b` 0. Music plays at the gain of the music master line (`value / 65535`). `host_mixer_set` returns 1 and stores the value for the line
(it takes effect at once for the music and for the effects); `host_mixer_get` returns 1 and gives the value last set (0xFFFFFFFF, both halves 65535, for both
lines until then); `host_mixer_wave_count` is 1 and `host_mixer_cd_device` is 0.

**The edges of the music slots.** A track's length is found when the device is opened, from the whole file. Every `host_music_*` slot but
`host_music_open` and `host_music_close` called on a closed device gives its failure answer (0 for a play, 0 for `host_music_pause` and `host_music_stop`, 0 for `host_music_disc_serial`, NULL for `host_music_find_cd_player`, and -1 for the other queries). A second `host_music_open` on an open device returns 1 and changes nothing.
`host_music_pause` with nothing playing returns 1 and changes nothing; `host_music_stop` with nothing playing (a paused play included) returns 1 and clears the position and track. `host_music_play_tracks(first, last)` with a nonzero `last` that is not above `first` returns 0 and starts nothing. A `from_ms` of -1 with no
current position (nothing has played, or after a stop) is taken as position 0. The track at a position is the track whose start is the largest not above it, and the last track at or past the sum of all lengths.
A `host_music_play_range` whose `to_ms`, once -1 is resolved to the end, is not above its `from_ms`, once -1 is resolved to
the current position, returns 0 and starts nothing (`host_music_play_range(-1, -1)` plays from the current position to the end); a `to_ms` past the end plays to the end. After a play ends by itself `host_music_current_track` and
`host_music_position` give the track and position of its end. A line of `host_mixer_get` or `host_mixer_set` that is neither
`HOST_MIXER_WAVE` nor `HOST_MIXER_CD` returns 0 and changes nothing; the gain of a line is its low 16 bits over 65535. These answers
(every file a track, every track audio) are those of a machine with the music files; the stored runs of
`host-display.md` were made with the answers of a machine with no disc, and no run judges a live host's.

**The sound slots.** The presentation makes its sound requests as requests (`host-display.md`, section 2.1), not as calls of the
`host_sound_*` slots, and nothing in btm calls them. The host provides them as a missing sound driver:
`host_sound_open` returns NULL with `*error` set to `HOST_SOUND_NO_DRIVER`; `host_sound_close` does nothing; `host_sound_native`
returns NULL; `host_sound_buffer_create` and `host_sound_buffer_duplicate` return NULL; `host_sound_wav_play` returns 0 and
`host_sound_wav_stop` does nothing; every other `host_sound_*` slot returns 0 (or -1 where its header says -1 is the failure) and does
nothing. This holds whether or not an audio device exists, and a sound request is played whatever `host_sound_open` returns.

**The distance limits of a placed sound.** `dmin` and `dmax` (`host-display.md`, section Audio) are worked out as `host-display.md` says (`dmax` from the header of the map file, which the host reads through the files layer). Which map
file is the game in progress's is part of what the host is given through the interface of section 2.1, which that spec leaves open.

**The stream.** The stream request plays the named file as `host-display.md` says (section Audio, "The stream"), at the gain of
the effects master line, and ends at the end of the file.

**When there is no audio device.** The host starts and runs with no sound: the mixer runs and its output is discarded, `host_music_play_*`
return 1 for a track that can be read and decoded, the music clock runs as if the sound were heard, and the host writes one
line to its log. A device that fails while playing is treated the same way from then on.

### 4.8 Quitting

- When the player asks the window system to close the window, the host queues `HOST_EVENT_CLOSE` and keeps the window open. The
  game's own handler runs (`host-display.md`, section Input); the window closes when the game calls `host_window_close`.
- `host_window_close` closes the window and queues `HOST_EVENT_DESTROY`. It does not make `host_pump_events` return 0.
- `host_post_quit`, from any thread (a deliberate difference from the header's "calling thread"), makes the next call of `host_pump_events`, on whichever thread calls it, return 0. That call consumes the request: the one after it
  returns 1 again unless the request is made again.
- The host stops all sound, ends the music, gives up the confinement of the pointer and shows the window system's own pointer when
  the program ends, by any of these.
- A `SIGINT` or `SIGTERM` is taken as the player's close request. One request queues one `HOST_EVENT_CLOSE` and is used up when it is queued: a pump or a wait that follows does not queue another for it.
- The exit status is 0 when the game ended by itself, and 1 when the host could not start (section 4.9).

### 4.9 When something is missing

- **No graphics adapter.** When `wgpu` finds no adapter that can show the window, `host_window_open` closes whatever it
  made, writes one line to the host's log and to standard error that names the cause, returns NULL, and the host program ends with status 1 and no
  window, inside that call (before it returns), whatever the game does with the NULL. A second `host_window_open` while the window is open returns the same
  non-null value and changes nothing; a NULL `title` is an empty title. The host does not fall back to a drawing path of its own.
- **A surface that is lost, outdated or timed out** is made again and the frame shown again, with no event and no change in the
  frame. (*Lost*, *outdated* and *timed out* are the window system's own words for the three outcomes; a host that names them otherwise maps its outcomes onto these three.) An adapter that is lost for good ends the program with status 1 and one line, in the log and on standard error, that names the cause: inside the call that finds it out, before the call returns, when that call is `host_window_open`, and within 1 s of a present or a redraw that finds it out.
- **No display server.** The program writes a line to standard error and ends with status 1 before it opens anything.

## 5. Exactness

- **Pixels.** Screen pixel of a frame pixel of index `i`: red, green, blue bytes of palette entry `i`, as they are, in an 8-bit
  format with no gamma conversion. A block of `f` by `f` identical pixels. The factor `f = max(1, min(W div 640, H div 480))`;
  the offset `(max(0, (W - 640f) div 2), max(0, (H - 480f) div 2))`.
- **Pointer.** `x = clamp(floor((px - ox) / f), 0, 639)`, `y = clamp(floor((py - oy) / f), 0, 479)`.
- **Buttons, key codes, characters:** the tables of section 4.6. `time_ms`: the host's millisecond clock when received.
- **Audio.** An 8-bit sample is `(s - 128) * 256`. A gain is the product of the factors; a sample is rounded to the nearest, ties away
  from zero; a sum is saturated to -32768 to 32767. The volume factor is `10 ^ (v / 2000)` and the master factor `value / 65535`.
  The count of voices, the cuts, the files and the table are `host-display.md`'s.

## 6. Quirks

None of its own. The key, character and button rules of section 4.6 are the platform behaviour that the game was written against (`host-display.md`, Q6.16 for
the characters), stated there because the game depends on them; the quirks of `host-display.md` (section 6.6 and 6.7) hold for what the host plays and receives.

## 7. Examples

### 7.1 The windowed smoke check

The check runs in the VM image and in btm's CI, under `Xvfb` (`xvfb-run`) with a software adapter (`lavapipe` or `llvmpipe`), with no
audio device. It has nine parts (A, B, B2, C, C2, D, E, F and G), and passes when all nine do. Its program is a binary of the window crate (the crate's notes say its name and arguments); it opens
the window through the same slots as the game does (`host_window_open`, `host_display_mode_set`, `host_frame_*`, `host_palette_*`, `host_pump_events`,
`host_event_next`), takes the frames from the gate host's rasteriser code, and reads the frame texture and the scaling pass back through
hooks of its own that the window crate keeps for the check.

**A. The frames.** For each of these lists of the kit, `kit:reference/core/raster-made/<name>.txt`, with the made game directory
that `kit:tools/rastermade.py` makes (no retail file is needed): `wrap-polygon`, `dither-wide`, `polygon-side-turns-back`,
`shard-flat`, `model-noz-unit`; and, when a retail game directory is given, the lists of `kit:reference/displaylists/` of the scenarios
`ui-debug-keys`, `ui-scroll-groups` and `load-input` up to the last tick of their `frames` line (their expected frames are the stored ones, `kit:reference/frames/<scenario>/<tick>.bin`, the frame files of `kit:docs/frame-dump.md`). The window host draws every frame line of
the list in order from blank targets (a target keeps what it holds from one frame to the next, as the gate host's does), presents each frame, and reads back the 640 by 480 texture that it made from the frame, before the cursor and before
scaling, as 4 bytes a pixel. For each tick that `frame-dump` is asked for, the texture of the first frame of the list with that tick (later frames of the same tick are redraws) must equal, byte for byte, the frame that the
gate host's `frame-dump` call makes for the same list and tick (`kit:docs/frame-dump.md`), converted to red, green, blue and 255 through the
palette of that frame dump. For the five made lists that frame is stored in the kit, `kit:reference/rastermade/frames/<name>/20.bin.xz` (the
frame file of `kit:docs/frame-dump.md`, tick 20), so the check needs no gate host to judge them.

**B. The conversion and the scaling.** The same texture is drawn through the host's scaling pass into an off-screen target at the
factors 1 and 3 (inner sizes 640 by 480 and 1920 by 1440) and read back: every pixel of a block of `f` by `f` equals the
texture's pixel of the block, byte for byte (alpha 255).

**B2. The window's surface.** The window is opened under `Xvfb` with a screen of at least 2000 by 1500, started with a framebuffer
file (`-fbdir`; the XWD header in the file gives its pixel layout and byte order), moved to the screen's origin and set to the inner size 1500 by 1000 (as in part C), and the frame of the list `wrap-polygon` is presented
with its palette. The screen's contents at the window's area then show the frame at the factor 2 and the offset (110, 20): every
pixel of the 1280 by 960 picture is the red, green and blue bytes of the palette entry of the frame pixel it comes from, exactly, with no gamma or
colour-space change; and every pixel of the border that is outside the picture is one colour (the cursor is `cursor - - -`, so none is over the frame).

**C. The input.** The check starts the window host under `Xvfb` with a screen of at least 2000 by 1500 (for example `-screen 0 2000x1500x24`), moves the window to
the screen's origin and sets its inner size to 1500 by 1000 after it opens (`xdotool windowmove` and `windowsize`; so `f` is 2, `ox` is 110 and
`oy` is 20), gives it the focus (`xdotool windowfocus`, or a window manager), and sends the `input` lines of the scenario files of
`ui-debug-keys`, `ui-scroll-groups` and `load-input` (`kit:reference/scenarios/`) as X events by `xdotool` (each `mouse` position `x y`
of a line is sent as the window position `(110 + 2x + 1, 20 + 2y + 1)`; `key down` and `key up` of a key name as a key press and
release of the key that makes its virtual-key code; `char c` as the key press that makes the character `c` with the Shift key
as the character needs). The host writes the events that `host_event_next` gave, one line each (type, `a`, `b`, `x`, `y`, `buttons`).
The host's events are compared with what the script says, in three groups, each in order:

- **The mouse events.** A `mouse move x y` is a `MOUSE_MOVE` at `x y`; a `mouse left down x y` is an `LBUTTON_DOWN` at `x y` with
  `buttons` 0x01 (plus the modifier bits held), a `mouse left up x y` an `LBUTTON_UP` at `x y` with `buttons` 0 (plus the modifier bits held),
  and the same with 0x02 and `RBUTTON` for the right button. A `MOUSE_MOVE` that the pointer's move to a button's place makes before
  the button event, and a run of `MOUSE_MOVE` events, are collapsed to the last of the run before the comparison.
- **The key events of the named keys.** A `key down K` is a `KEY_DOWN` of the virtual-key code of `K` (the `SYS` form while an Alt key is held and
  for Alt's own key), a `key up K` the matching up event; a `KEY_DOWN` that repeats a key already down, with no up event between, is dropped.
  Only the events of keys that a `key` line names are compared. The events of the keys that `xdotool` presses to make a character, and Shift's
  own events for it, are not compared (Shift named by a `key` line is compared).
- **The characters.** A `char c` is one `CHAR` of `c`, and the `CHAR` events are compared in order with the `char` lines. A `CHAR` made while a
  key that a `key` line names is held (the control codes 1 to 26 that a letter makes with Ctrl held, for one) is not compared.

The first event of the run, a `FOCUS` with `a` 1, and the events of no group above (the focus events, the `KEY_DOWN` and `KEY_UP` of a
character's key) are left out of the comparison.

**C2. Other sizes and keys.** The same program runs, with the window at the screen's origin, at the inner sizes below, and for each position `(px, py)` (the pointer
moved there with `xdotool mousemove`, the window's top left corner being the screen's origin) the host must queue one `MOUSE_MOVE` whose `x y` is the frame position given:

| Inner size | `f`, `ox`, `oy` | `(px, py)` and the frame position |
| --- | --- | --- |
| 640 by 480 | 1, 0, 0 | (0, 0) gives (0, 0); (639, 479) gives (639, 479); (320, 240) gives (320, 240) |
| 1000 by 1000 | 1, 180, 260 | (100, 100) gives (0, 0); (500, 500) gives (320, 240); (999, 999) gives (639, 479) |
| 1501 by 1001 | 2, 110, 20 | (109, 19) gives (0, 0); (111, 21) gives (0, 0); (1500, 1000) gives (639, 479) |
| 1921 by 1441 | 3, 0, 0 | (0, 0) gives (0, 0); (1000, 700) gives (333, 233); (1920, 1440) gives (639, 479) |

The check runs the host, pumping events, while `xdotool` runs (a key that `xdotool type` binds for a few milliseconds is read while it is bound). At the first size it also sends the keys `Escape`, `space`, `Return`, `bracketleft` and `F10` and the character `é` (`xdotool key` and `xdotool type`), and the host must queue
the `KEY_DOWN` and `KEY_UP` of the codes 27, 32, 13, 219 (and no key event for `é`) and the `SYS_KEY_DOWN` and `SYS_KEY_UP` of 121, with the repeat and the
comparison rules of part C, and a `CHAR` 233 (0xE9) for `é`; the other `CHAR` events (27, 32, 13 and the character of `[`) are not compared.

**Fixtures.** How the check gives the host the music directory of part D, how it arms the outcomes of part G, how it asks the child of part G to run, and which program arguments it takes are the window crate's own and are in its notes: they are fixtures of the check, no section of this spec judges their form, and a host may arrange them as it likes as long as the check can reach what parts D and G need.

**D. The music.** The check makes a game directory of its own with two music files (the directory reaches the host as the fixtures above say). A *silent frame* is 417 bytes: the four bytes `FF FB 90 00`
(MPEG 1 layer III, 44100 Hz, 128 kbit/s, stereo, no checksum, no padding) and 413 bytes of 0; it lasts 1152/44100 s, 26.122 ms. `music/0.mp3` is
20 silent frames in a row (522.449 ms) and `music/1.mp3` is 10 (261.224 ms); there is no `music/2.mp3`. The device runs with no audio device (section 4.7). The check
polls with a pause of about 5 ms between rounds, and every slot call it makes must return within 50 ms of the host's clock. The part needs no window. A step whose only failure is a bound stated in milliseconds (the windows of the notices, the pairs of a track and a position, the first position after a play, the 50 ms of a slot call, and the pause; step 1 is not repeated) is repeated once, after the check has taken the events that are queued; a second failure is a failure. A bound that runs from the call of a play slot is counted from just before the call to the moment the notice is taken. In order:

1. Before `host_music_open`, `host_music_track_count` is -1. After it (it returns 1), the count is 2; `host_music_track_length` of 1 is 522 or 523 and of 2 is 261 or 262;
   `host_music_track_start` of 1, 2 and 3 are 0, the length of track 1, and the sum of the two lengths (call the last `end`); `host_music_track_is_audio` of 1 and 2 is 1.
2. **The end of a track and of the play.** `host_music_play_tracks(1, 0)` returns 1. Until the `HOST_EVENT_MEDIA_NOTIFY` is taken, each round makes its reads in this order: `host_music_playing`, `host_music_position`,
   `host_music_current_track` (and, in its first round only, calls `host_mixer_set(HOST_MIXER_CD, 0, 0xFFFFFFFF)` once, which judges that a slot does not wait for the music), and then takes the events. The track number is
   1 and then 2, never any other value and never back; the position never decreases; a read of 2 comes with a position not below the start of track 2 less 150 ms, and a read of 1 with
   a position not above that start plus 150 ms; `host_music_playing` reads 1 in the first round after the call and in every round until one reads 0, and the notice is taken in the round of the first read of 0, in a later one within 50 ms of it, or in a round whose read of `host_music_playing` was 1 because the play ended after that read (the reads after the notice judge it). The notice (`a` 1, `b` 0) arrives once, not sooner than 700 ms and not later than 1500 ms after the call. After it is taken, the check reads again: `host_music_playing` is 0, `host_music_current_track` is 2 and `host_music_position` is within 1 of `end`.
3. **From a position.** `host_music_play_range(100, 400)` returns 1; 100 ms later `host_music_pause` returns 1 (a run in which the position the pause leaves is outside 100 to 399 with `host_music_playing` 0, because the machine stalled, is repeated once, after the check has taken the events that are queued), and the position `p` it leaves (`host_music_position`) is from 100 up to 399, with
   `host_music_playing` 0 and the track 1; 100 ms later the same reads of `host_music_position` and `host_music_playing` give `p` and 0 again. `host_music_play_range(p, 400)` returns 1; each round's position is not below `p`, never decreases, and is within 100 ms
   of `p` in the first round; the notice arrives not sooner than 400 - `p` - 100 ms and not later than 400 - `p` + 500 ms after the call, and then the track is 1 and the position within 1 of 400. Then `host_music_play_range(600, -1)`
   returns 1, the track read at once is 2 and the position is from 600 to 700, `host_music_playing` reads 1 by the rule of step 2, and the play ends with a notice not sooner than 83 ms and not later than 1000 ms after the call, at a position within 1 of `end`.
   `host_music_stop` returns 1 and then the track and the position are -1; `host_music_close` makes `host_music_playing` -1.

**E. The pump from a second thread.** The window is open and placed as in part C (inner size 1500 by 1000 at the screen's origin), and the check has taken the events queued at the start (the `FOCUS`), so that none is queued. The host takes `SIGINT` and `SIGTERM` from its first call of `host_window_open` or `host_pump_events`. A second thread `T`, which did not open the window,
calls `host_pump_events(1)` while the thread that opened it, `O`, takes no events and pumps nothing (`O`'s own calls of case 3 use `wait` 1). The cases run in this order, each, except case 3, starting with the call of `T` and a pause of `O` of at least 300 ms; the thread time of `T` (its processor clock) must grow
by less than 60 ms during the wait of a case, and `T` must not return before the action of `O`:

1. `O` calls `host_window_post` with `HOST_EVENT_PALETTE_QUERY` (an event type that the host makes none of): the call of `T` returns 1 within 250 ms after the post, and `O`'s `host_event_next` then gives that event (a `FOCUS` aside) and nothing else. 100 ms into the wait the check moves the pointer to the screen point (700, 500), after first moving it to the point (50, 50) outside the picture's area, with `xdotool mousemove`, and `T` must not return because of it.
2. `O` calls `host_post_quit`: the call of `T` returns 0 within 250 ms after it.
3. With one event queued by `host_window_post` before the call, a call of `host_pump_events(1)` returns 1 within 50 ms on `T`, and 100 such calls one after another on `O`, with an event queued, take less than 500 ms together. (Before case 4, `O` takes every event that is queued, the pointer moves of case 1 included.)
4. `O` sends `SIGTERM` to the program's own process (the check installs no handler of its own; this is the last action of part E, the request is used up once `CLOSE` is taken, and parts F and G run after it); the check takes every event queued before it goes on to part F: the call of `T` returns 1 within 250 ms after it; then `O` calls `host_pump_events(0)` once and its `host_event_next` gives `HOST_EVENT_CLOSE` (other events aside).

**F. A palette change with no pump.** The window is set up as in part B2 (the display is set up with `host_display_mode_set`, and the frame is presented as part B2 does it), and the frame of `wrap-polygon` is presented with its palette, which reached the host by `host_palette_create` or `host_palette_set` before the present, and shown (B2's comparison passes). Then the program
calls `host_palette_set(0, 256, entries)`, where `entries` are the 256 entries `host_palette_get` gives, each with red, green and blue replaced by 255 less their values (the fourth byte as it was), and from that call until the
comparison makes no call of `host_pump_events`, no present and no other slot that shows a frame, only `host_sleep_ms`. 250 ms after the call, the screen's contents at the window's area must be the picture of B2 made
with the changed palette, pixel for pixel (the same comparison as B2, the border colour excepted).

**G. A lost surface and a lost adapter.** The window is set up as in part B2 (the child's too). There are three rounds, one for each outcome that an attempt to get the window's surface to draw into can have other than a texture: *lost*, *outdated*, *timed out*.
In each round the program presents the frame of `shard-flat` first (the screen shows it, as part B2 compares), pumps nothing and makes no call that shows a frame from then on until the present below has returned, arms the outcome through the fixtures, so that
the next such attempt, which the next present makes, has that outcome and the attempt after it succeeds, and presents the frame of `wrap-polygon`. The program then calls `host_pump_events(0)` every 20 ms, and within
1 s of the present the screen must show the frame of `wrap-polygon` as part B2 says, so that only a present made again can produce it; the retry queues no event (a `FOCUS` aside), `host_frame_read` (with a pitch of 640 and a palette buffer of 1024 bytes) gives the frame of `wrap-polygon`, and the host
does not end. The program that runs the check also starts the smoke program again as a child process, under the same virtual X server, with the fixtures set to make the adapter report that it is lost for good, and the child presents a frame: the child opens its window as part B2 does (the check places it, as in part B2, before the child presents), writes the line `presenting` to its standard output (flushed) just before it presents, and it must end with exit status 1 within 2 s of that line, with at least one non-empty line on
its standard error that is not among the lines on the standard error of the same child run without that setting (the run without the setting presents, ends by itself with status 0, and both standard errors are read after the two children have ended; compared as text with its time stamps and its digits, if any, removed; its own text is free), whether or not the presenting call returns (after the line, the child pumps with `host_pump_events(0)` every 20 ms for 3 s, and in the run without the setting then ends by itself with status 0); the parent observes the line and the status.

**The report.** The program that runs the check writes one line for each part it ran, `smoke A: pass`, `smoke B: pass`, `smoke B2: pass`, `smoke C: pass`, `smoke C2: pass`,
`smoke D: pass`, `smoke E: pass`, `smoke F: pass`, `smoke G: pass`
(or `smoke X: fail` followed by the first difference: the list and tick, the pixel, the event number, or the case and the value read), and exits with status 0 when
every part passed and with another status otherwise. The pointer of `Xvfb` starts at the middle of the screen, so a `MOUSE_MOVE` can come before the first event of the script; the collapse rule of part C leaves it out. Its command line, and how to run it by hand under `xvfb-run`, are in the notes
of the window crate; btm's CI runs it on Linux.

### 7.2 The mixer, with no device

The mixer is run offline, at 11025 Hz, with a sound table entry of one 8-bit mono sound `80 FF 00 90`, as one `play` request at volume
-585 unplaced and the effects master 65535 (`value / 65535 = 1`):

| Source byte | Converted | Output sample (both channels) |
| --- | --- | --- |
| `0x80` | 0 | 0 |
| `0xFF` | 32512 | 16578 |
| `0x00` | -32768 | -16709 |
| `0x90` | 4096 | 2089 |

With the effects master at its default setting of 27 (`27 * 1024 = 27648`, factor `27648 / 65535`, 0.42188), the same request gives
`0xFF` -> 6994, `0x00` -> -7049, `0x90` -> 881. Two voices of `0xFF` at volume 0 sum to 65024 and saturate to 32767.

### 7.3 The pointer

For a window of inner size 1500 by 1000: `f` is 2, `ox` is 110 and `oy` is 20. The pointer at physical pixel (110, 20) is the frame position
(0, 0); at (1389.9, 979.9) it is (639, 479); at (1500, 1000) it is (639, 479); at (50, 500) it is (0, 240). A window of 1919 by 1079 has `f` 2,
`ox` 319, `oy` 59, and the pointer at (960, 540) is (320, 240). A window of 640 by 480 has `f` 1 and offset (0, 0).

### 7.4 What no check reaches

These are not judged by the smoke check, by a vector or by a test of the kit; a review judges the code against this text, and a host may do what is said here.
They are for the player's play-test (#1678) and the review.

- **The retail lists of part A.** They run only where a retail game directory is given, and neither btm's CI nor the VM has one: run by hand on a machine that
  has it, as the notes of the crate say. A host may be built and judged on the made lists alone until a retail run is made; one that passes them and presents the retail lists differently is wrong, and no check says so before that run.
- **A surface or an adapter lost on a real window system.** Part G drives the host's reaction through fixtures (section 4.9: made again with no event, or the program ends with status 1); a
  software adapter cannot lose either, so how a real window system reports a lost surface is not judged, nor is whether the line of the lost adapter names the cause (part G
  requires only a line that the same run without the setting does not write). A host does not retry an adapter lost for good without end: section 4.9 ends the program.
  Part G drives a present only: an adapter found lost inside `host_window_open` or by a redraw, the start with no adapter or no display server (section 4.9), and `SIGINT` are judged by the review alone.
- **A damaged music file, and what is heard.** Part D plays well-made files only, and it cannot tell a host that decodes the whole of each file from one that decodes only when a play starts and then keeps the clock (the decoder is free, section 2.5, but a file that cannot be decoded when a play starts makes the play return 0, section 4.7). A track that fails to decode part way is not judged: a host may end the play as if it reached
  its end (with `HOST_EVENT_MEDIA_NOTIFY`) or play silence to the end of the track's length, and it must not stop or hang the host, panic out of a slot, or leave `host_music_playing` 1 with no end to come.
  The first sample heard after a play starts at a position, the decoder's delay, the length found for a file of another frame layout (part D makes one layout, with a
  length that may be off by 1 ms) and the audio device are free (section 2.5); `host_music_position` is the play position of the clock, as the slot says.
- **The path of the sound request and the stream request into the host.** What reaches the host is `specs/engine-play.md`, 4.12; the form in which a host offers the path is free, so no check calls
  the path the engine will use. The mixer is judged given the requests (section 7.2), and what a request means is `host-display.md`'s; a host may offer the path in any form.
- **The music slots' edges and the music's gain.** The edges of section 4.7 (a nonzero `last`, the answers of a closed device, a second open), what `host_music_open` and the lengths give for a file that cannot be parsed (a host may count it as a track of length 0 whose plays return 0, or stop the count before it), and the gain of the live music (the rule of section 4.7: the gain of the music master line; what is free is the level and latency of the audio device itself) are judged by the review alone; so is the 100 ms of section 4.4 for a write to the frame on the screen, and the half of section 4.3's wait rule that a window message ends the opener's wait (part E judges the other thread).
- **The fixtures.** Parts D and G run through fixtures that the notes of the crate name: a host that offers none of them does not pass the smoke check, since D and G cannot run, and the review judges its code against sections 4.7 and 4.9 meanwhile.
- **Confinement of the pointer on a given desktop** (a host may run without it where the request is refused, section 4.5), the audio device and its latency, the look of the cursor, the window system's own close request (a `SIGTERM` is part E's), and the
  behaviour where the platform lacks a feature (no Wayland pointer-constraints, no audio device other than that the host starts without sound).

## 8. Kit version

Kit `interfaces-v197` and `reference-traces-v101`.

The kit this spec was written against is the pair `interfaces-v197` with `reference-traces-v101`, `kit:interfaces/host.h` version 3.2.
