// Adapted scenarios from jsonata-js/jsonata 8be5a9b. See docs/maintenance/test-sources.md.
use helixexpr::{
    Value::{self, *},
    parse,
};

#[path = "support/discovery.rs"]
mod discovery;

#[path = "jsonata/associations.rs"]
mod associations;
#[path = "jsonata/functions.rs"]
mod functions;
#[path = "jsonata/pipelines.rs"]
mod pipelines;
mod support;
use support::check;
