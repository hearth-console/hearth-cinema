//! The film being played: libmpv decodes it, plays its sound and draws it in
//! the window's video surface (`cpp/video_surface.h`).

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use libmpv2::events::{Event, PropertyData};
use libmpv2::{EndFileReason, Format, Mpv, mpv_end_file_reason, mpv_error};
use serde::Deserialize;
use tracing::{error, warn};

use crate::language::Language;
use crate::playback::Order;
use crate::preferences::Size;
use crate::title;
use crate::tracks::{self, Purpose, SubtitlesFile, Track};

/// How much libmpv keeps of a film, and of a channel, for which it is as far
/// back as the viewer can go: ten minutes at ten megabits a second.
const KEPT: i64 = 150 * 1024 * 1024;
const KEPT_LIVE: i64 = 768 * 1024 * 1024;

/// What is kept of a channel changes with each picture.
const KEPT_TOLD_EVERY: Duration = Duration::from_secs(1);

/// The only protocols that a file can lead to.
const LOCAL: &str = "protocol_whitelist=[file,crypto,data]";

const POSITION: &str = "time-pos";
const LENGTH: &str = "duration";
/// The channels of the sound, as it is decoded.
const LAYOUT: &str = "audio-params/channels";
/// How much is read ahead of the viewer, in seconds.
const AHEAD: &str = "demuxer-cache-duration";
/// Whether no more is read ahead for now.
const IDLE: &str = "demuxer-cache-idle";
/// Below this much ahead, in seconds, the film lacks what the server gives.
const SHORT_AHEAD: f64 = 10.0;
/// It has enough from this much.
const ENOUGH_AHEAD: f64 = 30.0;
/// The option for the subtitles in files of their own.
const FILES: &str = "sub-files";
/// The formats of the subtitles that are pictures, by their names in FFmpeg.
const DRAWN_SUBTITLES: [&str; 5] = [
    "dvb_subtitle",
    "dvb_teletext",
    "dvd_subtitle",
    "hdmv_pgs_subtitle",
    "xsub",
];
/// The type of the tracks that are subtitles.
const SUBTITLES: &str = "sub";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("libmpv: {0}")]
    Mpv(#[from] libmpv2::Error),
    #[error("the path of the film is not UTF-8")]
    Path,
    #[error("cannot start the thread that follows the film: {0}")]
    Thread(#[from] std::io::Error),
}

/// What happens to the film.
#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    Opened(Opened),
    /// The film is this long, in seconds, as far as is known now.
    Lasts(f64),
    /// What libmpv keeps of a channel, in seconds.
    Keeps(Range<f64>),
    /// Whether the film needs all that the server can give.
    LacksBuffer(bool),
    /// The picture at this position, in seconds, is shown.
    Reached(f64),
    /// The film shows its first picture, or the one where it was last sent.
    Arrived,
    Ended,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    pub title: String,
    /// Whether it can go to another place.
    pub seekable: bool,
    /// Where each scene starts, in order.
    pub scenes: Vec<f64>,
    pub voices: Vec<Track>,
    pub subtitles: Vec<Track>,
}

/// Where the subtitles are over the picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Height {
    #[default]
    Bottom,
    /// Above the title and the buttons.
    Middle,
    /// Away from an open list.
    Top,
    /// The film is searched: they are those of the place that is left.
    Hidden,
}

pub struct Film {
    mpv: Arc<Mpv>,
    /// Whether the voices are raised over the rest of the sound.
    has_clear_voices: Arc<AtomicBool>,
    /// Follows the film, once there is one.
    follower: Option<JoinHandle<()>>,
}

