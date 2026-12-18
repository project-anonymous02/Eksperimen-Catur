import { createServer } from 'node:http';
import { WebSocketServer } from 'ws';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const maxDuration = 300;
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ENGINE_JS = path.join(ROOT, 'engine', 'stockfish-19-lite-single.js');
const ENGINE_WASM = path.join(ROOT, 'engine', 'stockfish-19-lite-single.wasm');
const clamp = (value, min, max, fallback) => Math.max(min, Math.min(max, Number.isFinite(Number(value)) ? Number(value) : fallback));
const validUci = value => typeof value === 'string' && /^[a-h][1-8][a-h][1-8][qrbn]?$/.test(value);

export function parseInfoLine(line) {
  if (!line.startsWith('info ')) return null;
  const pick = key => {
    const match = line.match(new RegExp('(?:^| )' + key + ' (-?[0-9]+)(?: |$)'));
    return match ? Number(match[1]) : undefined;
  };
  const score = line.match(/(?:^| )score (cp|mate) (-?[0-9]+)(?: |$)/);
  const wdl = line.match(/(?:^| )wdl (\d+) (\d+) (\d+)(?: |$)/);
  const pv = line.match(/(?:^| )pv (.+)$/);
  return {
    depth: pick('depth'), seldepth: pick('seldepth'), multipv: pick('multipv') ?? 1,
    nodes: pick('nodes'), nps: pick('nps'), time: pick('time'), hashfull: pick('hashfull'),
    score: score ? (score[1] === 'mate' ? 'M' + score[2] : Number(score[2])) : undefined,
    wdl: wdl ? [Number(wdl[1]), Number(wdl[2]), Number(wdl[3])] : undefined,
    pv: pv ? pv[1].split(' ').slice(0, 16) : []
  };
}

export function buildGoCommand(config, clocks, color) {
  const sideTime = color === 'black' ? clocks.btime : clocks.wtime;
  if (config.searchMode === 'depth') return 'go depth ' + clamp(config.depth, 1, 64, 12);
  if (config.searchMode === 'movetime') {
    const remaining = config.initialMs > 0
      ? Math.max(10, Math.floor((sideTime || config.initialMs) - clamp(config.moveOverheadMs, 0, 5000, 30)))
      : 30000;
    return 'go movetime ' + Math.min(60000, clamp(config.moveTimeMs, 10, 60000, 2000), remaining);
  }
  if (config.initialMs > 0) {
    return 'go wtime ' + Math.max(1, Math.floor(clocks.wtime)) +
      ' btime ' + Math.max(1, Math.floor(clocks.btime)) +
      ' winc ' + Math.max(0, Math.floor(clocks.winc || 0)) +
      ' binc ' + Math.max(0, Math.floor(clocks.binc || 0));
  }
  return 'go movetime ' + clamp(config.moveTimeMs, 100, 30000, 2000);
}

