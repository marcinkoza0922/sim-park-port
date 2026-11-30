//! Sample-exact tests of the mixer, through the offline renderer.

use std::io::Cursor;

use crate::command::{EndReason, Looping, PlayParams, Priority, VoiceEnd};
use crate::handle::Config;
use crate::music::DwdStream;
use crate::music::tests::dwd_file;
use crate::offline::Offline;
use crate::sound::Sound;
use crate::volume::{Bus, Volume};

/// An offline mixer at `rate` Hz, mono.
fn offline(rate: u32, voices: usize) -> Offline {
    let mut config = Config::new(rate);
    config.max_voices = voices;
    Offline::new(&config, 1)
}

/// A sound at the same rate as `offline(rate, …)`, so resampling is the identity.
fn pcm(rate: u32, samples: &[i16]) -> Sound {
    Sound::from_i16(rate, samples.to_vec())
}

fn ends(o: &mut Offline) -> Vec<(u64, EndReason)> {
    o.audio().update().into_iter().map(|e| (e.id.0, e.reason)).collect()
}

#[test]
fn one_voice_is_sample_exact() {
    let mut o = offline(22_050, 4);
    let s = Sound::from_i8(22_050, &[1, -1, 127, -128]);
    let id = o.audio().play(&s, PlayParams::default());
    assert!(o.audio().is_playing(id));
    assert_eq!(o.render(6), [256, -256, 32512, -32768, 0, 0]);
    assert_eq!(o.audio().update(), [VoiceEnd { id, reason: EndReason::Finished }]);
    assert!(!o.audio().is_playing(id));
    // The mixer's handle came back and was dropped on this thread.
    assert_eq!(s.handles(), 1);
}

#[test]
fn voices_sum_and_clip() {
    let mut o = offline(1000, 4);
    let p = PlayParams::default();
    o.audio().play(&pcm(1000, &[1000, 2000, 30_000, -30_000]), p);
    o.audio().play(&pcm(1000, &[3000, -500, 30_000, -30_000]), p);
    assert_eq!(o.render(4), [4000, 1500, 32767, -32768]);
}

#[test]
fn volumes_compose_exactly() {
    let mut o = offline(1000, 4);
    let half = Volume::from_q16(32768);
    o.audio().play(&pcm(1000, &[1000, -1001, 1000]), PlayParams::default().volume(half));
    assert_eq!(o.render(2), [500, -501]); // arithmetic shift rounds down
    o.audio().set_bus_volume(Bus::Effects, half, 0);
    o.audio().set_master_volume(half, 0);
    o.audio().play(&pcm(1000, &[4000]), PlayParams::default());
    // 1000 at ½ × ½ × ½, plus 4000 at ½ × ½.
    assert_eq!(o.render(2), [1125, 0]);
    o.audio().set_bus_volume(Bus::Effects, Volume::SILENT, 0);
    o.audio().play(&pcm(1000, &[4000]), PlayParams::default());
    o.audio().play(&pcm(1000, &[4000]), PlayParams::default().bus(Bus::Music));
    assert_eq!(o.render(1), [2000]); // only the music bus, at ½ master
}

#[test]
fn set_volume_and_fades() {
    let mut o = offline(1000, 4);
    let dc = pcm(1000, &[10_000; 20]);
    let id = o.audio().play(&dc, PlayParams::default().fade_in_ms(4));
    assert_eq!(o.render(5), [2500, 5000, 7500, 10_000, 10_000]);
    o.audio().set_volume(id, Volume::from_q16(32768), 2);
    assert_eq!(o.render(3), [7500, 5000, 5000]);
    o.audio().stop(id, 2);
    assert_eq!(o.render(3), [2500, 0, 0]);
    assert_eq!(ends(&mut o), [(0, EndReason::Stopped)]);
}

#[test]
fn stop_at_once_and_stop_all() {
    let mut o = offline(1000, 4);
    let long = pcm(1000, &[100; 100]);
    let a = o.audio().play(&long, PlayParams::default());
    o.audio().play(&long, PlayParams::default().bus(Bus::Music));
    o.audio().play(&long, PlayParams::default());
    assert_eq!(o.render(1), [300]);
    o.audio().stop(a, 0);
    assert_eq!(o.render(1), [200]);
    o.audio().stop_all(Some(Bus::Effects), 0);
    assert_eq!(o.render(1), [100]);
    o.audio().stop_all(None, 0);
    assert_eq!(o.render(1), [0]);
    let mut stopped = ends(&mut o);
    stopped.sort_unstable_by_key(|e| e.0);
    assert_eq!(stopped, [0, 1, 2].map(|id| (id, EndReason::Stopped)));
    assert_eq!(o.audio().playing(), 0);
}