impl Film {
    pub fn new() -> Result<Self, Error> {
        let mpv = Mpv::with_initializer(|options| {
            // One pass per picture suits the chip of a television. The several
            // that mpv makes by default also leave a paused film black in
            // Android's emulator, for a reason still to be found.
            if cfg!(target_os = "android") {
                options.set_option("profile", "fast")?;
            }
            options.set_option("vo", "libmpv")?;
            options.set_option("hwdec", "auto-safe")?;
            // The second would hand the address to another program. A libmpv
            // built without scripts has neither.
            for scripts in ["load-scripts", "ytdl"] {
                match options.set_option(scripts, false) {
                    Err(libmpv2::Error::Raw(mpv_error::OptionNotFound)) => {}
                    set => set?,
                }
            }
            options.set_option("tls-verify", true)?;
            // FFmpeg may not know where this system keeps them.
            if let Some(authorities) = openssl_probe::probe().cert_file {
                options.set_option("tls-ca-file", authorities.to_string_lossy().as_ref())?;
            }
            options.set_option("osd-level", 0_i64)?;
            options.set_option("sid", "no")?;
            // Nothing on Android tells which one is meant by default.
            if cfg!(target_os = "android") {
                options.set_option("sub-font", "Roboto")?;
            }
            // For a picture of 720 lines, whatever its size.
            options.set_option("sub-font-size", 38_i64)?;
            options.set_option("sub-margin-y", 40_i64)?;
            options.set_option("sub-border-size", 2.0)
        })?;
        mpv.disable_deprecated_events()?;
        for property in [POSITION, LENGTH] {
            mpv.observe_property(property, Format::Double, 0)?;
        }
        mpv.observe_property(AHEAD, Format::Double, 0)?;
        mpv.observe_property(IDLE, Format::Flag, 0)?;
        mpv.observe_property(LAYOUT, Format::String, 0)?;
        Ok(Self {
            mpv: Arc::new(mpv),
            has_clear_voices: Arc::default(),
            follower: None,
        })
    }

    /// The libmpv client, for the surface that draws the film.
    pub fn client(&self) -> *mut libmpv2_sys::mpv_handle {
        self.mpv.ctx.as_ptr()
    }

    /// Calls `report` with all that happens to the films, from another thread.
    pub fn follow(&mut self, report: impl Fn(Report) + Send + 'static) -> Result<(), Error> {
        let mpv = Arc::clone(&self.mpv);
        let has_clear_voices = Arc::clone(&self.has_clear_voices);
        self.follower = Some(
            thread::Builder::new()
                .name("film".into())
                .spawn(move || follow(&mpv, &has_clear_voices, report))?,
        );
        Ok(())
    }

    /// Opens the film at a path or an address, with its other `subtitles`, and
    /// waits at `position` for the order to play.
    pub fn open(
        &self,
        location: &str,
        subtitles: &[SubtitlesFile],
        position: f64,
        is_live: bool,
    ) -> Result<(), Error> {
        // What is not kept ahead of the viewer is kept behind them.
        let kept = if is_live { KEPT_LIVE } else { KEPT };
        self.mpv.set_property("demuxer-max-bytes", kept)?;
        self.mpv.set_property("start", position.to_string())?;
        self.mpv.set_property("pause", true)?;
        // A file could lead to an address, as a playlist does.
        let is_file = Path::new(location).is_absolute();
        let protocols = if is_file { LOCAL } else { "" };
        self.mpv.set_property("stream-lavf-o", protocols)?;
        self.mpv.command("change-list", &[FILES, "clr", ""])?;
        for file in subtitles {
            self.mpv
                .command("change-list", &[FILES, "append", &file.location])?;
        }
        self.mpv.command("loadfile", &[location])?;
        Ok(())
    }

    /// Does what the playback asks.
    pub fn obey(&self, order: Order) -> Result<(), Error> {
        match order {
            Order::Play => self.mpv.set_property("pause", false)?,
            Order::Pause => self.mpv.set_property("pause", true)?,
            Order::Seek(position) => self
                .mpv
                .command("seek", &[&position.to_string(), "absolute+exact"])?,
            Order::Speak { voice, clear } => {
                self.mpv.set_property("aid", voice)?;
                self.has_clear_voices.store(clear, Ordering::Relaxed);
                filter_sound(&self.mpv, clear)?;
            }
            Order::Subtitles { shown, second } => {
                // libmpv refuses a track that is still the other one.
                self.mpv.set_property("secondary-sid", "no")?;
                self.show("sid", shown)?;
                self.show("secondary-sid", second)?;
            }
            Order::Next | Order::Tune(_) | Order::Leave => self.mpv.command("stop", &[])?,
        }
        Ok(())
    }

    fn show(&self, place: &str, track: Option<i64>) -> Result<(), Error> {
        match track {
            Some(track) => self.mpv.set_property(place, track)?,
            None => self.mpv.set_property(place, "no")?,
        }
        Ok(())
    }

