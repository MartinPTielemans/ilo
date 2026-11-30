use std::path::PathBuf;

use super::found::Found;
use super::read::ReadError;
use super::sources::Source;

pub fn files(_source: &Source) -> Vec<PathBuf> {
    Vec::new()
}

pub fn read(_source: &Source) -> Result<Option<Found>, ReadError> {
    Ok(None)
}