#[test]
fn loops_whole_and_range() {
    let mut o = offline(1000, 4);
    let s = pcm(1000, &[1, 2, 3, 4]);
    let a = o.audio().play(&s, PlayParams::default().looping(Looping::Forever));
    assert_eq!(o.render(10), [1, 2, 3, 4, 1, 2, 3, 4, 1, 2]);
    o.audio().stop(a, 0);
    let range = Looping::Range { start: 1, end: 3 };
    o.audio().play(&s, PlayParams::default().looping(range));
    assert_eq!(o.render(8), [1, 2, 3, 2, 3, 2, 3, 2]);
    o.audio().stop_all(None, 0);
    // A range past the end is clamped; an empty one plays once.
    let past = Looping::Range { start: 2, end: 99 };
    o.audio().play(&s, PlayParams::default().looping(past));
    assert_eq!(o.render(7), [1, 2, 3, 4, 3, 4, 3]);
    o.audio().stop_all(None, 0);
    o.audio().play(&s, PlayParams::default().looping(Looping::Range { start: 3, end: 3 }));
    assert_eq!(o.render(6), [1, 2, 3, 4, 0, 0]);
}

#[test]
fn loop_seam_interpolates_across_the_jump() {
    let mut o = offline(2000, 4);
    let s = pcm(1000, &[0, 100]);
    o.audio().play(&s, PlayParams::default().looping(Looping::Forever));
    assert_eq!(o.render(6), [0, 50, 100, 50, 0, 50]);
}

#[test]
fn steals_the_oldest_voice() {
    let mut mix = offline(1000, 2);
    let long = pcm(1000, &[1; 50]);
    let params = PlayParams::default();
    let first = mix.audio().play(&long, params);
    let second = mix.audio().play(&pcm(1000, &[10; 50]), params);
    let third = mix.audio().play(&pcm(1000, &[100; 50]), params);
    assert_eq!(mix.render(1), [110]);
    assert_eq!(ends(&mut mix), [(first.0, EndReason::Stolen)]);
    assert!(mix.audio().is_playing(second) && mix.audio().is_playing(third));
    assert_eq!(mix.audio().stats().stolen(), 1);
}

#[test]
fn stealing_respects_priority() {
    let mut mix = offline(1000, 2);
    let sound = pcm(1000, &[1; 50]);
    let params = PlayParams::default();
    mix.audio().play(&sound, params.priority(Priority::HIGH));
    let second = mix.audio().play(&sound, params);
    mix.audio().play(&sound, params);
    mix.render(1);
    assert_eq!(ends(&mut mix), [(second.0, EndReason::Stolen)]);

    // Every voice outranks the newcomer: it is dropped.
    let mut mix = offline(1000, 2);
    mix.audio().play(&sound, params.priority(Priority::HIGH));
    mix.audio().play(&sound, params.priority(Priority::HIGH));
    let third = mix.audio().play(&sound, params);
    mix.render(1);
    assert_eq!(ends(&mut mix), [(third.0, EndReason::Rejected)]);
    assert_eq!(mix.audio().stats().rejected(), 1);

    // A voice already fading out goes first, whatever its age or priority.
    let mut mix = offline(1000, 2);
    mix.audio().play(&sound, params);
    let fading = mix.audio().play(&sound, params.priority(Priority::HIGH));
    mix.audio().stop(fading, 1000);
    mix.audio().play(&sound, params.priority(Priority::LOW));
    mix.render(1);
    assert_eq!(ends(&mut mix), [(fading.0, EndReason::Stolen)]);

    // No voices at all: everything is rejected.
    let mut mix = offline(1000, 0);
    mix.audio().play(&sound, params);
    assert_eq!(mix.render(1), [0]);
    assert_eq!(ends(&mut mix), [(0, EndReason::Rejected)]);
}

#[test]
fn resamples_through_the_mixer() {
    let mut o = offline(22_050, 4);
    o.audio().play(&pcm(11_025, &[0, 1000, 2000]), PlayParams::default());
    assert_eq!(o.render(8), [0, 500, 1000, 1500, 2000, 1000, 0, 0]);
    // 22,050 → 48,000: n frames last ⌈n × 48000 / 22050⌉ frames.
    let mut o = offline(48_000, 4);
    let id = o.audio().play(&pcm(22_050, &[1000; 2205]), PlayParams::default());
    let out = o.render_until_idle(10_000);
    assert_eq!(o.audio().update(), [VoiceEnd { id, reason: EndReason::Finished }]);
    assert_eq!(out.iter().rposition(|&s| s != 0), Some(4799));
}

#[test]
fn stereo_duplicates_the_mix() {
    let mut config = Config::new(1000);
    config.max_voices = 1;
    let mut o = Offline::new(&config, 2);
    o.audio().play(&pcm(1000, &[7, -7]), PlayParams::default());
    assert_eq!(o.render(3), [7, 7, -7, -7, 0, 0]);
    let mut odd = [1; 5];
    o.render_into(&mut odd); // the partial frame is silent
    assert_eq!(odd, [0; 5]);
}

