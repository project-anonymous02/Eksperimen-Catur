use super::attacks::{bishop_attacks, king_attacks, knight_attacks, pawn_attacks, queen_attacks, rook_attacks};
use super::bitboard::Bitboard;
use super::types::{Color, Move, Piece, Square};

const WK: u8 = 1;
const WQ: u8 = 2;
const BK: u8 = 4;
const BQ: u8 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Undo {
    captured: Option<(Color, Piece)>,
    captured_square: Option<Square>,
    castling: u8,
    en_passant: Option<Square>,
    halfmove: u16,
    fullmove: u32,
    hash: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Position {
    board: [Option<(Color, Piece)>; 64],
    side_to_move: Color,
    castling: u8,
    en_passant: Option<Square>,
    halfmove: u16,
    fullmove: u32,
    hash: u64,
}

impl Default for Position {
    fn default() -> Self { Self::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").expect("valid start position") }
}

impl Position {
    pub fn from_fen(fen: &str) -> Result<Self, String> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if fields.len() != 6 { return Err("FEN must contain six fields".into()); }
        let mut board = [None; 64];
        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != 8 { return Err("FEN board must contain eight ranks".into()); }
        for (row, rank_text) in ranks.iter().enumerate() {
            let mut file = 0u8;
            for ch in rank_text.chars() {
                if let Some(empty) = ch.to_digit(10) {
                    if empty == 0 || empty > 8 || file + empty as u8 > 8 { return Err("invalid FEN empty-square run".into()); }
                    file += empty as u8;
                } else {
                    let (color, piece) = match ch {
                        'P' => (Color::White, Piece::Pawn), 'N' => (Color::White, Piece::Knight),
                        'B' => (Color::White, Piece::Bishop), 'R' => (Color::White, Piece::Rook),
                        'Q' => (Color::White, Piece::Queen), 'K' => (Color::White, Piece::King),
                        'p' => (Color::Black, Piece::Pawn), 'n' => (Color::Black, Piece::Knight),
                        'b' => (Color::Black, Piece::Bishop), 'r' => (Color::Black, Piece::Rook),
                        'q' => (Color::Black, Piece::Queen), 'k' => (Color::Black, Piece::King),
                        _ => return Err(format!("invalid FEN piece: {ch}")),
                    };
                    if file >= 8 { return Err("too many squares in FEN rank".into()); }
                    let rank = 7 - row as u8;
                    board[(rank * 8 + file) as usize] = Some((color, piece));
                    file += 1;
                }
            }
            if file != 8 { return Err("FEN rank does not contain eight squares".into()); }
        }
        for color in [Color::White, Color::Black] {
            if board.iter().filter(|p| **p == Some((color, Piece::King))).count() != 1 {
                return Err("FEN must contain exactly one king per side".into());
            }
        }
        let side_to_move = match fields[1] { "w" => Color::White, "b" => Color::Black, _ => return Err("invalid FEN side to move".into()) };
        let mut castling = 0;
        if fields[2] != "-" {
            for ch in fields[2].chars() {
                let bit = match ch { 'K' => WK, 'Q' => WQ, 'k' => BK, 'q' => BQ, _ => return Err("invalid FEN castling rights".into()) };
                if castling & bit != 0 { return Err("duplicate FEN castling right".into()); }
                castling |= bit;
            }
        }
        let en_passant = if fields[3] == "-" { None } else {
            let sq = fields[3].parse::<Square>().map_err(str::to_owned)?;
            if !matches!((side_to_move, sq.rank()), (Color::White, 5) | (Color::Black, 2)) { return Err("invalid FEN en-passant rank".into()); }
            Some(sq)
        };
        let halfmove = fields[4].parse::<u16>().map_err(|_| "invalid FEN halfmove clock")?;
        let fullmove = fields[5].parse::<u32>().map_err(|_| "invalid FEN fullmove number")?;
        if fullmove == 0 { return Err("FEN fullmove number must be positive".into()); }
        let mut result = Self { board, side_to_move, castling, en_passant, halfmove, fullmove, hash: 0 };
        result.hash = result.recompute_hash();
        Ok(result)
    }

    #[inline] pub const fn side_to_move(&self) -> Color { self.side_to_move }
    #[inline] pub const fn hash(&self) -> u64 { self.hash }
    #[inline] pub const fn en_passant(&self) -> Option<Square> { self.en_passant }
    #[inline] pub fn piece_at(&self, square: Square) -> Option<(Color, Piece)> { self.board[square.index() as usize] }
    #[inline] pub fn occupied(&self) -> Bitboard { let mut b=0; for (i,p) in self.board.iter().enumerate() { if p.is_some() { b |= 1u64 << i; } } Bitboard(b) }
    pub fn king_square(&self, color: Color) -> Square { self.board.iter().enumerate().find_map(|(i,p)| if *p==Some((color,Piece::King)){Square::new(i as u8)}else{None}).expect("validated position has a king") }

    pub fn is_square_attacked(&self, target: Square, by: Color) -> bool {
        let occupied = self.occupied();
        for (i, item) in self.board.iter().enumerate() {
            let Some((color, piece)) = item else { continue };
            if *color != by { continue; }
            let from = Square::new(i as u8).unwrap();
            let attacks = match piece {
                Piece::Pawn => pawn_attacks(from, by), Piece::Knight => knight_attacks(from),
                Piece::Bishop => bishop_attacks(from, occupied), Piece::Rook => rook_attacks(from, occupied),
                Piece::Queen => queen_attacks(from, occupied), Piece::King => king_attacks(from),
            };
            if attacks.contains(target) { return true; }
        }
        false
    }

    pub fn in_check(&self, color: Color) -> bool { self.is_square_attacked(self.king_square(color), color.opposite()) }

    fn push_move(out: &mut Vec<Move>, from: Square, to: Square, promotion: Option<Piece>) {
        if let Some(mv) = Move::new(from, to, promotion) { out.push(mv); }
    }

    fn pseudo_moves(&self) -> Vec<Move> {
        let mut out = Vec::with_capacity(64);
        let occupied = self.occupied();
        let own = self.color_occupancy(self.side_to_move);
        let enemy = self.color_occupancy(self.side_to_move.opposite());
        for (i, item) in self.board.iter().enumerate() {
            let Some((color, piece)) = item else { continue };
            if *color != self.side_to_move { continue; }
            let from = Square::new(i as u8).unwrap();
            match piece {
                Piece::Pawn => {
                    let dir: i8 = if *color == Color::White { 1 } else { -1 };
                    let start_rank = if *color == Color::White { 1 } else { 6 };
                    let promotion_rank = if *color == Color::White { 7 } else { 0 };
                    let f=from.file() as i8; let r=from.rank() as i8;
                    let one = Square::from_file_rank(f as u8, (r+dir) as u8);
                    if let Some(to)=one.filter(|sq| self.piece_at(*sq).is_none()) {
                        if to.rank()==promotion_rank { for p in [Piece::Queen,Piece::Rook,Piece::Bishop,Piece::Knight] { Self::push_move(&mut out,from,to,Some(p)); } }
                        else {
                            Self::push_move(&mut out,from,to,None);
                            if from.rank()==start_rank { let two=Square::from_file_rank(f as u8,(r+2*dir) as u8).unwrap(); if self.piece_at(two).is_none(){Self::push_move(&mut out,from,two,None);} }
                        }
                    }
                    for df in [-1,1] {
                        let nf=f+df; let nr=r+dir;
                        if !(0..8).contains(&nf)||!(0..8).contains(&nr){continue;}
                        let to=Square::from_file_rank(nf as u8,nr as u8).unwrap();
                        if enemy.contains(to) || self.en_passant==Some(to) {
                            if to.rank()==promotion_rank { for p in [Piece::Queen,Piece::Rook,Piece::Bishop,Piece::Knight] { Self::push_move(&mut out,from,to,Some(p)); } }
                            else { Self::push_move(&mut out,from,to,None); }
                        }
                    }
                }
                _ => {
                    let attacks = match piece {
                        Piece::Knight => knight_attacks(from), Piece::Bishop => bishop_attacks(from,occupied),
                        Piece::Rook => rook_attacks(from,occupied), Piece::Queen => queen_attacks(from,occupied),
                        Piece::King => king_attacks(from), Piece::Pawn => unreachable!(),
                    } - own;
                    for to in attacks.iter() { Self::push_move(&mut out,from,to,None); }
                    if *piece==Piece::King { self.add_castling_moves(from,&mut out); }
                }
            }
        }
        out
    }

    fn color_occupancy(&self,color:Color)->Bitboard { let mut b=0; for (i,p) in self.board.iter().enumerate(){if p.is_some_and(|(c,_)|c==color){b|=1u64<<i;}} Bitboard(b) }

    fn add_castling_moves(&self, from: Square, out: &mut Vec<Move>) {
        let (king_home, enemy, k_right, q_right, k_to, q_to) = match self.side_to_move {
            Color::White => ("e1",Color::Black,WK,WQ,"g1","c1"),
            Color::Black => ("e8",Color::White,BK,BQ,"g8","c8"),
        };
        if from.to_string()!=king_home || self.in_check(self.side_to_move) { return; }
        let (rook_k, rook_q, pass_k, pass_q, empty_q) = match self.side_to_move {
            Color::White => ("h1","a1","f1","d1",["b1","c1","d1"]),
            Color::Black => ("h8","a8","f8","d8",["b8","c8","d8"]),
        };
        let sq=|s:&str| s.parse::<Square>().unwrap();
        if self.castling&k_right!=0 && self.piece_at(sq(rook_k))==Some((self.side_to_move,Piece::Rook)) && self.piece_at(sq(pass_k)).is_none() && self.piece_at(sq(k_to)).is_none() && !self.is_square_attacked(sq(pass_k),enemy) && !self.is_square_attacked(sq(k_to),enemy) { Self::push_move(out,from,sq(k_to),None); }
        if self.castling&q_right!=0 && self.piece_at(sq(rook_q))==Some((self.side_to_move,Piece::Rook)) && empty_q.iter().all(|s|self.piece_at(sq(s)).is_none()) && !self.is_square_attacked(sq(pass_q),enemy) && !self.is_square_attacked(sq(q_to),enemy) { Self::push_move(out,from,sq(q_to),None); }
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        let mover=self.side_to_move;
        self.pseudo_moves().into_iter().filter(|mv| { let mut next=self.clone(); next.make_move(*mv).is_ok() && !next.in_check(mover) }).collect()
    }

    pub fn make_legal_move(&mut self, mv: Move) -> Result<Undo,String> {
        if !self.legal_moves().contains(&mv) { return Err("move is not legal in this position".into()); }
        self.make_move(mv)
    }

    pub fn make_move(&mut self, mv: Move) -> Result<Undo,String> {
        let from=mv.from().ok_or("null move is not a legal chess move")?;
        let to=mv.to().ok_or("invalid move destination")?;
        let (color,piece)=self.piece_at(from).ok_or("source square is empty")?;
        if color!=self.side_to_move { return Err("move source belongs to the opponent".into()); }
        if self.piece_at(to).is_some_and(|(c,_)|c==color) { return Err("cannot capture own piece".into()); }
        if piece==Piece::King && (from.file() as i8-to.file() as i8).abs()==2 {
            let rook_file=if to.file()==6 {7} else if to.file()==2 {0} else {return Err("invalid castling destination".into())};
            let rook_square=Square::from_file_rank(rook_file,from.rank()).unwrap();
            if self.piece_at(rook_square)!=Some((color,Piece::Rook)) { return Err("castling rook is missing".into()); }
        }
        let undo=Undo { captured: self.piece_at(to), captured_square: Some(to), castling:self.castling, en_passant:self.en_passant, halfmove:self.halfmove, fullmove:self.fullmove, hash:self.hash };
        self.board[from.index() as usize]=None;
        let mut captured=undo.captured;
        let mut captured_square=undo.captured_square;
        if piece==Piece::Pawn && self.en_passant==Some(to) && undo.captured.is_none() {
            let cap_rank=if color==Color::White {to.rank()-1} else {to.rank()+1};
            let cap=Square::from_file_rank(to.file(),cap_rank).unwrap();
            captured=self.piece_at(cap); captured_square=Some(cap); self.board[cap.index() as usize]=None;
        }
        let placed=mv.promotion().unwrap_or(piece);
        self.board[to.index() as usize]=Some((color,placed));
        if piece==Piece::King && (from.file() as i8-to.file() as i8).abs()==2 {
            let (rook_from,rook_to)=if to.file()==6 {(Square::from_file_rank(7,from.rank()).unwrap(),Square::from_file_rank(5,from.rank()).unwrap())}else{(Square::from_file_rank(0,from.rank()).unwrap(),Square::from_file_rank(3,from.rank()).unwrap())};
            let rook=self.piece_at(rook_from).ok_or("castling rook is missing")?;
            self.board[rook_from.index() as usize]=None; self.board[rook_to.index() as usize]=Some(rook);
        }
        let mut rights=self.castling;
        if piece==Piece::King { rights &= if color==Color::White { !(WK|WQ) } else { !(BK|BQ) }; }
        for (sq,mask) in [("a1",WQ),("h1",WK),("a8",BQ),("h8",BK)] { if from==sq.parse().unwrap() || to==sq.parse().unwrap() { rights &= !mask; } }
        self.castling=rights;
        self.en_passant=None;
        if piece==Piece::Pawn && (from.rank() as i8-to.rank() as i8).abs()==2 { self.en_passant=Square::from_file_rank(from.file(),((from.rank()+to.rank())/2) as u8); }
        self.halfmove=if piece==Piece::Pawn || captured.is_some(){0}else{self.halfmove.saturating_add(1)};
        if color==Color::Black { self.fullmove=self.fullmove.saturating_add(1); }
        self.side_to_move=color.opposite();
        self.hash=self.recompute_hash();
        Ok(Undo { captured, captured_square, ..undo })
    }

    pub fn unmake_move(&mut self, mv: Move, undo: Undo) -> Result<(),String> {
        let from=mv.from().ok_or("null move cannot be unmade")?; let to=mv.to().ok_or("invalid move")?;
        let color=self.side_to_move.opposite();
        let mut moving=self.piece_at(to).ok_or("destination square is empty")?;
        if moving.0!=color { return Err("destination piece has wrong color".into()); }
        if mv.promotion().is_some(){moving.1=Piece::Pawn;}
        self.board[to.index() as usize]=None;
        self.board[from.index() as usize]=Some(moving);
        if moving.1==Piece::King && (from.file() as i8-to.file() as i8).abs()==2 {
            let (rook_from,rook_to)=if to.file()==6 {(Square::from_file_rank(7,from.rank()).unwrap(),Square::from_file_rank(5,from.rank()).unwrap())}else{(Square::from_file_rank(0,from.rank()).unwrap(),Square::from_file_rank(3,from.rank()).unwrap())};
            let rook=self.piece_at(rook_to).ok_or("castling rook cannot be restored")?; self.board[rook_to.index() as usize]=None; self.board[rook_from.index() as usize]=Some(rook);
        }
        if let (Some((c,p)),Some(sq))=(undo.captured,undo.captured_square){self.board[sq.index() as usize]=Some((c,p));}
        self.side_to_move=color; self.castling=undo.castling; self.en_passant=undo.en_passant; self.halfmove=undo.halfmove; self.fullmove=undo.fullmove; self.hash=undo.hash;
        Ok(())
    }

    pub fn to_fen(&self)->String {
        let mut placement=String::new();
        for rank in (0..8).rev(){let mut empty=0;for file in 0..8{match self.board[(rank*8+file) as usize]{None=>empty+=1,Some((color,piece))=>{if empty>0{placement.push(char::from(b'0'+empty));empty=0;}let c=match piece{Piece::Pawn=>'p',Piece::Knight=>'n',Piece::Bishop=>'b',Piece::Rook=>'r',Piece::Queen=>'q',Piece::King=>'k'};placement.push(if color==Color::White{c.to_ascii_uppercase()}else{c});}}}if empty>0{placement.push(char::from(b'0'+empty));}if rank>0{placement.push('/');}}
        let rights=if self.castling==0{"-".to_string()}else{[(WK,'K'),(WQ,'Q'),(BK,'k'),(BQ,'q')].iter().filter_map(|(b,c)|if self.castling&b!=0{Some(*c)}else{None}).collect()};
        format!("{} {} {} {} {} {}",placement,if self.side_to_move==Color::White{"w"}else{"b"},rights,self.en_passant.map_or("-".to_string(),|s|s.to_string()),self.halfmove,self.fullmove)
    }

    fn recompute_hash(&self)->u64 {
        let mut h=0x9e3779b97f4a7c15u64;
        for (i,item) in self.board.iter().enumerate(){if let Some((c,p))=item{h^=mix64((i as u64)*12+(c.index() as u64)*6+(*p as u64)+1);}}
        h^=mix64(100+self.castling as u64); if let Some(ep)=self.en_passant{h^=mix64(200+ep.file() as u64);} if self.side_to_move==Color::Black{h^=mix64(300);} h
    }
}

#[inline] fn mix64(mut z:u64)->u64{z=z.wrapping_add(0x9e3779b97f4a7c15);z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);z^(z>>31)}

pub fn perft(position:&Position,depth:u8)->u64{if depth==0{return 1;}let moves=position.legal_moves();if depth==1{return moves.len() as u64;}let mut nodes=0;for mv in moves{let mut child=position.clone();child.make_move(mv).expect("generated move is applicable");nodes+=perft(&child,depth-1);}nodes}

#[cfg(test)] mod tests{
 use super::*;
 #[test] fn start_position_perft_depth_three(){let p=Position::default();assert_eq!(perft(&p,1),20);assert_eq!(perft(&p,2),400);assert_eq!(perft(&p,3),8902);}
 #[test] fn complex_castling_position_matches_independent_perft_reference(){let p=Position::from_fen("r3k2r/p1ppqpb1/bn2pnp1/2pP4/1p2P3/2N2N2/PPQBBPPP/R3K2R w KQkq - 0 1").unwrap();assert_eq!(perft(&p,1),45);assert_eq!(perft(&p,2),1947);assert_eq!(perft(&p,3),85877);}
 #[test] fn public_legal_move_api_rejects_illegal_geometry_without_mutating(){let mut p=Position::default();let before=p.clone();assert!(p.make_legal_move(Move::from_uci("e2e5").unwrap()).is_err());assert_eq!(p,before);}
 #[test] fn fen_round_trip_and_hash_are_stable(){let fen="rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";let p=Position::from_fen(fen).unwrap();assert_eq!(p.to_fen(),fen);assert_eq!(p.hash(),Position::default().hash());}
 #[test] fn make_unmake_restores_every_position_field(){let mut p=Position::default();let before=p.clone();let mv=Move::from_uci("e2e4").unwrap();let undo=p.make_move(mv).unwrap();assert_eq!(p.to_fen(),"rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");p.unmake_move(mv,undo).unwrap();assert_eq!(p,before);}
 #[test] fn castling_rights_and_rook_move_are_applied_and_undone(){let mut p=Position::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();let before=p.clone();let mv=Move::from_uci("e1g1").unwrap();assert!(p.legal_moves().contains(&mv));let undo=p.make_move(mv).unwrap();assert_eq!(p.piece_at("f1".parse().unwrap()),Some((Color::White,Piece::Rook)));p.unmake_move(mv,undo).unwrap();assert_eq!(p,before);}
 #[test] fn en_passant_capture_and_undo(){let mut p=Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1").unwrap();let before=p.clone();let mv=Move::from_uci("e5d6").unwrap();assert!(p.legal_moves().contains(&mv));let undo=p.make_move(mv).unwrap();assert_eq!(p.piece_at("d5".parse().unwrap()),None);p.unmake_move(mv,undo).unwrap();assert_eq!(p,before);}
 #[test] fn promotions_generate_all_four_choices(){let p=Position::from_fen("4k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();let moves=p.legal_moves();for s in ["a7a8q","a7a8r","a7a8b","a7a8n"]{assert!(moves.contains(&Move::from_uci(s).unwrap()),"missing {s}");}}
 #[test] fn rejects_invalid_fen_and_wrong_side_moves(){assert!(Position::from_fen("8/8/8/8/8/8/8/4K3 w - - 0 1").is_err());let mut p=Position::default();assert!(p.make_move(Move::from_uci("e7e5").unwrap()).is_err());}
}
