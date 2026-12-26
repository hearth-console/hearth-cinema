//! Plays the videos of the server, and tells it where the viewer is.

use std::time::Duration;

use jiff::{SignedDuration, Timestamp, Unit};
use serde_json::json;
use tracing::info;
use ureq::http::header::AUTHORIZATION;

use super::answers::{Item, Segment, Segments, Stream, UserData};
use super::library::{seconds, ticks};
use super::{Result, Server, Session};
use crate::language::Language;
use crate::owed::{Debt, Mark, is_missed};
use crate::playback::Course;
use crate::tracks::{self, Purpose, SubtitlesFile};

/// The film waits for them.
const SUBTITLES_WITHIN: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Start,
    Progress,
    Stop,
    /// It gave no place: what the server knows of it stays.
    Fail,
}

/// What the server makes of a place that it is told late.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// It has it from now on, with this mark.
    Told(Option<Mark>),
    /// It has another place since, which stays.
    Elsewhere,
}

impl Moment {
    pub(super) fn path(self) -> &'static str {
        match self {
            Self::Start => "Sessions/Playing",
            Self::Progress => "Sessions/Playing/Progress",
            Self::Stop | Self::Fail => "Sessions/Playing/Stopped",
        }
    }
}

impl Server {
    /// The address of a video, as its file is. The server gives it to anyone:
    /// the viewer's token must not go with it, as a video may lead to others
    /// elsewhere.
    ///
    /// The version is named, or the server gives the best one that it has.
    pub fn video(&self, id: &str) -> String {
        self.common.url(&format!(
            "Videos/{id}/stream?static=true&mediaSourceId={id}"
        ))
    }

    /// The subtitles of a video that are not in its file. The server gives them
    /// to anyone too.
    pub fn subtitles(&self, session: &Session, id: &str) -> Result<Vec<SubtitlesFile>> {
        let video: Item = self.common.get_within(
            SUBTITLES_WITHIN,
            &format!("Items/{id}"),
            &[("userId", &session.viewer), ("fields", "MediaStreams")],
            Some(session),
        )?;
        let files = video.media_streams.into_iter().filter_map(|stream| {
            let index = stream.index;
            let format = format(&stream)?;
            let (purpose, is_forced) = tracks::told_by(&stream.title);
            Some(SubtitlesFile {
                location: self.common.url(&format!(
                    "Videos/{id}/{id}/Subtitles/{index}/Stream.{format}"
                )),
                language: Language::read(&stream.language),
                purpose: if stream.is_hearing_impaired {
                    Purpose::Impaired
                } else {
                    purpose
                },
                is_forced: is_forced || stream.is_forced,
                title: stream.title,
            })
        });
        Ok(files.collect())
    }

    /// The intro and the credits of a video, when the server has looked for
    /// them.
    pub fn course(&self, session: &Session, id: &str) -> Result<Course> {
        let segments: Segments =
            self.common
                .get(&format!("MediaSegments/{id}"), &[], Some(session))?;
        Ok(course(&segments.items))
    }

    /// That of the place which the server has for a video.
    pub fn mark(&self, session: &Session, id: &str) -> Result<Option<Mark>> {
        Ok(self.user_data(session, id)?.mark())
    }

    fn user_data(&self, session: &Session, id: &str) -> Result<UserData> {
        let query = [("userId", session.viewer.as_str())];
        self.common.get(&user_data(id), &query, Some(session))
    }

