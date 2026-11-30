# Audio

How the port plays SimPark's sound effects, Rizzo's voice and the background music. Crate:
`crates/park-audio`. Formats: [`../formats/dwd.md`](../formats/dwd.md),
[`../formats/spd.md`](../formats/spd.md). Behaviour: the Sounds section of
[`../research/behaviour/interface.md`](../research/behaviour/interface.md).

## Requirements

From the data and the reviewed interface spec:

- **Sources.** Every sound is a DiamondWare file: `SOUNDZ.SPD` type 5 (122 interface and
  creature sounds), `RIZZO.SPD` type 5 (101 crowd lines) and type 10 (430 voice lines), and
  `BACKGND.DWD` (the music, 1.97 MB, 89 s). All 654 observed are signed 8-bit, 22,050 Hz, mono;
  the parser also admits 16-bit and multi-channel files, so the mixer accepts those too.
- **Addressing.** The game names a sound by one number, group ID + entry index (sound 4003 is
  `SOUNDZ.SPD` group 4000, entry 3). Some numbers are empty slots (20061).
- **What plays together.** Interface clicks over a looping scroll sound (20001, held while the
  compass or map viewport is dragged, then stopped), ambient creature calls every 10 s, the
  new-mail sound, and the music underneath. The microphone tool queues a spoken report that
  plays clip after clip, in order.
- **Switches.** "Sound Off" (all effects) and "Background Sounds Off" (music) are separate. The
  main menu shuts the sound system down entirely, so it is silent there.
- **Port constraints** (`AGENTS.md`): portable to Linux, Windows, macOS and Android on 64-bit
  little-endian machines; no OS code outside `#[cfg]` modules; no `unsafe`; usable headless.
- **Testability**: the same commands give the same samples, so tests can compare exactly.
- **Real-time safety**: the output callback never locks, allocates, frees or blocks.

## Decisions

### Shape

```
game thread                                   audio thread (cpal callback) or Offline
 Audio ── commands (rtrb SPSC ring) ──────────> Mixer.render(buffer)
   ^   <── events: ended voices, retired tracks ─┘   (returns every Sound and Track it held)
   └── music Feeder ── i16 samples (one SPSC ring per track) ──> Mixer music slot
```

- `park_audio::channel(&Config)` makes the pair. `Audio` stays with the game; `Mixer` is `Send`
  and goes to the output. Every `Audio` call returns at once.
- **Commands take effect at the start of the next render call.** Live, that's up to one device
  buffer of latency (a few ms to ~20 ms). Offline, it makes output a pure function of the
  command sequence and the render calls between them.
- **The mixer never frees.** Sounds are `Arc<[i16]>`; a voice that ends sends its `Sound` back
  in an event, and `Audio` drops it. The event ring is sized for every command in flight plus
  every voice, and `Audio` drains it on every call, so it can't fill; behind it sits a
  fixed-capacity overflow queue, and only if both are full does the mixer drop an object itself
  (counted in `Stats::audio_thread_frees`, which the tests require to stay 0).
- **No command is lost.** If the command ring is full, `Audio` keeps the overflow in order on
  its own side and sends it on later calls.
- `Stats` holds relaxed atomic counters (frames, underruns, steals, rejections, device errors)
  for debug overlays.

### Samples and arithmetic

- Sounds are decoded once, on the game thread, to mono 16-bit (8-bit samples ×256;
  multi-channel averaged). One sample type keeps the inner loop simple; the cost is 2× memory
  (`SOUNDZ.SPD` decoded is 11 MB). `SoundBank` decodes on first use and caches.
- **All mixing is integer.** Gains are 16.16 fixed point, the resampler position 32.32,
  accumulation `i64`. Integer results are identical on every target, with no reliance on
  float rounding modes or fused multiply-add. Floats appear only at the API edge
  (`Volume::from_linear`) and in the final conversion for float devices.
- **Gain** per frame = voice × bus × master. Volume changes are instant unless given a fade;
  fades (fade-in, fade-out, volume, bus and master changes) move linearly per frame and
  land exactly on their target (each step divides the remaining distance by the remaining
  frames).
- **Clipping**: voices are summed, scaled by the master volume, then hard-clipped to 16 bits.
  No limiter or automatic headroom: at unity gain a single sound is reproduced exactly, and
  only loud overlaps clip (the 8-bit originals are loud: the scroll loop peaks at full scale).
  If overlaps turn out harsh in play, lowering the default master volume is the first fix.

### Resampling

- Sources are converted to the device rate (usually 44.1 or 48 kHz) per voice, with a 32.32
  fixed-point step rounded up, so a sound of n frames lasts at most ⌈n × out / in⌉ frames.
- **Linear interpolation by default**; `Interpolation::Hold` (zero-order hold) is available
  for comparing with the stair-step sound of a card playing 22 kHz unfiltered. A windowed-sinc
  or polyphase filter was rejected for now: the sources are 8-bit, so the extra quality isn't
  audible, and linear is cheap enough for dozens of voices. After a sound's last sample the
  interpolation runs to silence, so endings don't click. Loops interpolate across the seam.
- Same-rate playback is the identity (step exactly 1), which the game-data test uses to check
  streamed music against the whole-file decode.

### Voices and stealing

- `Config::max_voices` (default 16) bounds simultaneous sounds; music doesn't count.
- When all voices are busy, a new sound takes the voice of: a voice already fading out, if
  any; else the lowest-priority voice whose priority isn't above the new sound's, oldest first
  on a tie. If every voice outranks it, the new sound is rejected. Both outcomes are reported
  as `EndReason::Stolen` / `Rejected`.
