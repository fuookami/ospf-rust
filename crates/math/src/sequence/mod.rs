//! 序列工具 / Sequence utilities

pub mod channel_projection;
pub mod collection_host;

pub use channel_projection::{ChannelProjection, ProjectedValue, SequenceError, SequenceResult};
pub use collection_host::{ProductRuntime, left_product};