    pub fn size_subtitles(&self, size: Size) -> Result<(), Error> {
        Ok(self.mpv.set_property("sub-scale", size.scale())?)
    }

    pub fn put_subtitles(&self, height: Height) -> Result<(), Error> {
        // The lowest line, in hundredths of the height of the picture.
        let position = match height {
            Height::Bottom | Height::Hidden => 100,
            Height::Middle => 53,
            Height::Top => 15,
        };
        self.mpv.set_property("sub-pos", position)?;
        self.mpv
            .set_property("sub-visibility", height != Height::Hidden)?;
        // The second ones stay at the top, unless the others go there.
        let has_top = matches!(height, Height::Bottom | Height::Middle);
        self.mpv.set_property("secondary-sub-visibility", has_top)?;
        Ok(())
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        // Ends the thread that follows the film.
        if let Err(error) = self.mpv.command("quit", &[]) {
            warn!(%error, "the film did not close");
            return;
        }
        if self
            .follower
            .take()
            .is_some_and(|thread| thread.join().is_err())
        {
            warn!("the thread that follows the film failed");
        }
    }
}

/// Gives the sound that plays the filter it needs, or none.
fn filter_sound(mpv: &Mpv, has_clear_voices: bool) -> Result<(), libmpv2::Error> {
    let filter = has_clear_voices
        // Not known until the first of the sound is decoded.
        .then(|| mpv.get_property::<String>(LAYOUT).ok())
        .flatten()
        .map(|layout| format!("lavfi=[{}]", clear_voices(&layout)))
        .unwrap_or_default();
    mpv.set_property("af", filter)
}

/// What raises the voices over the rest of a sound, whose channels libmpv names
/// so, and brings the loud scenes closer to the others.
fn clear_voices(layout: &str) -> String {
    let voices = if layout == "mono" {
        "aformat=sample_fmts=fltp,"
    } else if layout.starts_with("6.1") || layout.starts_with("7.") {
        "aformat=sample_fmts=fltp:channel_layouts=7.1,\
         pan=7.1|FL=0.7*FL|FR=0.7*FR|FC=1.4*FC|LFE=0.6*LFE|BL=0.6*BL|BR=0.6*BR|SL=0.6*SL|SR=0.6*SR,"
    } else if layout.starts_with("5.") || ["3.0", "3.1", "4.0", "4.1"].contains(&layout) {
        "aformat=sample_fmts=fltp:channel_layouts=5.1,\
         pan=5.1|FL=0.7*FL|FR=0.7*FR|FC=1.4*FC|LFE=0.6*LFE|BL=0.6*BL|BR=0.6*BR,"
    } else {
        // Without a channel at the centre, the voices are what the two sides
        // share.
        "aformat=sample_fmts=fltp:channel_layouts=stereo,dialoguenhance=enhance=1,\
         aformat=channel_layouts=stereo,"
    };
    format!(
        "{voices}acompressor=threshold=-30dB:ratio=3:link=maximum:attack=10:release=300:makeup=4dB,\
         alimiter=limit=0.9:level=false"
    )
}

