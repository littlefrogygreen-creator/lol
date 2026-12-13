//! Platform-independent logic for the in-game helper:
//! - `text`: OCR text normalisation and fuzzy matching helpers
//! - `chat`: turning OCR'd chat lines into flash events
//! - `live`: parsing the Live Client Data API (port 2999)
//! - `tracker`: flash timers, alerts and snapshots for the UI

pub mod augments;
pub mod chat;
pub mod image;
pub mod live;
pub mod runes;
pub mod scout;
pub mod text;
pub mod tracker;
pub mod update;
