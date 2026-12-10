//! Reads podcast episode metadata, which Spotify serves apart from songs, into song rows.

use std::collections::HashMap;
use std::time::Duration;

use spotifyapis::proto::extended_metadata::{
    Episode as EpisodeMessage, ExtensionKind, ImageGroup, MetadataKey, MetadataPayload,
};

use crate::{collection, identity, wire};
use music::Track;

/// The one extension an episode is read with; song extensions return nothing for it.
const EPISODE_DETAILS: &[ExtensionKind] = &[ExtensionKind::EpisodeV4];

/// Whether a catalogue URI names an episode.
pub(crate) fn is(uri: &str) -> bool {
    uri.starts_with(identity::EPISODE_URI)
}

/// The extensions to request for `uri`: the episode extension for an episode, else `kinds`.
pub(crate) fn kinds<'a>(uri: &str, kinds: &'a [ExtensionKind]) -> &'a [ExtensionKind] {
    match is(uri) {
        true => EPISODE_DETAILS,
        false => kinds,
    }
}

/// Builds the row for an episode from a metadata batch. Episodes Spotify no longer supplies
/// come back as an empty message, which is not a row the user can identify or play, so they
/// are left out.
pub(crate) fn take(data: &mut HashMap<MetadataKey, MetadataPayload>, uri: &str) -> Option<Track> {
    let episode: EpisodeMessage = collection::take(data, ExtensionKind::EpisodeV4, uri)?;
    episode
        .name
        .as_deref()
        .is_some_and(|name| !name.is_empty())
        .then(|| track_from(uri, &episode))
}

/// Maps episode audio onto the existing row, without creating artist or album routes for a show.
fn track_from(uri: &str, episode: &EpisodeMessage) -> Track {
    let show = episode.show.as_ref();
    Track {
        id: identity::from_uri(uri).map(music::TrackId::from),
        name: episode.name().to_owned(),
        playable: !episode.audio.is_empty(),
        artists: show.map(|show| show.name()).unwrap_or_default().into(),
        cover: episode
            .cover_image
            .as_ref()
            .and_then(largest)
            .or_else(|| {
                show.and_then(|show| show.cover_image.as_ref())
                    .and_then(largest)
            })
            .map(Into::into),
        duration: Duration::from_millis(episode.duration().max(0) as u64),
        explicit: episode.explicit(),
        ..Default::default()
    }
}

/// The largest listed image. Episodes have no album from which fullscreen could load a better
/// cover later, so they take the biggest one now.
fn largest(group: &ImageGroup) -> Option<String> {
    let image = group
        .image
        .iter()
        .filter(|image| image.file_id.is_some())
        .max_by_key(|image| wire::image_width(image))?;
    wire::image_url(image.file_id())
}
