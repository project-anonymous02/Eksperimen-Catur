use std::fs;
use std::path::Path;

pub const STOCKFISH_19_NNUE_VERSION: u32 = 0x6A44_8AFA;
pub const STOCKFISH_19_LITE_NETWORK_HASH: u32 = 0x0C10_35AE;
pub const STOCKFISH_19_LITE_TRANSFORMER_HASH: u32 = 0x6F23_44B8;
const HEADER_SIZE: usize = 12;
const MAX_DESCRIPTION_SIZE: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NnueHeader {
    pub version: u32,
    pub network_hash: u32,
    pub transformer_hash: u32,
    pub description: String,
    pub parameter_offset: usize,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NnueHeaderError {
    Truncated,
    UnsupportedVersion(u32),
    WrongNetwork(u32),
    InvalidDescriptionLength(usize),
    TruncatedDescription,
    InvalidDescriptionEncoding,
    MissingTransformerHeader,
    WrongTransformer(u32),
    EmptyParameters,
}

impl std::fmt::Display for NnueHeaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => write!(f, "NNUE file is shorter than its 12-byte header"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported NNUE format version: {v:#010x}"),
            Self::WrongNetwork(h) => write!(f, "NNUE network hash mismatch: {h:#010x}"),
            Self::InvalidDescriptionLength(n) => write!(f, "invalid NNUE description length: {n}"),
            Self::TruncatedDescription => write!(f, "NNUE description extends past end of file"),
            Self::InvalidDescriptionEncoding => write!(f, "NNUE description is not valid UTF-8"),
            Self::MissingTransformerHeader => write!(f, "NNUE feature-transformer header is missing"),
            Self::WrongTransformer(h) => write!(f, "NNUE transformer hash mismatch: {h:#010x}"),
            Self::EmptyParameters => write!(f, "NNUE parameter payload is empty"),
        }
    }
}

impl std::error::Error for NnueHeaderError {}

#[inline]
fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let chunk: [u8; 4] = bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_le_bytes(chunk))
}

/// Validates the Stockfish 19 Lite NNUE container and its two top-level hashes.
/// This does not yet decode feature-transformer weights or run NNUE inference.
pub fn parse_stockfish_19_lite_header(bytes: &[u8]) -> Result<NnueHeader, NnueHeaderError> {
    if bytes.len() < HEADER_SIZE { return Err(NnueHeaderError::Truncated); }
    let version = read_u32_le(bytes, 0).ok_or(NnueHeaderError::Truncated)?;
    let network_hash = read_u32_le(bytes, 4).ok_or(NnueHeaderError::Truncated)?;
    let description_len = read_u32_le(bytes, 8).ok_or(NnueHeaderError::Truncated)? as usize;
    if version != STOCKFISH_19_NNUE_VERSION { return Err(NnueHeaderError::UnsupportedVersion(version)); }
    if network_hash != STOCKFISH_19_LITE_NETWORK_HASH { return Err(NnueHeaderError::WrongNetwork(network_hash)); }
    if description_len > MAX_DESCRIPTION_SIZE { return Err(NnueHeaderError::InvalidDescriptionLength(description_len)); }
    let transformer_offset = HEADER_SIZE.checked_add(description_len).ok_or(NnueHeaderError::InvalidDescriptionLength(description_len))?;
    let transformer_end = transformer_offset.checked_add(4).ok_or(NnueHeaderError::MissingTransformerHeader)?;
    if bytes.len() < transformer_end { return Err(NnueHeaderError::TruncatedDescription); }
    let description = std::str::from_utf8(&bytes[HEADER_SIZE..transformer_offset]).map_err(|_| NnueHeaderError::InvalidDescriptionEncoding)?.to_owned();
    let transformer_hash = read_u32_le(bytes, transformer_offset).ok_or(NnueHeaderError::MissingTransformerHeader)?;
    if transformer_hash != STOCKFISH_19_LITE_TRANSFORMER_HASH { return Err(NnueHeaderError::WrongTransformer(transformer_hash)); }
    let parameter_offset = transformer_end;
    if bytes.len() <= parameter_offset { return Err(NnueHeaderError::EmptyParameters); }
    Ok(NnueHeader { version, network_hash, transformer_hash, description, parameter_offset })
}

pub fn validate_stockfish_19_lite_file(path: impl AsRef<Path>) -> Result<NnueHeader, Box<dyn std::error::Error>> {
    let bytes = fs::read(path)?;
    Ok(parse_stockfish_19_lite_header(&bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LITE_NET: &[u8] = include_bytes!("../../networks/nn-61e7af4bb97d.nnue");

    #[test]
    fn pinned_lite_network_has_expected_header_and_transformer() {
        let header = parse_stockfish_19_lite_header(LITE_NET).unwrap();
        assert_eq!(header.version, STOCKFISH_19_NNUE_VERSION);
        assert_eq!(header.network_hash, STOCKFISH_19_LITE_NETWORK_HASH);
        assert_eq!(header.transformer_hash, STOCKFISH_19_LITE_TRANSFORMER_HASH);
        assert_eq!(header.description, "Network trained with the https://github.com/official-stockfish/nnue-pytorch trainer.");
        assert_eq!(header.parameter_offset, 100);
        assert_eq!(LITE_NET.len(), 1_166_381);
    }

    #[test]
    fn rejects_other_stockfish_networks_and_bad_headers() {
        let mut bytes = LITE_NET.to_vec();
        bytes[4] ^= 1;
        assert!(matches!(parse_stockfish_19_lite_header(&bytes), Err(NnueHeaderError::WrongNetwork(_))));
        assert!(matches!(parse_stockfish_19_lite_header(&LITE_NET[..8]), Err(NnueHeaderError::Truncated)));
        let mut wrong_transformer = LITE_NET.to_vec();
        wrong_transformer[96] ^= 1;
        assert!(matches!(parse_stockfish_19_lite_header(&wrong_transformer), Err(NnueHeaderError::WrongTransformer(_))));
    }
}
