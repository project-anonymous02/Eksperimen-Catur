use chess::{Board, BoardStatus, ChessMove, Color, MoveGen, Piece, Square};
use std::collections::HashMap;
use std::io::{self, BufRead};
use std::str::FromStr;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const INF: i32 = 32_000;
const MATE: i32 = 30_000;
const MAX_PLY: usize = 128;

#[derive(Clone, Copy)]
enum Bound { Exact, Lower, Upper }

#[derive(Clone, Copy)]
struct Entry {
    depth: i32,
    score: i32,
    bound: Bound,
    best: Option<ChessMove>,
}

struct Limits { max_depth: u8, deadline: Option<Instant> }

struct Searcher {
    tt: HashMap<u64, Entry>,
    max_entries: usize,
    killers: [[Option<ChessMove>; 2]; MAX_PLY],
    nodes: u64,
    deadline: Option<Instant>,
    stop: Arc<AtomicBool>,
    aborted: bool,
}

#[inline]
fn score_to_tt(score: i32, ply: usize) -> i32 {
    if score > MATE - MAX_PLY as i32 { score + ply as i32 }
    else if score < -MATE + MAX_PLY as i32 { score - ply as i32 }
    else { score }
}

#[inline]
fn score_from_tt(score: i32, ply: usize) -> i32 {
    if score > MATE - MAX_PLY as i32 { score - ply as i32 }
    else if score < -MATE + MAX_PLY as i32 { score + ply as i32 }
    else { score }
}

impl Searcher {
    fn new(hash_mb: usize, stop: Arc<AtomicBool>) -> Self {
        let max_entries = (hash_mb.saturating_mul(1024 * 1024) / 64).clamp(10_000, 2_000_000);
        Self {
            tt: HashMap::with_capacity(max_entries.min(250_000)),
            max_entries,
            killers: [[None; 2]; MAX_PLY],
            nodes: 0,
            deadline: None,
            stop,
            aborted: false,
        }
    }