fn follow(mpv: &Mpv, has_clear_voices: &AtomicBool, report: impl Fn(Report)) {
    let mut kept_told: Option<Instant> = None;
    let mut buffer = Buffer::default();
    loop {
        match mpv.wait_event(-1.0) {
            Some(Ok(Event::Shutdown)) => break,
            Some(Ok(Event::FileLoaded)) => {
                buffer = Buffer::default();
                report(Report::Opened(describe(mpv)));
            }
            Some(Ok(Event::PropertyChange {
                name: AHEAD,
                change: PropertyData::Double(ahead),
                ..
            })) => {
                if let Some(lacks) = buffer.reads_ahead(ahead) {
                    report(Report::LacksBuffer(lacks));
                }
            }
            Some(Ok(Event::PropertyChange {
                name: IDLE,
                change: PropertyData::Flag(is_idle),
                ..
            })) => {
                if let Some(lacks) = buffer.rests(is_idle) {
                    report(Report::LacksBuffer(lacks));
                }
            }
            Some(Ok(Event::PropertyChange {
                name: POSITION,
                change: PropertyData::Double(position),
                ..
            })) => report(Report::Reached(position)),
            Some(Ok(Event::PropertyChange {
                name: LENGTH,
                change: PropertyData::Double(length),
                ..
            })) => {
                report(Report::Lasts(length));
                let is_due = kept_told.is_none_or(|told| told.elapsed() >= KEPT_TOLD_EVERY);
                if let Some(kept) = is_due.then(|| read_kept(mpv)).flatten() {
                    kept_told = Some(Instant::now());
                    report(Report::Keeps(kept));
                }
            }
            // A channel can change it from one programme to the next.
            Some(Ok(Event::PropertyChange { name: LAYOUT, .. })) => {
                if let Err(error) = filter_sound(mpv, has_clear_voices.load(Ordering::Relaxed)) {
                    warn!(%error, "the voices are not made clear");
                }
            }
            // libmpv tells it even when it found no picture to show; the film
            // has no position then.
            Some(Ok(Event::PlaybackRestart)) if mpv.get_property::<f64>(POSITION).is_ok() => {
                report(Report::Arrived);
            }
            Some(Ok(Event::EndFile(reason))) if is_end(reason) => report(Report::Ended),
            // No speaker could be opened: libmpv plays the picture to its end all
            // the same, and tells it only then.
            Some(Err(libmpv2::Error::Raw(mpv_error::AoInitFailed))) => {
                warn!("no output could play the sound of the film");
                report(Report::Ended);
            }
            Some(Err(error)) => {
                error!(%error, "the film cannot be played");
                report(Report::Failed);
            }
            _ => {}
        }
    }
}

/// Whether the film lacks what is ahead of the viewer, as libmpv tells of it.
#[derive(Default)]
struct Buffer {
    ahead: f64,
    is_idle: bool,
    /// `None` until it is told.
    told: Option<bool>,
}

impl Buffer {
    fn reads_ahead(&mut self, ahead: f64) -> Option<bool> {
        self.ahead = ahead;
        self.changed()
    }

    fn rests(&mut self, is_idle: bool) -> Option<bool> {
        self.is_idle = is_idle;
        self.changed()
    }

    /// `Some` when it is no longer what was told. Between the two marks, it
    /// stays as it was.
    fn changed(&mut self) -> Option<bool> {
        let lacks = if self.is_idle || self.ahead >= ENOUGH_AHEAD {
            false
        } else if self.ahead < SHORT_AHEAD {
            true
        } else {
            return None;
        };
        (self.told != Some(lacks)).then(|| {
            self.told = Some(lacks);
            lacks
        })
    }
}

fn is_end(reason: EndFileReason) -> bool {
    reason == mpv_end_file_reason::Eof
}

/// A track, as libmpv describes it.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Described {
    id: i64,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    codec: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    default: bool,
    #[serde(default)]
    forced: bool,
    #[serde(default)]
    visual_impaired: bool,
    #[serde(default)]
    hearing_impaired: bool,
    #[serde(default)]
    demux_channel_count: u32,
    external_filename: Option<String>,
}

