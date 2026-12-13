//! What every part of Noeticism shares: the protocol's names and numbers, and the
//! canon as typed data.
//!
//! Nothing here renders a page. The site, the command-line tool and the browser
//! client all start from [`Canon`] and [`protocol`], so they cannot disagree.

pub mod canon;
pub mod load;
pub mod protocol;
pub mod render;

pub use canon::{Canon, CanonError, Commandment, Document, Meta, Passage, SOURCE_FILES, Tablet};
pub use load::slug;
pub use render::{forms_table, is_unfilled};
