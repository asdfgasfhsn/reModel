//! Steering wheel force feedback (issue #25): so far the limits, `indy500`'s
//! mapping and what would be written to a wheel. No device yet.

// (Nothing calls it until there is a backend.)
#![allow(dead_code)]

mod backend;
mod device;
mod engine;
mod mapping;
mod push_test;
mod sender;
#[cfg(test)]
mod sim;
#[cfg(test)]
mod tests;
