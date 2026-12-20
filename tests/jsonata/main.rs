// Adapted scenarios from jsonata-js/jsonata 8be5a9b. See docs/maintenance/test-sources.md.
use helixexpr::{
    Value::{self, *},
    parse,
};
use support::check;

#[path = "../support/discovery.rs"]
mod discovery;
#[path = "../support/mod.rs"]
mod support;

mod associations;
mod functions;
mod pipelines;
