#![allow(clippy::missing_errors_doc)]
#![cfg_attr(not(test), deny(clippy::expect_used, clippy::unwrap_used))]

pub mod application;
pub mod db;
pub mod dna;
pub mod domain;
pub mod fbook;
pub mod gedcom;
pub mod sync;
pub mod use_cases;
