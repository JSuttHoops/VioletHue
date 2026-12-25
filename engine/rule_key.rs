// Shared by the offline compiler and the request matcher. Reverse the bytes
// so each DNS suffix costs one lookup, without allocating a list of suffixes.
pub const START: u64 = 0xcbf29ce484222325;
pub fn extend(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte.to_ascii_lowercase())).wrapping_mul(0x100000001b3)
}
pub const ADS: u64 = 1;
pub const TRACKERS: u64 = 2;
pub const DOCUMENT: u64 = 4;
pub const FLAGS: u64 = ADS | TRACKERS | DOCUMENT;
