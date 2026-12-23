//! Messages exchanged over the `/ws` WebSocket.
//!
//! Frames are MessagePack maps with named fields. Every message carries a
//! `type` tag. TypeScript definitions are generated from these types; run
//! `make types` after changing anything here.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::screen::{Row, Screen};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ClientMessage {
    /// Start (or replace) the client's screen.
    Subscribe {
        screen: Screen,
    },
    Unsubscribe,
    Ping,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ServerMessage {
    /// Full result for the current screen. Replaces whatever the client had.
    Snapshot {
        #[ts(type = "number")]
        seq: u64,
        total: u32,
        rows: Vec<Row>,
    },
    /// Changes since the previous message.
    Delta {
        #[ts(type = "number")]
        seq: u64,
        total: u32,
        /// Row ids in display order. Only sent when the order changed.
        order: Option<Vec<String>>,
        /// New or changed rows.
        upserts: Vec<Row>,
        /// Ids of rows that no longer match.
        removed: Vec<String>,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
    Pong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorCode {
    BadMessage,
    InvalidScreen,
    RateLimited,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::{Field, Sort, SortDir};

    #[test]
    fn msgpack_round_trip() {
        let msg = ClientMessage::Subscribe {
            screen: Screen {
                conditions: vec![],
                quotes: vec!["USDT".into()],
                sort: Sort { field: Field::Change24hPct, dir: SortDir::Desc },
                limit: 50,
            },
        };
        let bytes = rmp_serde::to_vec_named(&msg).unwrap_or_default();
        let back: ClientMessage = rmp_serde::from_slice(&bytes).unwrap_or(ClientMessage::Ping);
        assert_eq!(back, msg);
    }

    #[test]
    fn json_uses_type_tag() {
        let json = serde_json::to_string(&ServerMessage::Pong).unwrap_or_default();
        assert_eq!(json, r#"{"type":"pong"}"#);
    }
}
