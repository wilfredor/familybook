use gpui::{IntoElement, div, prelude::*, px};

use crate::gui::{
    GpuiRoot, i18n,
    messages::{ExplorerMsg, FactsMsg},
};

mod facts;
mod relationships;
mod layout;

use facts::*;
use relationships::*;
use layout::*;
