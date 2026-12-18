use super::types::Square;

/// A 64-bit board mask with A1 mapped to the least-significant bit.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[repr(transparent)]
pub struct Bitboard(pub u64);

impl Bitboard {
    pub const EMPTY: Self = Self(0);
    pub const FULL: Self = Self(u64::MAX);

    #[inline]
    pub const fn from_square(square: Square) -> Self {
        Self(square.bit())
    }

    #[inline]
    pub const fn contains(self, square: Square) -> bool {
        (self.0 & square.bit()) != 0
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    #[inline]
    pub fn pop_lsb(&mut self) -> Option<Square> {
        if self.0 == 0 {
            return None;
        }
        let index = self.0.trailing_zeros() as u8;
        self.0 &= self.0 - 1;
        Square::new(index)
    }

    #[inline]
    pub const fn north(self) -> Self { Self(self.0 << 8) }

    #[inline]
    pub const fn south(self) -> Self { Self(self.0 >> 8) }

    #[inline]
    pub const fn east(self) -> Self { Self((self.0 & 0x7f7f_7f7f_7f7f_7f7f) << 1) }

    #[inline]
    pub const fn west(self) -> Self { Self((self.0 & 0xfefe_fefe_fefe_fefe) >> 1) }

    pub fn iter(self) -> BitboardIter { BitboardIter(self) }
}

pub struct BitboardIter(Bitboard);

impl Iterator for BitboardIter {
    type Item = Square;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.pop_lsb()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let count = self.0.count() as usize;
        (count, Some(count))
    }
}

impl ExactSizeIterator for BitboardIter {}

impl std::ops::BitAnd for Bitboard {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output { Self(self.0 & rhs.0) }
}

impl std::ops::BitOr for Bitboard {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output { Self(self.0 | rhs.0) }
}

impl std::ops::BitXor for Bitboard {
    type Output = Self;
    #[inline]
    fn bitxor(self, rhs: Self) -> Self::Output { Self(self.0 ^ rhs.0) }
}

impl std::ops::Not for Bitboard {
    type Output = Self;
    #[inline]
    fn not(self) -> Self::Output { Self(!self.0) }
}

impl std::ops::Sub for Bitboard {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self::Output { Self(self.0 & !rhs.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stockfish::types::Square;

    #[test]
    fn bitboard_pop_lsb_is_ascending_square_order() {
        let mut board = Bitboard::from_square("a1".parse().unwrap())
            | Bitboard::from_square("d4".parse().unwrap())
            | Bitboard::from_square("h8".parse().unwrap());
        assert_eq!(board.count(), 3);
        assert_eq!(board.pop_lsb().unwrap().to_string(), "a1");
        assert_eq!(board.pop_lsb().unwrap().to_string(), "d4");
        assert_eq!(board.pop_lsb().unwrap().to_string(), "h8");
        assert_eq!(board.pop_lsb(), None);
    }

    #[test]
    fn directional_shifts_do_not_wrap_files() {
        let a1 = Bitboard::from_square(Square::A1);
        assert!(a1.north().contains("a2".parse().unwrap()));
        assert!(a1.east().contains("b1".parse().unwrap()));
        assert!(a1.west().is_empty());
        assert!(a1.south().is_empty());
        let h1 = Bitboard::from_square("h1".parse().unwrap());
        assert!(h1.east().is_empty());
    }
}
