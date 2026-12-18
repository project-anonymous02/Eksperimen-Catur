use stockfish_19_lite_rust::stockfish::{
    position::Position,
    types::{Color, Move, Piece, Square},
};
use std::collections::HashMap;
use std::io::{self, BufRead};
use std::sync::{
    atomic::{AtomicBool, AtomicI32, Ordering},
    mpsc, Arc,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const INF: i32 = 32_000;
const MATE: i32 = 30_000;
const MAX_PLY: usize = 128;

#[derive(Clone, Copy)]
enum Bound { Exact, Lower, Upper }

#[derive(Clone, Copy)]
struct Entry { depth: i32, score: i32, bound: Bound, best: Option<Move> }

struct Limits { max_depth: u8, deadline: Option<Instant>, threads: usize }

struct Searcher {
    tt: HashMap<u64, Entry>,
    max_entries: usize,
    killers: [[Option<Move>; 2]; MAX_PLY],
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
        Self { tt: HashMap::with_capacity(max_entries.min(250_000)), max_entries,
            killers: [[None; 2]; MAX_PLY], nodes: 0, deadline: None, stop, aborted: false }
    }

    fn should_stop(&mut self) -> bool {
        self.nodes = self.nodes.saturating_add(1);
        if self.stop.load(Ordering::Relaxed)
            || self.deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            self.aborted = true;
        }
        self.aborted
    }

    fn evaluate(board: &Position) -> i32 {
        let mut white_score = 0;
        let mut white_bishops = 0;
        let mut black_bishops = 0;
        for index in 0..64 {
            let square = Square::new(index).unwrap();
            if let Some((color, piece)) = board.piece_at(square) {
                let value = piece.material_value();
                white_score += if color == Color::White { value } else { -value };
                if piece == Piece::Bishop {
                    if color == Color::White { white_bishops += 1; } else { black_bishops += 1; }
                }
            }
        }
        if white_bishops >= 2 { white_score += 28; }
        if black_bishops >= 2 { white_score -= 28; }
        for (file, rank) in [(3, 3), (4, 3), (3, 4), (4, 4)] {
            if let Some((color, _)) = board.piece_at(Square::from_file_rank(file, rank).unwrap()) {
                white_score += if color == Color::White { 8 } else { -8 };
            }
        }
        if board.side_to_move() == Color::White { white_score + 10 } else { -white_score + 10 }
    }

    fn is_capture(board: &Position, mv: Move) -> bool {
        let Some(to) = mv.to() else { return false };
        let Some(from) = mv.from() else { return false };
        board.piece_at(to).is_some()
            || (board.piece_at(from).is_some_and(|(_, piece)| piece == Piece::Pawn)
                && board.en_passant() == Some(to))
    }

    fn piece_value(piece: Option<(Color, Piece)>) -> i32 {
        piece.map_or(0, |(_, p)| p.material_value())
    }

    fn move_order_score(&self, board: &Position, mv: Move, tt_move: Option<Move>, ply: usize) -> i32 {
        if Some(mv) == tt_move { return 1_000_000; }
        if let Some(promotion) = mv.promotion() { return 800_000 + promotion.material_value(); }
        if Self::is_capture(board, mv) {
            let to = mv.to().unwrap();
            let from = mv.from().unwrap();
            let victim = board.piece_at(to).or_else(|| {
                if board.en_passant() == Some(to) { Some((board.side_to_move().opposite(), Piece::Pawn)) } else { None }
            });
            return 500_000 + Self::piece_value(victim) * 10 - Self::piece_value(board.piece_at(from));
        }
        if ply < MAX_PLY && self.killers[ply][0] == Some(mv) { return 400_000; }
        if ply < MAX_PLY && self.killers[ply][1] == Some(mv) { return 390_000; }
        0
    }

    fn ordered_moves(&self, board: &Position, mut moves: Vec<Move>, tt_move: Option<Move>, ply: usize) -> Vec<Move> {
        moves.sort_unstable_by_key(|mv| -self.move_order_score(board, *mv, tt_move, ply));
        moves
    }

    fn terminal_score(board: &Position, moves: &[Move], ply: usize) -> Option<i32> {
        if moves.is_empty() {
            Some(if board.in_check(board.side_to_move()) { -MATE + ply as i32 } else { 0 })
        } else { None }
    }

    fn quiescence(&mut self, board: &Position, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        if ply >= MAX_PLY - 1 { return Self::evaluate(board); }
        if self.should_stop() { return 0; }
        let all_moves = board.legal_moves();
        if let Some(score) = Self::terminal_score(board, &all_moves, ply) { return score; }
        let in_check = board.in_check(board.side_to_move());
        if !in_check {
            let stand_pat = Self::evaluate(board);
            if stand_pat >= beta { return beta; }
            alpha = alpha.max(stand_pat);
        }
        let moves = if in_check { all_moves } else {
            all_moves.into_iter().filter(|mv| Self::is_capture(board, *mv) || mv.promotion().is_some()).collect()
        };
        let moves = self.ordered_moves(board, moves, None, ply);
        for mv in moves {
            let mut child = board.clone();
            child.make_move(mv).expect("generated legal move must apply");
            let score = -self.quiescence(&child, -beta, -alpha, ply + 1);
            if self.aborted { return 0; }
            if score >= beta { return beta; }
            alpha = alpha.max(score);
        }
        alpha
    }

    fn negamax(&mut self, board: &Position, depth: i32, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        if self.should_stop() { return 0; }
        if depth <= 0 || ply >= MAX_PLY - 1 { return self.quiescence(board, alpha, beta, ply); }
        let key = board.hash();
        let original_alpha = alpha;
        let tt_entry = self.tt.get(&key).copied();
        let tt_move = tt_entry.and_then(|entry| entry.best);
        if let Some(entry) = tt_entry {
            if entry.depth >= depth {
                let score = score_from_tt(entry.score, ply);
                match entry.bound {
                    Bound::Exact => return score,
                    Bound::Lower if score >= beta => return score,
                    Bound::Upper if score <= alpha => return score,
                    _ => {}
                }
            }
        }
        let moves = board.legal_moves();
        if let Some(score) = Self::terminal_score(board, &moves, ply) { return score; }
        let in_check = board.in_check(board.side_to_move());
        let moves = self.ordered_moves(board, moves, tt_move, ply);
        let mut best_score = -INF;
        let mut best_move = None;
        for (index, mv) in moves.iter().copied().enumerate() {
            let quiet = !Self::is_capture(board, mv) && mv.promotion().is_none();
            let mut child = board.clone();
            child.make_move(mv).expect("generated legal move must apply");
            let score = if index == 0 {
                -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1)
            } else {
                let reduction = if depth >= 3 && index >= 4 && quiet && !in_check { 1 } else { 0 };
                let mut value = -self.negamax(&child, depth - 1 - reduction, -alpha - 1, -alpha, ply + 1);
                if !self.aborted && value > alpha && reduction > 0 {
                    value = -self.negamax(&child, depth - 1, -alpha - 1, -alpha, ply + 1);
                }
                if !self.aborted && value > alpha && value < beta {
                    value = -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1);
                }
                value
            };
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

    fn parallel_root_search(
        &mut self,
        board: &Position,
        moves: &[Move],
        depth: i32,
        alpha: i32,
        beta: i32,
        threads: usize,
    ) -> Option<(i32, Move)> {
        let first = *moves.first()?;
        let mut first_child = board.clone();
        first_child.make_move(first).ok()?;
        let first_score = -self.negamax(&first_child, depth - 1, -beta, -alpha, 1);
        if self.aborted { return None; }

        let mut best_score = first_score;
        let mut best_move = first;
        let shared_alpha = Arc::new(AtomicI32::new(alpha.max(first_score).min(beta)));
        if moves.len() > 1 && threads > 1 && shared_alpha.load(Ordering::Relaxed) < beta {
            let worker_count = (threads - 1).min(moves.len() - 1);
            let chunk_size = (moves.len() - 1).div_ceil(worker_count);
            let (sender, receiver) = mpsc::channel();
            let stop = Arc::clone(&self.stop);
            let deadline = self.deadline;
            let hash_mb = (self.max_entries.saturating_mul(64) / (1024 * 1024 * threads)).max(1);

            thread::scope(|scope| {
                for chunk in moves[1..].chunks(chunk_size) {
                    let sender = sender.clone();
                    let alpha_ref = Arc::clone(&shared_alpha);
                    let worker_stop = Arc::clone(&stop);
                    let worker_board = board.clone();
                    let worker_moves = chunk.to_vec();
                    scope.spawn(move || {
                        let mut worker = Searcher::new(hash_mb, worker_stop);
                        worker.deadline = deadline;
                        let mut local_best: Option<(i32, Move)> = None;

                        for mv in worker_moves {
                            if worker.should_stop() { break; }
                            let snapshot = alpha_ref.load(Ordering::Relaxed);
                            if snapshot >= beta { break; }

                            let mut child = worker_board.clone();
                            if child.make_move(mv).is_err() { continue; }
                            let mut score = -worker.negamax(
                                &child, depth - 1, -snapshot - 1, -snapshot, 1,
                            );
                            if worker.aborted { break; }

                            if score > snapshot && score < beta {
                                let latest = alpha_ref.load(Ordering::Relaxed);
                                if latest < beta {
                                    score = -worker.negamax(&child, depth - 1, -beta, -latest, 1);
                                    if worker.aborted { break; }
                                }
                            }

                            let latest = alpha_ref.load(Ordering::Relaxed);
                            if score > latest {
                                alpha_ref.fetch_max(score.min(beta), Ordering::Relaxed);
                            }
                            if local_best.is_none_or(|(best, _)| score > best) {
                                local_best = Some((score, mv));
                            }
                        }
                        let _ = sender.send((local_best, worker.nodes, worker.aborted));
                    });
                }
                drop(sender);
                for (candidate, nodes, aborted) in receiver {
                    self.nodes = self.nodes.saturating_add(nodes);
                    if aborted { self.aborted = true; }
                    if let Some((score, mv)) = candidate {
                        if score > best_score {
                            best_score = score;
                            best_move = mv;
                        }
                    }
                }
            });
        }
        if self.aborted { None } else { Some((best_score, best_move)) }
    }

    fn find_best_move(&mut self, board: &Position, limits: Limits) -> Option<Move> {
        self.deadline = limits.deadline;
        let mut best_move = board.legal_moves().first().copied();
        let mut previous_score = 0;
        let started = Instant::now();
        for depth in 1..=limits.max_depth {
            if self.stop.load(Ordering::Relaxed)
                || self.deadline.is_some_and(|deadline| Instant::now() >= deadline) { break; }
            self.aborted = false;
            let window = if depth >= 4 { 35 } else { INF };
            let mut alpha = if window == INF { -INF } else { previous_score - window };
            let mut beta = if window == INF { INF } else { previous_score + window };
            let tt_move = self.tt.get(&board.hash()).and_then(|entry| entry.best);
            let root_moves = self.ordered_moves(board, board.legal_moves(), tt_move, 0);
            let mut iteration_best = None;
            let score = loop {
                let value = if limits.threads > 1 && root_moves.len() > 1 {
                    match self.parallel_root_search(
                        board, &root_moves, depth as i32, alpha, beta, limits.threads,
                    ) {
                        Some((score, mv)) => { iteration_best = Some(mv); score }
                        None => break None,
                    }
                } else {
                    self.negamax(board, depth as i32, alpha, beta, 0)
                };
                if self.aborted { break None; }
                if value <= alpha && alpha > -INF { alpha = -INF; continue; }
                if value >= beta && beta < INF { beta = INF; continue; }
                break Some(value);
            };
            let Some(score) = score else { break; };
            previous_score = score;
            if let Some(mv) = iteration_best {
                best_move = Some(mv);
                let bound = if score <= alpha { Bound::Upper }
                    else if score >= beta { Bound::Lower } else { Bound::Exact };
                if self.tt.len() >= self.max_entries { self.tt.clear(); }
                self.tt.insert(board.hash(), Entry {
                    depth: depth as i32, score: score_to_tt(score, 0), bound, best: Some(mv),
                });
            } else if let Some(entry) = self.tt.get(&board.hash()) {
                if let Some(mv) = entry.best { best_move = Some(mv); }
            }
            let elapsed_ms = started.elapsed().as_millis().max(1) as u64;
            let nps = self.nodes.saturating_mul(1000) / elapsed_ms;
            let pv = best_move.and_then(Move::to_uci).unwrap_or_else(|| "0000".to_string());
            println!("info depth {} score cp {} nodes {} time {} nps {} pv {}", depth, score, self.nodes, elapsed_ms, nps, pv);
        }
        best_move
    }
}

