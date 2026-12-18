use stockfish_19_lite_rust::stockfish::{
    bitboard::Bitboard,
    types::{Color, Move, Piece, Square},
};

#[test]
fn square_round_trips_all_64_squares() {
    for index in 0..64 {
        let square = Square::new(index).unwrap();
        assert_eq!(square.to_string().parse::<Square>().unwrap(), square);
    }
}

#[test]
fn square_rejects_invalid_coordinates() {
    assert!("i4".parse::<Square>().is_err());
    assert!("a9".parse::<Square>().is_err());
    assert!("a10".parse::<Square>().is_err());
}

#[test]
fn compact_move_encoding_round_trips_normal_and_promotion_moves() {
    let normal = Move::from_uci("e2e4").unwrap();
    assert_eq!(normal.to_uci().as_deref(), Some("e2e4"));

    let promotion = Move::from_uci("a7a8q").unwrap();
    assert_eq!(promotion.to_uci().as_deref(), Some("a7a8q"));
    assert_eq!(promotion.promotion(), Some(Piece::Queen));
}

#[test]
fn color_and_piece_primitives_are_stable() {
    assert_eq!(Color::White.opposite(), Color::Black);
    assert_eq!(Color::Black.index(), 1);
    assert_eq!(Piece::Knight.material_value(), 320);
}

#[test]
fn bitboard_count_and_complement_are_consistent() {
    let a1 = Bitboard::from_square("a1".parse().unwrap());
    assert_eq!(a1.count(), 1);
    assert_eq!((!a1).count(), 63);
}