impl From<Described> for Track {
    fn from(track: Described) -> Self {
        // The title of a file would be its name.
        let title = match track.external_filename {
            Some(_) => String::new(),
            None => track.title,
        };
        let (purpose, is_forced) = tracks::told_by(&title);
        Self {
            id: track.id,
            language: Language::read(&track.lang),
            purpose: if track.visual_impaired || track.hearing_impaired {
                Purpose::Impaired
            } else {
                purpose
            },
            is_forced: track.kind == SUBTITLES && (track.forced || is_forced),
            is_default: track.default,
            channels: track.demux_channel_count,
            is_drawn: DRAWN_SUBTITLES.contains(&&*track.codec),
            title,
            file: track.external_filename,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Cache {
    #[serde(default)]
    seekable_ranges: Vec<CacheRange>,
}

#[derive(Deserialize)]
struct CacheRange {
    start: f64,
    end: f64,
}

/// What can be played without reading the film again.
fn read_kept(mpv: &Mpv) -> Option<Range<f64>> {
    let described: String = mpv.get_property("demuxer-cache-state").ok()?;
    let cache: Cache = serde_json::from_str(&described).ok()?;
    let range = cache.seekable_ranges.first()?;
    Some(range.start..range.end)
}

/// The voices and the subtitles of the film.
fn read_tracks(mpv: &Mpv) -> (Vec<Track>, Vec<Track>) {
    let described: Vec<Described> = mpv
        .get_property::<String>("track-list")
        .map_err(|error| error.to_string())
        .and_then(|list| serde_json::from_str(&list).map_err(|error| error.to_string()))
        .unwrap_or_else(|error| {
            warn!(%error, "the voices and the subtitles of the film are not known");
            Vec::new()
        });
    let (mut voices, mut subtitles) = (Vec::new(), Vec::new());
    for track in described {
        match &*track.kind {
            "audio" => voices.push(track.into()),
            SUBTITLES => subtitles.push(track.into()),
            _ => {}
        }
    }
    (voices, subtitles)
}

/// What a film does not tell is left out: it plays all the same.
fn describe(mpv: &Mpv) -> Opened {
    let written: Option<String> = mpv.get_property("metadata/by-key/title").ok();
    let name: String = mpv.get_property("filename/no-ext").unwrap_or_default();
    let (voices, subtitles) = read_tracks(mpv);
    let scenes: i64 = mpv.get_property("chapter-list/count").unwrap_or_default();
    Opened {
        title: title::of_file(written.as_deref(), &name),
        seekable: mpv.get_property("seekable").unwrap_or_default(),
        scenes: (0..scenes)
            .map(|scene| mpv.get_property(&format!("chapter-list/{scene}/time")))
            .collect::<Result<_, _>>()
            .unwrap_or_default(),
        voices,
        subtitles,
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    #[test]
    fn a_film_lacks_what_is_ahead_until_it_has_enough_or_reads_no_more() {
        let mut buffer = Buffer::default();
        assert_eq!(buffer.reads_ahead(2.0), Some(true));
        assert_eq!(buffer.reads_ahead(20.0), None);
        assert_eq!(buffer.reads_ahead(31.0), Some(false));
        assert_eq!(buffer.reads_ahead(20.0), None);
        assert_eq!(buffer.reads_ahead(9.0), Some(true));
        // All that is kept is full, or the end of the film is read.
        assert_eq!(buffer.rests(true), Some(false));
    }

    /// How loud a sound is, in decibels, once it went through the filter.
    fn loudness(channels: &str, filter: &str) -> Result<f64, Box<dyn std::error::Error>> {
        let played = Command::new("ffmpeg")
            .args(["-loglevel", "error", "-f", "lavfi", "-i"])
            .arg(format!("aevalsrc={channels}:duration=3,{filter}"))
            // What the filter does at first is left out.
            .args(["-ss", "1", "-f", "f32le", "-ac", "2", "-"])
            .output()?;
        if !played.status.success() {
            return Err(String::from_utf8_lossy(&played.stderr).into());
        }
        let samples: Vec<f64> = played
            .stdout
            .chunks_exact(4)
            .map(|sample| f32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]).into())
            .collect();
        let power = samples.iter().map(|sample| sample * sample).sum::<f64>();
        #[allow(clippy::cast_precision_loss)]
        let mean = power / samples.len() as f64;
        Ok(10.0 * mean.log10())
    }

    #[test]
    fn clear_voices_are_louder_and_the_rest_is_not() -> Result<(), Box<dyn std::error::Error>> {
        let (voice, noise) = ("0.02*sin(2*PI*600*t)", "0.7*sin(2*PI*90*t)");
        for (layout, voices, noises) in [
            ("mono", "V", "N"),
            ("stereo", "V|V", "N|0"),
            ("2.1", "V|V|0", "N|0|0"),
            ("quad", "V|V|0|0", "N|0|0|0"),
            ("5.1(side)", "0|0|V|0|0|0", "N|0|0|0|0|0"),
            ("6.1", "0|0|V|0|0|0|0", "N|0|0|0|0|0|0"),
            ("7.1", "0|0|V|0|0|0|0|0", "N|0|0|0|0|0|0|0"),
        ] {
            let filter = clear_voices(layout);
            let change = |channels: &str| {
                let channels = channels.replace('V', voice).replace('N', noise);
                let source = format!("'{channels}':channel_layout={layout}");
                Ok::<_, Box<dyn std::error::Error>>(
                    loudness(&source, &filter)? - loudness(&source, "anull")?,
                )
            };
            let (voices, noises) = (change(voices)?, change(noises)?);
            assert!(voices > 3.0, "{layout}: the voices change by {voices} dB");
            assert!(noises < -12.0, "{layout}: the noises change by {noises} dB");
        }
        Ok(())
    }
}