    fn should_stop(&mut self) -> bool {
        self.nodes = self.nodes.saturating_add(1);
        if self.stop.load(Ordering::Relaxed)
            || self.deadline.is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.aborted = true;
        }
        self.aborted
    }

    fn evaluate(board: &Board) -> i32 {
        let values = [
            (Piece::Pawn, 100),
            (Piece::Knight, 320),
            (Piece::Bishop, 330),
            (Piece::Rook, 500),
            (Piece::Queen, 900),
        ];
        let mut white_score = 0;
        for (piece, value) in values {
            let pieces = board.pieces(piece);
            let white = (pieces & *board.color_combined(Color::White)).popcnt() as i32;
            let black = (pieces & *board.color_combined(Color::Black)).popcnt() as i32;
            white_score += (white - black) * value;
        }
        let white_bishops =
            (board.pieces(Piece::Bishop) & *board.color_combined(Color::White)).popcnt();
        let black_bishops =
            (board.pieces(Piece::Bishop) & *board.color_combined(Color::Black)).popcnt();
        if white_bishops >= 2 { white_score += 28; }
        if black_bishops >= 2 { white_score -= 28; }
        for square in [Square::D4, Square::E4, Square::D5, Square::E5] {
            match board.color_on(square) {
                Some(Color::White) => white_score += 8,
                Some(Color::Black) => white_score -= 8,
                None => {}
            }
        }
        if board.side_to_move() == Color::White { white_score + 10 } else { -white_score + 10 }
    }

    fn is_capture(board: &Board, mv: ChessMove) -> bool {
        board.piece_on(mv.get_dest()).is_some()
            || (board.piece_on(mv.get_source()) == Some(Piece::Pawn)
                && board.en_passant() == Some(mv.get_dest()))
    }

    fn piece_value(piece: Option<Piece>) -> i32 {
        match piece {
            Some(Piece::Pawn) => 100,
            Some(Piece::Knight) => 320,
            Some(Piece::Bishop) => 330,
            Some(Piece::Rook) => 500,
            Some(Piece::Queen) => 900,
            Some(Piece::King) => 20_000,
            None => 0,
        }
    }

    fn move_order_score(&self, board: &Board, mv: ChessMove, tt_move: Option<ChessMove>, ply: usize) -> i32 {
        if Some(mv) == tt_move { return 1_000_000; }
        if let Some(promotion) = mv.get_promotion() {
            return 800_000 + Self::piece_value(Some(promotion));
        }
        if Self::is_capture(board, mv) {
            let victim = board.piece_on(mv.get_dest()).or(Some(Piece::Pawn));
            return 500_000 + Self::piece_value(victim) * 10
                - Self::piece_value(board.piece_on(mv.get_source()));
        }
        if ply < MAX_PLY && self.killers[ply][0] == Some(mv) { return 400_000; }
        if ply < MAX_PLY && self.killers[ply][1] == Some(mv) { return 390_000; }
        0
    }

    fn ordered_moves(&self, board: &Board, tt_move: Option<ChessMove>, ply: usize, captures_only: bool) -> Vec<ChessMove> {
        let mut moves: Vec<ChessMove> = MoveGen::new_legal(board)
            .filter(|mv| !captures_only || Self::is_capture(board, *mv) || mv.get_promotion().is_some())
            .collect();
        moves.sort_unstable_by_key(|mv| -self.move_order_score(board, *mv, tt_move, ply));
        moves
    }

    fn quiescence(&mut self, board: &Board, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        match board.status() {
            BoardStatus::Checkmate => return -MATE + ply as i32,
            BoardStatus::Stalemate => return 0,
            BoardStatus::Ongoing => {}
        }
        if ply >= MAX_PLY - 1 { return Self::evaluate(board); }
        if self.should_stop() { return 0; }
        let in_check = board.checkers().popcnt() > 0;
        if !in_check {
            let stand_pat = Self::evaluate(board);
            if stand_pat >= beta { return beta; }
            alpha = alpha.max(stand_pat);
        }
        let moves = self.ordered_moves(board, None, ply, !in_check);
        if in_check && moves.is_empty() { return -MATE + ply as i32; }
        for mv in moves {
            let child = board.make_move_new(mv);
            let score = -self.quiescence(&child, -beta, -alpha, ply + 1);
            if self.aborted { return 0; }
            if score >= beta { return beta; }
            alpha = alpha.max(score);
        }
        alpha
    }

    fn negamax(&mut self, board: &Board, depth: i32, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        if self.should_stop() { return 0; }
        match board.status() {
            BoardStatus::Checkmate => return -MATE + ply as i32,
            BoardStatus::Stalemate => return 0,
            BoardStatus::Ongoing => {}
        }
        if depth <= 0 || ply >= MAX_PLY - 1 {
            return self.quiescence(board, alpha, beta, ply);
        }

        let key = board.get_hash();
        let original_alpha = alpha;
        let tt_entry = self.tt.get(&key).copied();
        let tt_move = tt_entry.and_then(|entry| entry.best);
        if let Some(entry) = tt_entry {
            if entry.depth >= depth {
                let tt_score = score_from_tt(entry.score, ply);
                match entry.bound {
                    Bound::Exact => return tt_score,
                    Bound::Lower if tt_score >= beta => return tt_score,
                    Bound::Upper if tt_score <= alpha => return tt_score,
                    _ => {}
                }
            }
        }

        let in_check = board.checkers().popcnt() > 0;
        let moves = self.ordered_moves(board, tt_move, ply, false);
        if moves.is_empty() { return if in_check { -MATE + ply as i32 } else { 0 }; }

        let mut best_score = -INF;
        let mut best_move = None;
        for (index, mv) in moves.iter().copied().enumerate() {
            let quiet = !Self::is_capture(board, mv) && mv.get_promotion().is_none();
            let child = board.make_move_new(mv);
            let mut score;
            if index == 0 {
                score = -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1);
            } else {
                let reduction = if depth >= 3 && index >= 4 && quiet && !in_check { 1 } else { 0 };
                score = -self.negamax(&child, depth - 1 - reduction, -alpha - 1, -alpha, ply + 1);
                if !self.aborted && score > alpha && reduction > 0 {
                    score = -self.negamax(&child, depth - 1, -alpha - 1, -alpha, ply + 1);
                }
                if !self.aborted && score > alpha && score < beta {
                    score = -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1);
                }
            }
            if self.aborted { return 0; }
            if score > best_score { best_score = score; best_move = Some(mv); }
            alpha = alpha.max(score);
            if alpha >= beta {
                if quiet && ply < MAX_PLY {
                    self.killers[ply][1] = self.killers[ply][0];
                    self.killers[ply][0] = Some(mv);
                }
                break;
            }
        }

        let bound = if best_score <= original_alpha { Bound::Upper }
            else if best_score >= beta { Bound::Lower } else { Bound::Exact };
        if self.tt.len() >= self.max_entries { self.tt.clear(); }
        self.tt.insert(key, Entry { depth, score: score_to_tt(best_score, ply), bound, best: best_move });
        best_score
    }

    fn find_best_move(&mut self, board: &Board, limits: Limits) -> Option<ChessMove> {
        self.deadline = limits.deadline;
        let mut best_move = MoveGen::new_legal(board).next();
        let mut previous_score = 0;
        let started = Instant::now();

        for depth in 1..=limits.max_depth {
            if self.stop.load(Ordering::Relaxed)
                || self.deadline.is_some_and(|deadline| Instant::now() >= deadline) { break; }
            self.aborted = false;
            let window = if depth >= 4 { 35 } else { INF };
            let mut alpha = if window == INF { -INF } else { previous_score - window };
            let mut beta = if window == INF { INF } else { previous_score + window };
            let score = loop {
                let value = self.negamax(board, depth as i32, alpha, beta, 0);
                if self.aborted { break None; }
                if value <= alpha && alpha > -INF { alpha = -INF; continue; }
                if value >= beta && beta < INF { beta = INF; continue; }
                break Some(value);
            };
            let Some(score) = score else { break; };
            previous_score = score;
            if let Some(entry) = self.tt.get(&board.get_hash()) {
                if let Some(mv) = entry.best { best_move = Some(mv); }
            }
            let elapsed_ms = started.elapsed().as_millis().max(1) as u64;
            let nps = self.nodes.saturating_mul(1000) / elapsed_ms;
            println!("info depth {} score cp {} nodes {} time {} nps {} pv {}",
                depth, score, self.nodes, elapsed_ms, nps,
                best_move.map_or_else(|| "0000".to_string(), |mv| mv.to_string()));
        }
        best_move
    }
}

