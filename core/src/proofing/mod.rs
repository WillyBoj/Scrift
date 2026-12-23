//! Help for the spell checker, and checks across a whole document. Like
//! the grammar checker (`grammar`), all of it runs on this computer.
//!
//! - [`english`]: British and American spellings of the same word;
//! - [`terms`]: medical and statistical words, in English and Danish, that
//!   a computer's own dictionary often lacks;
//! - [`consistency`]: one thing written in two ways in the same document.

pub mod consistency;
pub mod english;
pub mod terms;