fn parse_position(tokens: &[&str]) -> Result<Position, String> {
    let (mut board, move_start) = if tokens.first() == Some(&"startpos") {
        (Position::default(), 1)
    } else if tokens.first() == Some(&"fen") && tokens.len() >= 7 {
        (Position::from_fen(&tokens[1..7].join(" "))?, 7)
    } else { return Err("Expected 'startpos' or 'fen' with six fields".to_string()); };
    if let Some(index) = tokens.iter().position(|token| *token == "moves") {
        if index < move_start { return Err("moves marker appears before the position".into()); }
        for token in &tokens[index + 1..] {
            let mv = Move::from_uci(token).map_err(|_| format!("Invalid move: {token}"))?;
            board.make_legal_move(mv).map_err(|_| format!("Illegal move: {token}"))?;
        }
    }
    Ok(board)
}

fn parse_go(tokens: &[&str], side: Color, overhead_ms: u64, threads: usize) -> Limits {
    let mut values = HashMap::<&str, u64>::new();
    let mut infinite = false;
    let mut depth = None;
    let mut index = 0;
    while index < tokens.len() {
        match tokens[index] {
            "infinite" => infinite = true,
            "depth" if index + 1 < tokens.len() => { depth = tokens[index + 1].parse::<u8>().ok().map(|d| d.clamp(1, 64)); index += 1; }
            key if index + 1 < tokens.len() => { if let Ok(value) = tokens[index + 1].parse::<u64>() { values.insert(key, value); index += 1; } }
            _ => {}
        }
        index += 1;
    }
    let max_depth = depth.unwrap_or(64);
    let deadline = if infinite || (depth.is_some() && !values.contains_key("movetime")) { None }
    else if let Some(ms) = values.get("movetime") {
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
    Limits { max_depth, deadline, threads: threads.clamp(1, 8) }
}

fn stop_search(handle: &mut Option<JoinHandle<()>>, active_stop: &mut Option<Arc<AtomicBool>>) {
    if let Some(stop) = active_stop.take() { stop.store(true, Ordering::Relaxed); }
    if let Some(join) = handle.take() { let _ = join.join(); }
}

fn main() {
    let stdin = io::stdin();
    let mut board = Position::default();
    let mut hash_mb = 32usize;
    let mut move_overhead_ms = 30u64;
    let mut threads = thread::available_parallelism().map_or(1, |count| count.get()).clamp(1, 8);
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
                println!("info string Native Rust position and search prototype; NNUE inference is not yet ported.");
                println!("option name Hash type spin default 32 min 1 max 2048");
                println!("option name Move Overhead type spin default 30 min 0 max 5000");
                println!("option name Threads type spin default {} min 1 max 8", threads);
                println!("uciok");
            }
            "isready" => println!("readyok"),
            "setoption" => {
                let joined = args.join(" ");
                if let Some((name, value)) = joined.split_once(" value ") {
                    let value = value.parse::<usize>().unwrap_or(0);
                    if name == "name Hash" { hash_mb = value.clamp(1, 2048); }
                    else if name == "name Move Overhead" { move_overhead_ms = value.min(5000) as u64; }
                    else if name == "name Threads" { threads = value.clamp(1, 8); }
                }
            }
            "ucinewgame" => stop_search(&mut search_thread, &mut active_stop),
            "position" => {
                stop_search(&mut search_thread, &mut active_stop);
                match parse_position(&args) { Ok(new_board) => board = new_board, Err(error) => println!("info string {error}") }
            }
            "go" => {
                stop_search(&mut search_thread, &mut active_stop);
                let limits = parse_go(&args, board.side_to_move(), move_overhead_ms, threads);
                let position = board.clone();
                let stop = Arc::new(AtomicBool::new(false));
                let worker_stop = Arc::clone(&stop);
                active_stop = Some(stop);
                search_thread = Some(thread::spawn(move || {
                    let mut searcher = Searcher::new(hash_mb, worker_stop);
                    let best = searcher.find_best_move(&position, limits);
                    println!("bestmove {}", best.and_then(Move::to_uci).unwrap_or_else(|| "0000".to_string()));
                }));
            }
            "stop" => stop_search(&mut search_thread, &mut active_stop),
            "quit" => { stop_search(&mut search_thread, &mut active_stop); break; }
            _ => {}
        }
    }
    stop_search(&mut search_thread, &mut active_stop);
}