- `Priority` is the caller's choice. The game shell should give held loops (20001) a high
  priority so a burst of clicks can't silently steal a loop the game later stops.
- Loops: `Looping::Forever` or `Looping::Range { start, end }` (plays from 0, then repeats
  `[start, end)`), in source frames. The retail DWD files carry no loop points.

### Music

- **Streamed.** `DwdStream` reads the 50-byte header, then sample data in pieces as needed, and
  seeks back to the data start to loop. It parses the header itself because
  `park_formats::dwd::Dwd::parse` needs the whole file in memory; the checks are the same.
- Each track gets its own sample ring (`Config::music_buffer_ms`, default 2 s of source
  audio). `Audio::update`, called once per frame, tops it up on the game thread. A stall longer
  than the buffer plays silence (counted as underruns) rather than blocking the callback.
  A dedicated feeder thread would survive longer stalls; not needed while the game thread
  never blocks for seconds.
- **Swappable**: `play_music` with a fade crossfades (two slots: current and outgoing); a fade
  of 0 cuts. `stop_music` fades out. A non-looping track ends when its stream is drained and
  its producer is gone.

### Output

- **cpal**, behind the `cpal` feature (off by default), per roadmap decision D4. `cargo check`
  for any target, and every test, needs no system audio library. `CpalOutput::open_default`
  opens the default device at its preferred rate, channel count and sample format (i8/i16/i32,
  u8/u16/u32, f32/f64); the mono mix is copied to every channel. No OS-specific code in the
  crate; cpal selects the backend.
- **Offline** (`Offline`, always built): handle and mixer on one thread, rendering to a
  buffer; `wav::save` writes it out. Used by tests, the example's `--wav` mode and any headless
  run.
- Platform notes:
  - **Linux**: cpal uses ALSA; building with the feature needs the ALSA development package
    (`alsa-lib-devel` / `libasound2-dev`). PipeWire and PulseAudio are reached through their
    ALSA plugins.
  - **Windows**: WASAPI, shared mode, no extra libraries.
  - **macOS**: CoreAudio, no extra libraries.
  - **Android**: cpal's AAudio backend. The app must pause the stream when the activity goes
    to the background and resume it after (`CpalOutput::pause` / `resume`), and a device
    change or stream loss shows up as `Stats::output_errors`; reopening the output on resume
    is the shell's job. Audio focus isn't handled.

## Testing

- **Mixer unit tests** (`src/mixer/tests.rs`, through `Offline`), all sample-exact: one voice at
  the source rate reproduces the source; sums and clipping; voice, bus and master volumes;
  fades and volume ramps; stop at once and stop all; loops (whole, range, clamped, empty, the
  seam); stealing (oldest, priority, fading first, no voices); resampling through the mixer;
  stereo duplication; float output; determinism (one script twice; one render against the
  same frames split across calls); music streaming, looping, crossfade, end, underrun.
- **Resampler tests**: identity, 2× (midpoints, hold), ½, DC level, and a 1 kHz sine converted
  from 22,050 Hz to 48 kHz keeping its frequency (2,000 sign changes per second) within 1.5 %
  of the ideal waveform.
- **Format and plumbing**: synthetic DWD streaming against the whole-file decoder, header
  rejection, `SoundBank` numbering, WAV header.
- **Game data** (`tests/game_data.rs`, skipped without files): every sound of `SOUNDZ.SPD` (at
  48 kHz) and `RIZZO.SPD` types 5 and 10 (at 22,050 Hz) queued through the offline renderer,
  32 voices kept busy, each finishing normally, with no steals, rejections or audio-thread
  frees; every sound named in the interface spec exists (20061 is the known empty slot);
  `BACKGND.DWD` streamed at 22,050 Hz equals its whole-file decode sample for sample, through
  the loop seam, with no underruns.
- **Manual**: `cargo run -p park-audio --features cpal --example play -- --wav out.wav 20010`
  renders without speakers; drop `--wav` to listen.
- Not tested automatically: the live cpal path (tests never open a device), and the absence of
  allocation in the callback, which holds by construction (see Shape) rather than by a counting
  allocator, since that would need `unsafe`.

## Open questions

For observation of the original (or research, if it comes to that):

1. **How many sounds play at once** in the original, and what happens beyond that: is the new
   sound dropped, or an old one cut? The default of 16 voices and the stealing policy above are
   guesses that give the game shell room.
2. **Retriggering**: does a sound started while the same sound is playing restart it, or
   overlap? The mixer overlaps; restarting is `stop` + `play` in the shell.
3. **Relative levels** of music and effects, and whether the music loops seamlessly.
4. **Rizzo's spoken report** plays clips back to back. The shell can chain them on
   `VoiceEnd` events (one frame of gap). If gaps are audible, add a queued-play command that
   starts the next clip on the exact sample the previous one ends.
5. **Panning**: everything is mono here. Does the original pan sounds by position in the park?
6. Does the original resample (and how), or play 22,050 Hz directly? Only matters if the
   linear interpolation sounds noticeably different from the original.

Data note: the offset table in `docs/formats/dwd.md` lists frames at 40 and the data offset at
44, but the files and `park_formats::dwd` put the data length at 38, frames at 42 and the data
offset at 46 (`BACKGND.DWD`: length and frames 1,970,172, data at 56).
