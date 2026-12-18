use std::io::Write;
use std::process::{Command, Stdio};
use stockfish_19_lite_rust::stockfish::{position::Position, types::Move};

#[test]
fn real_binary_completes_uci_handshake_and_returns_a_legal_move() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_stockfish-19-lite-rust"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("engine binary must start");

    child.stdin.as_mut().unwrap().write_all(
        b"uci\nisready\nposition startpos\ngo depth 3\nquit\n",
    ).unwrap();
    drop(child.stdin.take());

    let output = child.wait_with_output().expect("engine process must exit");
    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.lines().any(|line| line == "uciok"), "{stdout}");
    assert!(stdout.lines().any(|line| line == "readyok"), "{stdout}");
    let bestmove = stdout.lines().find_map(|line| line.strip_prefix("bestmove "))
        .expect("engine must emit bestmove");
    let mv = Move::from_uci(bestmove).expect("bestmove must be valid UCI notation");
    assert!(Position::default().legal_moves().contains(&mv), "illegal bestmove {bestmove}");
}
