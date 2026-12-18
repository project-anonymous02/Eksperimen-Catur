use std::fmt;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum Color {
    White = 0,
    Black = 1,
}

impl Color {
    #[inline]
    pub const fn opposite(self) -> Self {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum Piece {
    Pawn = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
    King = 5,
}

impl Piece {
    #[inline]
    pub const fn material_value(self) -> i32 {
        match self {
            Self::Pawn => 100,
            Self::Knight => 320,
            Self::Bishop => 330,
            Self::Rook => 500,
            Self::Queen => 900,
            Self::King => 20_000,
        }
    }

    pub const fn promotion_code(self) -> Option<u16> {
        match self {
            Self::Knight => Some(1),
            Self::Bishop => Some(2),
            Self::Rook => Some(3),
            Self::Queen => Some(4),
            _ => None,
        }
    }

    pub const fn from_promotion_code(code: u16) -> Option<Self> {
        match code {
            1 => Some(Self::Knight),
            2 => Some(Self::Bishop),
            3 => Some(Self::Rook),
            4 => Some(Self::Queen),
            _ => None,
        }
    }

    pub const fn uci_promotion(self) -> Option<char> {
        match self {
            Self::Knight => Some('n'),
            Self::Bishop => Some('b'),
            Self::Rook => Some('r'),
            Self::Queen => Some('q'),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct Square(u8);

impl Square {
    pub const A1: Self = Self(0);
    pub const H8: Self = Self(63);

    #[inline]
    pub const fn new(index: u8) -> Option<Self> {
        if index < 64 { Some(Self(index)) } else { None }
    }

    #[inline]
    pub const fn from_file_rank(file: u8, rank: u8) -> Option<Self> {
        if file < 8 && rank < 8 { Some(Self(rank * 8 + file)) } else { None }
    }

    #[inline]
    pub const fn index(self) -> u8 { self.0 }

    #[inline]
    pub const fn file(self) -> u8 { self.0 & 7 }

    #[inline]
    pub const fn rank(self) -> u8 { self.0 >> 3 }

    #[inline]
    pub const fn bit(self) -> u64 { 1u64 << self.0 }
}

impl FromStr for Square {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let bytes = value.as_bytes();
        if bytes.len() != 2 || !(b'a'..=b'h').contains(&bytes[0]) || !(b'1'..=b'8').contains(&bytes[1]) {
            return Err("square must be in algebraic form a1-h8");
        }
        Ok(Self((bytes[1] - b'1') * 8 + bytes[0] - b'a'))
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let file = (b'a' + self.file()) as char;
        let rank = (b'1' + self.rank()) as char;
        write!(f, "{file}{rank}")
    }
}

/// Compact 16-bit move encoding: from[0..5], to[6..11], promotion[12..14].
/// This follows the compact layout used by Stockfish's Move representation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[repr(transparent)]
pub struct Move(u16);

impl Move {
    pub const NONE: Self = Self(0);

    #[inline]
    pub const fn new(from: Square, to: Square, promotion: Option<Piece>) -> Option<Self> {
        if from.index() == to.index() { return None; }
        let promotion_bits = match promotion {
            None => 0,
            Some(piece) => match piece.promotion_code() {
                Some(code) => code,
                None => return None,
            },
        };
        Some(Self(from.index() as u16 | ((to.index() as u16) << 6) | (promotion_bits << 12)))
    }

    #[inline]
    pub const fn from(self) -> Option<Square> {
        if self.0 == 0 { None } else { Square::new((self.0 & 0x3f) as u8) }
    }

    #[inline]
    pub const fn to(self) -> Option<Square> {
        if self.0 == 0 { None } else { Square::new(((self.0 >> 6) & 0x3f) as u8) }
    }

    #[inline]
    pub const fn promotion(self) -> Option<Piece> {
        Piece::from_promotion_code((self.0 >> 12) & 7)
    }

    #[inline]
    pub const fn raw(self) -> u16 { self.0 }

    pub fn from_uci(value: &str) -> Result<Self, &'static str> {
        if value.len() != 4 && value.len() != 5 {
            return Err("UCI move must contain four or five characters");
        }
        let bytes = value.as_bytes();
        if !bytes[..4].iter().all(u8::is_ascii) { return Err("UCI move must be ASCII"); }
        let from = Square::from_file_rank(bytes[0].wrapping_sub(b'a'), bytes[1].wrapping_sub(b'1'))
            .ok_or("invalid UCI source square")?;
        let to = Square::from_file_rank(bytes[2].wrapping_sub(b'a'), bytes[3].wrapping_sub(b'1'))
            .ok_or("invalid UCI destination square")?;
        let promotion = if value.len() == 5 {
            Some(match bytes[4].to_ascii_lowercase() {
                b'n' => Piece::Knight,
                b'b' => Piece::Bishop,
                b'r' => Piece::Rook,
                b'q' => Piece::Queen,
                _ => return Err("invalid UCI promotion piece"),
            })
        } else {
            None
        };
        Self::new(from, to, promotion).ok_or("invalid move encoding")
    }

    pub fn to_uci(self) -> Option<String> {
        let from = self.from()?;
        let to = self.to()?;
        let mut result = format!("{from}{to}");
        if let Some(piece) = self.promotion() {
            result.push(piece.uci_promotion()?);
        }
        Some(result)
    }
}
