use super::bitboard::Bitboard;
use super::types::{Color, Square};

#[inline]
fn add_square(board: &mut Bitboard, file: i8, rank: i8) {
    if (0..8).contains(&file) && (0..8).contains(&rank) {
        let index = (rank as u8) * 8 + file as u8;
        board.0 |= 1u64 << index;
    }
}

pub fn knight_attacks(square: Square) -> Bitboard {
    let mut attacks = Bitboard::EMPTY;
    let (file, rank) = (square.file() as i8, square.rank() as i8);
    for (df, dr) in [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)] {
        add_square(&mut attacks, file + df, rank + dr);
    }
    attacks
}

pub fn king_attacks(square: Square) -> Bitboard {
    let mut attacks = Bitboard::EMPTY;
    let (file, rank) = (square.file() as i8, square.rank() as i8);
    for df in -1..=1 {
        for dr in -1..=1 {
            if df != 0 || dr != 0 {
                add_square(&mut attacks, file + df, rank + dr);
            }
        }
    }
    attacks
}

pub fn pawn_attacks(square: Square, color: Color) -> Bitboard {
    let mut attacks = Bitboard::EMPTY;
    let (file, rank) = (square.file() as i8, square.rank() as i8);
    let rank_delta = if color == Color::White { 1 } else { -1 };
    add_square(&mut attacks, file - 1, rank + rank_delta);
    add_square(&mut attacks, file + 1, rank + rank_delta);
    attacks
}

fn sliding_attacks(square: Square, occupied: Bitboard, directions: &[(i8, i8)]) -> Bitboard {
    let mut attacks = Bitboard::EMPTY;
    let (file, rank) = (square.file() as i8, square.rank() as i8);
    for &(df, dr) in directions {
        let (mut next_file, mut next_rank) = (file + df, rank + dr);
        while (0..8).contains(&next_file) && (0..8).contains(&next_rank) {
            let index = (next_rank as u8) * 8 + next_file as u8;
            let bit = 1u64 << index;
            attacks.0 |= bit;
            if occupied.0 & bit != 0 {
                break;
            }
            next_file += df;
            next_rank += dr;
        }
    }
    attacks
}

#[inline]
pub fn rook_attacks(square: Square, occupied: Bitboard) -> Bitboard {
    sliding_attacks(square, occupied, &[(1, 0), (-1, 0), (0, 1), (0, -1)])
}

#[inline]
pub fn bishop_attacks(square: Square, occupied: Bitboard) -> Bitboard {
    sliding_attacks(square, occupied, &[(1, 1), (1, -1), (-1, 1), (-1, -1)])
}

#[inline]
pub fn queen_attacks(square: Square, occupied: Bitboard) -> Bitboard {
    rook_attacks(square, occupied) | bishop_attacks(square, occupied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaper_attacks_have_expected_center_and_corner_counts() {
        let d4 = "d4".parse().unwrap();
        let a1 = "a1".parse().unwrap();
        assert_eq!(knight_attacks(d4).count(), 8);
        assert_eq!(knight_attacks(a1).count(), 2);
        assert_eq!(king_attacks(d4).count(), 8);
        assert_eq!(king_attacks(a1).count(), 3);
    }

    #[test]
    fn pawn_attacks_follow_side_direction_and_file_edges() {
        let d4 = "d4".parse().unwrap();
        let white = pawn_attacks(d4, Color::White);
        let black = pawn_attacks(d4, Color::Black);
        assert_eq!(white.count(), 2);
        assert!(white.contains("c5".parse().unwrap()));
        assert!(white.contains("e5".parse().unwrap()));
        assert!(black.contains("c3".parse().unwrap()));
        assert!(black.contains("e3".parse().unwrap()));
        assert_eq!(pawn_attacks("a7".parse().unwrap(), Color::White).count(), 1);
        assert!(pawn_attacks("a7".parse().unwrap(), Color::White).contains("b8".parse().unwrap()));
        assert!(pawn_attacks("a8".parse().unwrap(), Color::White).is_empty());
    }

    #[test]
    fn empty_board_slider_attack_counts_are_correct() {
        let d4 = "d4".parse().unwrap();
        let empty = Bitboard::EMPTY;
        assert_eq!(rook_attacks(d4, empty).count(), 14);
        assert_eq!(bishop_attacks(d4, empty).count(), 13);
        assert_eq!(queen_attacks(d4, empty).count(), 27);
    }

    #[test]
    fn slider_includes_first_blocker_but_never_sees_through_it() {
        let d4 = "d4".parse().unwrap();
        let blocker = Bitboard::from_square("d6".parse().unwrap());
        let attacks = rook_attacks(d4, blocker);
        assert!(attacks.contains("d5".parse().unwrap()));
        assert!(attacks.contains("d6".parse().unwrap()));
        assert!(!attacks.contains("d7".parse().unwrap()));
    }
}