#[cfg(test)]
mod tests {
    use super::*;
    use stockfish_19_lite_rust::stockfish::position::perft;

    #[test]
    fn starting_position_perft_is_correct() {
        let board = Position::default();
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
    fn rejects_illegal_uci_moves() { assert!(parse_position(&["startpos", "moves", "e2e5"]).is_err()); }

    #[test]
    fn finds_a_mate_in_one() {
        let board = Position::from_fen("7k/8/5KQ1/8/8/8/8/8 w - - 0 1").unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let mut searcher = Searcher::new(8, stop);
        let best = searcher.find_best_move(&board, Limits { max_depth: 2, deadline: None, threads: 2 }).unwrap();
        let mut child = board.clone(); child.make_legal_move(best).unwrap();
        assert!(child.legal_moves().is_empty());
        assert!(child.in_check(child.side_to_move()));
    }

    #[test]
    fn mate_scores_are_normalized_across_ply_for_transposition_table() {
        let winning = MATE - 7; let losing = -MATE + 7;
        assert_eq!(score_from_tt(score_to_tt(winning, 3), 3), winning);
        assert_eq!(score_from_tt(score_to_tt(losing, 5), 5), losing);
        assert_eq!(score_from_tt(score_to_tt(125, 4), 4), 125);
    }

    #[test]
    fn quiescence_recognizes_stalemate_as_draw() {
        let board = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let mut searcher = Searcher::new(8, stop);
        assert_eq!(searcher.quiescence(&board, -INF, INF, 0), 0);
    }

    #[test]
    fn parallel_search_returns_a_legal_move() {
        let board = Position::default();
        let stop = Arc::new(AtomicBool::new(false));
        let mut searcher = Searcher::new(8, stop);
        let best = searcher.find_best_move(&board, Limits {
            max_depth: 3, deadline: None, threads: 2,
        }).unwrap();
        assert!(board.legal_moves().contains(&best));
    }

    #[test]
    fn search_returns_a_legal_move() {
        let board = Position::default();
        let stop = Arc::new(AtomicBool::new(false));
        let mut searcher = Searcher::new(8, stop);
        let best = searcher.find_best_move(&board, Limits { max_depth: 3, deadline: None, threads: 1 }).unwrap();
        assert!(board.legal_moves().contains(&best));
    }
}