class UciEngine {
  constructor(onLine, onExit) {
    this.onLine = onLine;
    this.buffer = '';
    this.readySettled = false;
    this.ready = new Promise((resolve, reject) => {
      this.resolveReady = () => { if (this.readySettled) return; this.readySettled = true; clearTimeout(this.startupTimer); resolve(); };
      this.rejectReady = error => { if (this.readySettled) return; this.readySettled = true; clearTimeout(this.startupTimer); reject(error); };
      this.startupTimer = setTimeout(() => this.rejectReady(new Error('Stockfish WASM startup timed out.')), 20000);
    });
    this.process = spawn(process.execPath, [ENGINE_JS], { cwd: path.dirname(ENGINE_JS), stdio: ['pipe', 'pipe', 'pipe'] });
    this.process.stdout.setEncoding('utf8');
    this.process.stdout.on('data', chunk => {
      this.buffer += chunk;
      const lines = this.buffer.split(/\r?\n/);
      this.buffer = lines.pop() || '';
      for (const line of lines) {
        if (line === 'uciok') this.write('isready');
        else if (line === 'readyok') this.resolveReady();
        this.onLine(line);
      }
    });
    this.process.stderr.setEncoding('utf8');
    this.process.stderr.on('data', chunk => this.onLine('stderr ' + chunk.trim()));
    this.process.on('error', error => { this.rejectReady(error); this.onLine('error ' + error.message); });
    this.process.on('exit', code => {
      this.rejectReady(new Error('Stockfish process exited before becoming ready (code ' + code + ').'));
      onExit(code);
    });
    this.write('uci');
  }
  write(command) {
    if (this.process && !this.process.killed && this.process.stdin.writable) this.process.stdin.write(command + '\n');
  }
  configure(config) {
    this.write('setoption name Hash value ' + clamp(config.hashMb, 16, 256, 64));
    this.write('setoption name Move Overhead value ' + clamp(config.moveOverheadMs, 0, 500, 30));
    this.write('setoption name MultiPV value ' + clamp(config.multiPv, 1, 3, 1));
    this.write('setoption name UCI_ShowWDL value true');
    this.write('setoption name Skill Level value 20');
    this.write('ucinewgame');
  }
  position(fen, moves) {
    this.write((fen ? 'position fen ' + fen : 'position startpos') + (moves.length ? ' moves ' + moves.join(' ') : ''));
  }
  go(config, clocks, color) { this.write(buildGoCommand(config, clocks, color)); }
  stop() { this.write('stop'); }
  close() {
    if (!this.process || this.process.killed || this.process.exitCode !== null) return;
    this.write('quit');
    this.killTimer = setTimeout(() => { if (!this.process.killed && this.process.exitCode === null) this.process.kill('SIGTERM'); }, 500);
    this.killTimer.unref?.();
  }
}

