//! The subscription's messages: how a client follows the document or the scene
//! (`docs/protocol.md`, The subscription). JSON, read and written with serde.

use serde::{Deserialize, Serialize};

use crate::scene::{Change, Entity, Job};
use crate::{Handle, Version};

/// The protocol's version this crate speaks: its release's major and minor.
pub const PROTOCOL: &str = "0.1";

/// What a client follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Topic {
    /// The document, for the UI's stores.
    Doc,
    /// The scene, for the renderer.
    Scene,
}

/// What a client sends: one `subscribe`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ClientMessage {
    /// Follow a topic.
    Subscribe {
        /// The topic.
        topic: Topic,
        /// The last version the client applied; `None` for a client with nothing yet.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        since: Option<Version>,
        /// The protocol's version the client speaks, such as [`PROTOCOL`].
        protocol: String,
    },
}

/// What the core sends a subscribed client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ServerMessage {
    /// The topic at `version`, as content: a [`Snapshot`]. The changes after it follow.
    Snapshot {
        /// Its version.
        version: Version,
        /// The snapshot's handle.
        handle: Handle,
    },
    /// A batch of changes, in version order; empty if the client is up to date.
    Changes {
        /// The changes.
        changes: Vec<Change>,
    },
    /// The client fell behind: the core closes the socket, and the client subscribes again.
    Resync,
    /// The core refused the subscription, and closes the socket.
    Error {
        /// What went wrong: one of [`error_code`]'s, or another a newer core sends.
        code: String,
        /// For people.
        message: String,
        /// With `unsupported-protocol`: the protocol's versions the core speaks.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        supported: Option<Vec<String>>,
    },
}

/// The codes of a [`ServerMessage::Error`].
pub mod error_code {
    /// The core doesn't speak the client's `protocol`.
    pub const UNSUPPORTED_PROTOCOL: &str = "unsupported-protocol";
    /// The client sent what isn't a `subscribe`, or a second one.
    pub const INVALID_MESSAGE: &str = "invalid-message";
}

/// A topic's entities at a version: the content a [`ServerMessage::Snapshot`]'s handle names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The topic.
    pub topic: Topic,
    /// Its version.
    pub version: Version,
    /// Its entities.
    pub entities: Vec<Entity>,
    /// The jobs not finished at its version: pending or running. `None`, or empty, when there
    /// are none. Since 0.1.1: a 0.1.0 reader passes over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jobs: Option<Vec<Job>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_protocol_is_the_release_s_major_and_minor() {
        // So that a release of another minor can't speak this one's protocol: the package's own
        // test holds it to ts/package.json.
        let version: Vec<&str> = env!("CARGO_PKG_VERSION").split('.').collect();
        assert_eq!(PROTOCOL, version[..2].join("."));
    }

    #[test]
    fn subscribe_leaves_out_since_for_a_client_with_nothing() {
        let fresh = ClientMessage::Subscribe {
            topic: Topic::Scene,
            since: None,
            protocol: PROTOCOL.into(),
        };
        let json = json!({ "type": "subscribe", "topic": "scene", "protocol": "0.1" });
        assert_eq!(serde_json::to_value(&fresh).unwrap(), json);
        assert_eq!(
            serde_json::from_value::<ClientMessage>(json).unwrap(),
            fresh
        );
        let null =
            json!({ "type": "subscribe", "topic": "scene", "since": null, "protocol": "0.1" });
        assert_eq!(
            serde_json::from_value::<ClientMessage>(null).unwrap(),
            fresh
        );
    }

    #[test]
    fn resync_is_its_type_alone() {
        let json = json!({ "type": "resync" });
        assert_eq!(serde_json::to_value(ServerMessage::Resync).unwrap(), json);
        assert_eq!(
            serde_json::from_value::<ServerMessage>(json).unwrap(),
            ServerMessage::Resync
        );
    }

    #[test]
    fn an_error_lists_what_is_supported_only_when_it_says() {
        let unsupported = ServerMessage::Error {
            code: error_code::UNSUPPORTED_PROTOCOL.into(),
            message: "this core speaks 0.1".into(),
            supported: Some(vec![PROTOCOL.into()]),
        };
        let text = serde_json::to_string(&unsupported).unwrap();
        assert_eq!(
            serde_json::from_str::<ServerMessage>(&text).unwrap(),
            unsupported
        );
        let invalid = ServerMessage::Error {
            code: error_code::INVALID_MESSAGE.into(),
            message: "a second subscribe".into(),
            supported: None,
        };
        let json = serde_json::to_value(&invalid).unwrap();
        assert!(json.get("supported").is_none());
    }

    #[test]
    fn a_snapshot_lists_its_jobs_only_when_it_says() {
        let json = json!({ "topic": "doc", "version": 50, "entities": [] });
        let without: Snapshot = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(without.jobs, None);
        assert_eq!(serde_json::to_value(&without).unwrap(), json);
        let null = json!({ "topic": "doc", "version": 50, "entities": [], "jobs": null });
        assert_eq!(serde_json::from_value::<Snapshot>(null).unwrap(), without);
        let running = json!({
            "topic": "doc", "version": 50, "entities": [],
            "jobs": [{ "id": 3, "status": "running" }],
        });
        let with: Snapshot = serde_json::from_value(running.clone()).unwrap();
        assert_eq!(with.jobs.as_ref().map(Vec::len), Some(1));
        assert_eq!(serde_json::to_value(&with).unwrap(), running);
    }

    #[test]
    fn an_unknown_type_or_topic_is_refused() {
        for refused in [
            json!({ "type": "unsubscribe" }),
            json!({ "type": "subscribe", "topic": "telemetry", "protocol": "0.1" }),
            json!({ "topic": "scene", "protocol": "0.1" }),
        ] {
            assert!(
                serde_json::from_value::<ClientMessage>(refused.clone()).is_err(),
                "{refused}"
            );
        }
    }
}
