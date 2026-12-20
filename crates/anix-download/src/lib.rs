//! Загрузка серий и сборка их в MP4.
//!
//! Собирает скачанное в MP4 своими силами: `ffmpeg` не тащим (ADR-006).

pub mod estimate;
pub mod fetch;
pub mod hls;
pub mod queue;
pub mod remux;