fn parse_position(tokens: &[&str]) -> Result<Board, String> {
    let mut board = if tokens.first() == Some(&"startpos") {
        Board::default()
    } else if tokens.first() == Some(&"fen") && tokens.len() >= 7 {
        Board::from_str(&tokens[1..7].join(" ")).map_err(|_| "Invalid FEN".to_string())?
    } else {
        return Err("Expected 'startpos' or 'fen' with six fields".to_string());
    };
    if let Some(index) = tokens.iter().position(|token| *token == "moves") {
        for token in &tokens[index + 1..] {
            let mv = ChessMove::from_str(token).map_err(|_| format!("Invalid move: {token}"))?;
            if !MoveGen::new_legal(&board).any(|legal| legal == mv) {
                return Err(format!("Illegal move: {token}"));
            }
            board = board.make_move_new(mv);
        }
    }
    Ok(board)
}

fn parse_go(tokens: &[&str], side: Color, overhead_ms: u64) -> Limits {
    let mut values = HashMap::<&str, u64>::new();
    let mut infinite = false;
    let mut depth = None;
    let mut index = 0;
    while index < tokens.len() {
        match tokens[index] {
            "infinite" => infinite = true,
            "depth" if index + 1 < tokens.len() => {
                depth = tokens[index + 1].parse::<u8>().ok().map(|d| d.clamp(1, 64));
                index += 1;
            }
            key if index + 1 < tokens.len() => {
                if let Ok(value) = tokens[index + 1].parse::<u64>() {
                    values.insert(key, value);
                    index += 1;
                }
            }
            _ => {}
        }
        index += 1;
    }
    let max_depth = depth.unwrap_or(64);
    let deadline = if infinite || (depth.is_some() && !values.contains_key("movetime")) {
        None
    } else if let Some(ms) = values.get("movetime") {
        Some(Instant::now() + Duration::from_millis(ms.saturating_sub(overhead_ms).max(1)))
    } else {
        let (time_key, inc_key) = if side == Color::White { ("wtime", "winc") } else { ("btime", "binc") };
        values.get(time_key).map(|remaining| {
            let safe_time = remaining.saturating_sub(overhead_ms).max(1);
            let increment = values.get(inc_key).copied().unwrap_or(0);
            let allocation = (remaining / 25 + increment * 3 / 4).max(1).min(safe_time);
            Instant::now() + Duration::from_millis(allocation)
        })
    };
    Limits { max_depth, deadline }
}

fn stop_search(handle: &mut Option<JoinHandle<()>>, active_stop: &mut Option<Arc<AtomicBool>>) {
    if let Some(stop) = active_stop.take() { stop.store(true, Ordering::Relaxed); }
    if let Some(join) = handle.take() { let _ = join.join(); }
}