    /// Tells where the viewer was in a video when the server was away, unless
    /// they went on elsewhere since. One that they watched to its end stays
    /// watched all the same.
    pub fn put_place(&self, session: &Session, id: &str, debt: &Debt) -> Result<Heard> {
        let known = self.user_data(session, id)?;
        let is_last = debt.is_last(known.mark().as_ref());
        if !is_last && !debt.place.watched {
            if !is_missed(&debt.place, known.mark()) {
                return Ok(Heard::Told(known.mark()));
            }
            info!("the viewer has watched a film elsewhere since");
            return Ok(Heard::Elsewhere);
        }
        let played = known.played || debt.place.watched;
        let position = if is_last {
            ticks(debt.place.position)
        } else {
            known.playback_position_ticks
        };
        // The last one, whatever the clock of this device says.
        let last = known.last_played_date;
        let after = last.and_then(|last| last.checked_add(SignedDuration::from_secs(1)).ok());
        let date = after.map_or(debt.place.date, |after| after.max(debt.place.date));
        // The server keeps no more of it.
        let date = date.round(Unit::Microsecond).unwrap_or(date);
        self.common
            .agent()
            .post(self.common.url(&user_data(id)))
            .query_pairs([("userId", session.viewer.as_str())])
            .header(AUTHORIZATION, self.common.authorization(Some(session)))
            .send_json(json!({
                "PlaybackPositionTicks": position,
                "Played": played,
                "LastPlayedDate": date,
            }))?;
        Ok(Heard::Told(Mark::new(seconds(position), played)))
    }

    /// The viewer said at `date` that they have watched this title or video, or
    /// that they have not. The server does the same with all that it holds.
    pub fn mark_watched(
        &self,
        session: &Session,
        id: &str,
        is_watched: bool,
        date: Timestamp,
    ) -> Result<()> {
        let address = self.common.url(&format!("UserPlayedItems/{id}"));
        let authorization = self.common.authorization(Some(session));
        let agent = self.common.agent();
        if is_watched {
            agent
                .post(address)
                .query("userId", &session.viewer)
                .query("datePlayed", date.to_string())
                .header(AUTHORIZATION, authorization)
                .send_empty()?;
        } else {
            agent
                .delete(address)
                .query("userId", &session.viewer)
                .header(AUTHORIZATION, authorization)
                .call()?;
        }
        Ok(())
    }

    pub fn tell(&self, session: &Session, id: &str, moment: Moment, position: f64) -> Result<()> {
        self.common
            .agent()
            .post(self.common.url(moment.path()))
            .header(AUTHORIZATION, self.common.authorization(Some(session)))
            .send_json(json!({
                "ItemId": id,
                "PositionTicks": ticks(position),
                "CanSeek": true,
                "PlayMethod": "DirectPlay",
                "Failed": moment == Moment::Fail,
            }))?;
        Ok(())
    }
}

fn user_data(id: &str) -> String {
    format!("UserItems/{id}/UserData")
}

fn course(segments: &[Segment]) -> Course {
    let part = |kind| {
        segments
            .iter()
            .filter(move |segment| segment.kind == kind && segment.start_ticks < segment.end_ticks)
            .map(|segment| seconds(segment.start_ticks)..seconds(segment.end_ticks))
    };
    Course {
        intro: part("Intro").next(),
        credits: part("Outro").next_back().map(|credits| credits.start),
        ..Course::default()
    }
}

/// The format to ask for, of subtitles in a file of their own that libmpv
/// reads.
fn format(stream: &Stream) -> Option<&'static str> {
    if stream.kind != "Subtitle" || !stream.is_external {
        return None;
    }
    match &*stream.codec.to_lowercase() {
        "ass" => Some("ass"),
        "ssa" => Some("ssa"),
        _ if stream.is_text_subtitle_stream => Some("srt"),
        "pgssub" => Some("pgssub"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_credits_are_those_of_the_end() -> serde_json::Result<()> {
        let segments: Segments = serde_json::from_str(
            r#"{"Items":[
                {"Type":"Recap","StartTicks":0,"EndTicks":100000000},
                {"Type":"Intro","StartTicks":100000000,"EndTicks":900000000},
                {"Type":"Outro","StartTicks":5000000000,"EndTicks":5000000000},
                {"Type":"Outro","StartTicks":12000000000,"EndTicks":13000000000}
            ]}"#,
        )?;
        let found = course(&segments.items);
        assert_eq!(found.intro, Some(10.0..90.0));
        assert_eq!(found.credits, Some(1200.0));
        Ok(())
    }
}