const server = createServer();
const wss = new WebSocketServer({ server, maxPayload: 16 * 1024 });
wss.on('connection', (ws, request) => {
  let originHost = '';
  try { originHost = new URL(request.headers.origin || '').host; } catch {}
  if (!originHost || originHost !== request.headers.host) {
    ws.close(1008, 'Origin not allowed');
    return;
  }

  let game = null;
  let closed = false;
  const send = data => { if (!closed && ws.readyState === 1) ws.send(JSON.stringify(data)); };
  const closeGame = target => { if (target?.engine) target.engine.close(); };
  const cleanup = () => { if (closed) return; closed = true; closeGame(game); game = null; };
  ws.on('close', cleanup);
  ws.on('error', cleanup);

  function onEngineLine(target, line) {
    if (game !== target) return;
    if (line.startsWith('info ')) {
      const info = parseInfoLine(line);
      if (info) send({ type: 'info', color: target.searchColor, info });
    }
    if (line.startsWith('bestmove ')) {
      if (target.paused || !target.busy) return;
      const uci = line.trim().split(/\s+/)[1];
      target.busy = false;
      if (!validUci(uci)) { send({ type: 'finished', reason: 'No legal move' }); return; }
      if (target.mode === 'human') target.moves.push(uci);
      send({ type: 'bestmove', color: target.searchColor, uci });
    }
    if (line.startsWith('error ')) send({ type: 'error', message: line.slice(6) });
  }

  function requestEngineMove(color) {
    if (!game || game.busy || game.paused || !game.engine) return;
    game.busy = true;
    game.searchColor = color;
    game.engine.position(game.startFen, game.moves);
    game.engine.go(game.config, game.clocks, color);
    send({ type: 'thinking', color });
  }

  async function createEngine(target) {
    const engine = new UciEngine(line => { if (target.engine === engine) onEngineLine(target, line); }, code => {
      if (target.engine === engine && game === target && !closed && code !== 0) send({ type: 'error', message: 'Stockfish process exited unexpectedly (' + code + ').' });
    });
    target.engine = engine;
    await engine.ready;
    if (game !== target || closed || target.engine !== engine) return false;
    engine.configure(target.config);
    return true;
  }

  async function start(message) {
    closeGame(game);
    const raw = message.config && typeof message.config === 'object' ? message.config : {};
    const mode = raw.mode === 'engine' ? 'engine' : 'human';
    const humanColor = raw.humanColor === 'black' ? 'black' : 'white';
    const initialMs = clamp(raw.initialMs, 0, 86400000, 300000);
    const incrementMs = clamp(raw.incrementMs, 0, 60000, 0);
    const searchMode = raw.searchMode === 'depth' || raw.searchMode === 'movetime' ? raw.searchMode : 'smart';
    const config = {
      ...raw, mode, humanColor, initialMs, incrementMs, searchMode,
      moveTimeMs: clamp(raw.moveTimeMs, 100, 60000, 2000),
      depth: clamp(raw.depth, 1, 64, 12),
      hashMb: clamp(raw.hashMb, 16, 256, 64),
      moveOverheadMs: clamp(raw.moveOverheadMs, 0, 500, 30),
      multiPv: clamp(raw.multiPv, 1, 3, 1)
    };
    const current = game = {
      config, mode, humanColor, paused: false, moves: [],
      startFen: typeof message.startFen === 'string' && message.startFen.length < 256 ? message.startFen : null,
      engineStarts: Boolean(message.engineStarts),
      startSide: message.sideToMove === 'black' ? 'black' : 'white',
      clocks: { wtime: initialMs, btime: initialMs, winc: incrementMs, binc: incrementMs },
      engine: null, busy: false, searchColor: 'white'
    };
    if (!fs.existsSync(ENGINE_JS) || !fs.existsSync(ENGINE_WASM)) {
      send({ type: 'error', message: 'Original Stockfish 19 Lite WASM assets are missing from the server deployment.' });
      return;
    }
    try {
      if (!await createEngine(current)) return;
      send({ type: 'ready', mode, engineCount: 1,
        engineName: 'Stockfish 19 Lite WASM · original', engineVersion: '19.0.1',
        multiPv: config.multiPv, hashMb: config.hashMb, runtime: 'server-side-wasm' });
      if (mode === 'engine' || current.engineStarts) requestEngineMove(current.startSide);
    } catch (error) {
      if (game === current) send({ type: 'error', message: 'Stockfish startup failed: ' + String(error.message || error).slice(0, 180) });
      closeGame(current);
    }
  }

  function normalizeClocks(value, fallback) {
    if (!value) return fallback;
    return {
      wtime: Math.max(1, Number.isFinite(Number(value.wtime)) ? Number(value.wtime) : fallback.wtime),
      btime: Math.max(1, Number.isFinite(Number(value.btime)) ? Number(value.btime) : fallback.btime),
      winc: fallback.winc, binc: fallback.binc
    };
  }

  async function reset() {
    if (!game) return;
    const current = game;
    current.paused = true;
    current.busy = false;
    closeGame(current);
    current.engine = null;
    current.moves = [];
    current.clocks = { wtime: current.config.initialMs, btime: current.config.initialMs, winc: current.config.incrementMs, binc: current.config.incrementMs };
    try {
      if (!await createEngine(current)) return;
      current.paused = false;
      send({ type: 'reset' });
      if (current.mode === 'engine' || current.engineStarts) requestEngineMove(current.startSide);
    } catch (error) {
      if (game === current) send({ type: 'error', message: 'Stockfish restart failed: ' + String(error.message || error).slice(0, 180) });
    }
  }

  ws.on('message', async raw => {
    let message;
    try { message = JSON.parse(Buffer.isBuffer(raw) ? raw.toString('utf8') : String(raw)); }
    catch { send({ type: 'error', message: 'Pesan tidak valid.' }); return; }
    try {
      if (message.type === 'start') await start(message);
      else if (message.type === 'humanMove' && game && game.mode === 'human' && !game.busy && !game.paused && validUci(message.uci)) {
        game.moves.push(message.uci);
        game.clocks = normalizeClocks(message.clocks, game.clocks);
        requestEngineMove(game.humanColor === 'white' ? 'black' : 'white');
      } else if (message.type === 'engineMove' && game && game.mode === 'engine' && !game.busy && !game.paused && validUci(message.uci)) {
        game.moves.push(message.uci);
        game.clocks = normalizeClocks(message.clocks, game.clocks);
        requestEngineMove(message.color === 'white' ? 'black' : 'white');
      } else if (message.type === 'stop' && game) {
        game.paused = true;
        game.engine?.stop();
        game.busy = false;
        send({ type: 'stopped' });
      } else if (message.type === 'reset') await reset();
    } catch (error) {
      send({ type: 'error', message: 'Engine bridge error: ' + String(error.message || error).slice(0, 180) });
    }
  });
});

export default server;