#[test]
fn float_output_scales() {
    let (mut audio, mut mixer) = crate::channel(&Config::new(1000));
    audio.play(&pcm(1000, &[16384, -32768]), PlayParams::default());
    let mut out = [9.0f32; 3];
    mixer.render_f32(&mut out, 1);
    assert_eq!(out, [0.5, -1.0, 0.0]);
}

/// A busy script: overlapping sounds at another rate, loops, fades, volume changes and
/// stealing, with commands between renders.
fn script(render_sizes: &[usize]) -> Vec<i16> {
    let mut o = offline(48_000, 3);
    let tone: Vec<i16> =
        (0..3000).map(|i| i16::try_from((i * 97) % 20_000 - 10_000).unwrap()).collect();
    let a = Sound::from_i16(22_050, tone);
    let b = Sound::from_i8(11_025, &[-100, 50, 127, -128, 3, 0, 90]);
    let mut out = Vec::new();
    let loop_id = o.audio().play(&b, PlayParams::default().looping(Looping::Forever));
    for (step, &frames) in render_sizes.iter().enumerate() {
        match step % 4 {
            0 => {
                o.audio().play(&a, PlayParams::default().fade_in_ms(5));
            }
            1 => o.audio().set_volume(loop_id, Volume::from_percent(30), 7),
            2 => o.audio().set_master_volume(Volume::from_percent(80), 3),
            _ => o.audio().stop_all(Some(Bus::Effects), 2),
        }
        out.extend(o.render(frames));
    }
    out
}

#[test]
fn output_is_deterministic() {
    let sizes = [700, 1500, 64, 999, 3000, 1, 256, 4000];
    assert_eq!(script(&sizes), script(&sizes));
    // With no commands in between, how the frames are split doesn't matter.
    let mut o1 = offline(48_000, 2);
    let mut o2 = offline(48_000, 2);
    let s = Sound::from_i8(22_050, &[10, 20, -30, 40, -50, 60, -70, 80, 90, -100]);
    for o in [&mut o1, &mut o2] {
        o.audio().play(&s, PlayParams::default().looping(Looping::Forever));
    }
    let whole = o1.render(5000);
    let mut parts = o2.render(1);
    for n in [255, 256, 257, 1000, 3231] {
        parts.extend(o2.render(n));
    }
    assert_eq!(whole, parts);
}

#[test]
fn music_streams_loops_and_stops() {
    let mut o = offline(22_050, 1);
    let file = dwd_file(22_050, &[1, 2, 3]);
    let stream = DwdStream::new(Cursor::new(file)).unwrap();
    o.audio().play_music(Box::new(stream), 0).unwrap();
    assert_eq!(o.render(7), [256, 512, 768, 256, 512, 768, 256]);
    assert!(o.audio().music_playing());
    o.audio().set_bus_volume(Bus::Music, Volume::from_q16(32768), 0);
    assert_eq!(o.render(2), [256, 384]);
    o.audio().stop_music(0);
    assert_eq!(o.render(2), [0, 0]);
    o.audio().update();
    assert!(!o.audio().music_playing());
    assert_eq!(o.audio().stats().music_underruns(), 0);
}

#[test]
fn music_crossfades_and_ends() {
    let mut o = offline(1000, 1);
    let a = DwdStream::new(Cursor::new(dwd_file(1000, &[40; 100]))).unwrap();
    let b = DwdStream::new(Cursor::new(dwd_file(1000, &[80; 8]))).unwrap().looping(false);
    o.audio().play_music(Box::new(a), 0).unwrap();
    assert_eq!(o.render(1), [10_240]);
    o.audio().play_music(Box::new(b), 4).unwrap();
    // a fades 10240 → 0 while b fades 0 → 20480, over 4 frames.
    assert_eq!(o.render(4), [7680 + 5120, 5120 + 10_240, 2560 + 15_360, 20_480]);
    let rest = o.render_until_idle(100);
    assert_eq!(rest[..4], [20_480; 4]);
    assert!(rest[4..].iter().all(|&s| s == 0));
    assert!(!o.audio().music_playing());
}

#[test]
fn music_underrun_plays_silence() {
    let mut config = Config::new(1000);
    config.music_buffer_ms = 2; // two samples ahead at most
    let (mut audio, mut mixer) = crate::channel(&config);
    let stream = DwdStream::new(Cursor::new(dwd_file(1000, &[1; 100]))).unwrap();
    audio.play_music(Box::new(stream), 0).unwrap();
    let mut out = [0i16; 5];
    mixer.render_i16(&mut out, 1); // without topping up the stream
    assert_eq!(out, [256, 256, 0, 0, 0]);
    assert!(audio.stats().music_underruns() >= 3);
}