fn main() {
    let stdin = io::stdin();
    let mut board = Board::default();
    let mut hash_mb = 32usize;
    let mut move_overhead_ms = 30u64;
    let mut search_thread: Option<JoinHandle<()>> = None;
    let mut active_stop: Option<Arc<AtomicBool>> = None;

    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let mut parts = line.split_whitespace();
        let Some(command) = parts.next() else { continue };
        let args: Vec<&str> = parts.collect();
        match command {
            "uci" => {
                println!("id name Stockfish 19 Lite - Rust Version (WIP)");
                println!("id author project-anonymous02; independent Rust port project");
                println!("info string Development port; full Stockfish 19 Lite feature parity is not yet implemented.");
                println!("option name Hash type spin default 32 min 1 max 2048");
                println!("option name Move Overhead type spin default 30 min 0 max 5000");
                println!("option name Threads type spin default 1 min 1 max 1");
                println!("uciok");
            }
            "isready" => println!("readyok"),
            "setoption" => {
                let joined = args.join(" ");
                if let Some((name, value)) = joined.split_once(" value ") {
                    let value = value.parse::<usize>().unwrap_or(0);
                    if name == "name Hash" { hash_mb = value.clamp(1, 2048); }
                    else if name == "name Move Overhead" { move_overhead_ms = value.min(5000) as u64; }
                }
            }
            "ucinewgame" => stop_search(&mut search_thread, &mut active_stop),
            "position" => {
                stop_search(&mut search_thread, &mut active_stop);
                match parse_position(&args) {
                    Ok(new_board) => board = new_board,
                    Err(error) => println!("info string {error}"),
                }
            }
            "go" => {
                stop_search(&mut search_thread, &mut active_stop);
                let limits = parse_go(&args, board.side_to_move(), move_overhead_ms);
                let position = board;
                let stop = Arc::new(AtomicBool::new(false));
                let worker_stop = Arc::clone(&stop);
                active_stop = Some(stop);
                search_thread = Some(thread::spawn(move || {
                    let mut searcher = Searcher::new(hash_mb, worker_stop);
                    let best = searcher.find_best_move(&position, limits);
                    println!("bestmove {}", best.map_or_else(|| "0000".to_string(), |mv| mv.to_string()));
                }));
            }
            "stop" => stop_search(&mut search_thread, &mut active_stop),
            "quit" => {
                stop_search(&mut search_thread, &mut active_stop);
                break;
            }
            _ => {}
        }
    }
    stop_search(&mut search_thread, &mut active_stop);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perft(board: &Board, depth: u8) -> u64 {
        if depth == 0 { return 1; }
        MoveGen::new_legal(board)
            .map(|mv| perft(&board.make_move_new(mv), depth - 1))
            .sum()
    }

    #[test]
    fn starting_position_perft_is_correct() {
        let board = Board::default();
        assert_eq!(perft(&board, 1), 20);
        assert_eq!(perft(&board, 2), 400);
        assert_eq!(perft(&board, 3), 8_902);
    }

    #[test]
    fn parses_and_applies_uci_moves() {
        let board = parse_position(&["startpos", "moves", "e2e4", "e7e5"]).unwrap();
        assert_eq!(board.side_to_move(), Color::White);
    }

    #[test]
    fn rejects_illegal_uci_moves() {
        assert!(parse_position(&["startpos", "moves", "e2e5"]).is_err());
    }

    #[test]
    fn finds_a_mate_in_one() {
        let board = Board::from_str("7k/8/5KQ1/8/8/8/8/8 w - - 0 1").unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let mut searcher = Searcher::new(8, stop);
        let best = searcher.find_best_move(&board, Limits { max_depth: 2, deadline: None }).unwrap();
        let child = board.make_move_new(best);
        assert_eq!(child.status(), BoardStatus::Checkmate);
    }


    #[test]
    fn mate_scores_are_normalized_across_ply_for_transposition_table() {
        let winning = MATE - 7;
        let losing = -MATE + 7;
        assert_eq!(score_from_tt(score_to_tt(winning, 3), 3), winning);
        assert_eq!(score_from_tt(score_to_tt(losing, 5), 5), losing);
        assert_eq!(score_from_tt(score_to_tt(125, 4), 4), 125);
    }

    #[test]
    fn quiescence_recognizes_stalemate_as_draw() {
        let board = Board::from_str("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert_eq!(board.status(), BoardStatus::Stalemate);
        let stop = Arc::new(AtomicBool::new(false));
        let mut searcher = Searcher::new(8, stop);
        assert_eq!(searcher.quiescence(&board, -INF, INF, 0), 0);
    }

    #[test]
    fn search_returns_a_legal_move() {
        let board = Board::default();
        let stop = Arc::new(AtomicBool::new(false));
        let mut searcher = Searcher::new(8, stop);
        let best = searcher.find_best_move(&board, Limits { max_depth: 3, deadline: None });
        assert!(best.is_some());
        assert!(MoveGen::new_legal(&board).any(|mv| Some(mv) == best));
    }
}
