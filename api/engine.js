import { createServer } from 'node:http';
import { WebSocketServer } from 'ws';
import { spawn } from 'node:child_process';
import { availableParallelism } from 'node:os';
import path from 'node:path';
import fs from 'node:fs';

export const maxDuration = 300;
const ENGINE = path.join(process.cwd(), 'website', 'bin', 'stockfish-19-lite-rust');
const SERVER_CPU_THREADS = Math.max(1, Math.min(8, availableParallelism()));
const validUci = value => typeof value === 'string' && /^[a-h][1-8][a-h][1-8][qrbn]?$/.test(value);
const clamp = (value, min, max, fallback) => Math.max(min, Math.min(max, Number.isFinite(Number(value)) ? Number(value) : fallback));

function parseInfoLine(line) {
  if (!line.startsWith('info ')) return null;
  const pick = key => { const match = line.match(new RegExp('(?:^| )' + key + ' (-?[0-9]+)(?: |$)')); return match ? Number(match[1]) : undefined; };
  const pv = line.match(/(?:^| )pv (.+)$/);
  return { depth: pick('depth'), nodes: pick('nodes'), nps: pick('nps'), score: pick('cp') ?? (pick('mate') !== undefined ? 'M' + pick('mate') : undefined), pv: pv ? pv[1].split(' ').slice(0, 8) : [] };
}
function buildGoCommand(config, clocks, color) {
  if (config.searchMode === 'depth') return 'go depth ' + clamp(config.depth, 1, 64, 8);
  if (config.searchMode === 'movetime') {
    const sideTime = color === 'black' ? clocks.btime : clocks.wtime;
    const remaining = Math.max(10, Math.floor((sideTime || config.initialMs || 60000) - clamp(config.moveOverheadMs, 0, 5000, 30)));
    return 'go movetime ' + Math.min(60000, clamp(config.moveTimeMs, 10, 60000, 1000), remaining);
  }
  if (!config.initialMs) return 'go depth 12';
  return 'go wtime ' + Math.max(1, Math.floor(clocks.wtime)) + ' btime ' + Math.max(1, Math.floor(clocks.btime)) + ' winc ' + Math.max(0, Math.floor(clocks.winc || 0)) + ' binc ' + Math.max(0, Math.floor(clocks.binc || 0));
}
class UciEngine {
  constructor(onLine, onExit) {
    this.onLine = onLine; this.buffer = '';
    this.ready = new Promise(resolve => { this.resolveReady = resolve; });
    this.process = spawn(ENGINE, [], { cwd: process.cwd(), stdio: ['pipe', 'pipe', 'pipe'] });
    this.process.stdout.setEncoding('utf8');
    this.process.stdout.on('data', chunk => {
      this.buffer += chunk; const lines = this.buffer.split(/\r?\n/); this.buffer = lines.pop() || '';
      for (const line of lines) { if (line === 'uciok') this.write('isready'); else if (line === 'readyok') this.resolveReady(); this.onLine(line); }
    });
    this.process.stderr.setEncoding('utf8');
    this.process.stderr.on('data', chunk => this.onLine('stderr ' + chunk.trim()));
    this.process.on('error', error => { this.onLine('error ' + error.message); this.resolveReady(); });
    this.process.on('exit', code => { this.resolveReady(); onExit(code); });
    this.write('uci');
  }
  write(command) { if (this.process && this.process.stdin.writable && !this.process.killed) this.process.stdin.write(command + '\n'); }
  configure(config) { this.write('setoption name Hash value ' + clamp(config.hashMb, 1, 2048, 32)); this.write('setoption name Move Overhead value ' + clamp(config.moveOverheadMs, 0, 5000, 30)); this.write('setoption name Threads value ' + clamp(config.threads, 1, 8, 1)); }
  position(fen, moves) { this.write((fen ? 'position fen ' + fen : 'position startpos') + (moves.length ? ' moves ' + moves.join(' ') : '')); }
  go(config, clocks, color) { this.write(buildGoCommand(config, clocks, color)); }
  stop() { this.write('stop'); }
  close() { if (this.process && !this.process.killed) { this.write('quit'); this.process.kill('SIGTERM'); } }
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
    let game = null, closed = false;
    const send = data => { if (!closed && ws.readyState === 1) ws.send(JSON.stringify(data)); };
    const cleanup = () => { if (closed) return; closed = true; if (game) game.engines.forEach(engine => engine.close()); game = null; };
    ws.on('close', cleanup); ws.on('error', cleanup);
    function onEngineLine(index, color, line) {
      if (!game) return;
      if (line.startsWith('info ')) { const info = parseInfoLine(line); if (info) send({ type: 'info', color, info }); }
      if (line.startsWith('bestmove ')) {
        const uci = line.trim().split(/\s+/)[1]; game.busy = false;
        if (!validUci(uci)) { send({ type: 'finished', reason: 'No legal move' }); return; }
        if (game.mode === 'human') game.moves.push(uci);
        send({ type: 'bestmove', color, uci });
      }
      if (line.startsWith('error ')) send({ type: 'error', message: line.slice(6) });
    }
    function requestEngineMove(color) {
      if (!game || game.busy || game.paused) return;
      const index = game.mode === 'engine' ? (color === 'white' ? 0 : 1) : 0, engine = game.engines[index];
      if (!engine) return;
      game.busy = true; engine.position(game.startFen, game.moves); engine.go(game.config, game.clocks, color); send({ type: 'thinking', color });
    }
    async function start(message) {
      if (game) game.engines.forEach(engine => engine.close());
      if (!fs.existsSync(ENGINE)) { send({ type: 'error', message: 'Rust engine binary tidak tersedia pada deployment ini.' }); return; }
      const config = message.config || {}, mode = config.mode === 'engine' ? 'engine' : 'human', humanColor = config.humanColor === 'black' ? 'black' : 'white';
      const initialMs = clamp(config.initialMs, 0, 86400000, 300000), incrementMs = clamp(config.incrementMs, 0, 60000, 0);
      const count = mode === 'engine' ? 2 : 1;
      const maxThreadsPerEngine = Math.max(1, Math.floor(SERVER_CPU_THREADS / count));
      const requestedThreads = config.threads === undefined || config.threads === null || config.threads === 'auto'
        ? maxThreadsPerEngine : clamp(config.threads, 1, 8, maxThreadsPerEngine);
      const threads = Math.min(requestedThreads, maxThreadsPerEngine);
      game = { config: { ...config, initialMs, incrementMs, threads, initialThreads: threads, hashMb: clamp(config.hashMb, 1, 2048, 32), moveOverheadMs: clamp(config.moveOverheadMs, 0, 5000, 30) }, mode, humanColor, paused: false, moves: [], startFen: typeof message.startFen === 'string' && message.startFen.length < 256 ? message.startFen : null, engineStarts: Boolean(message.engineStarts), startSide: message.sideToMove === 'black' ? 'black' : 'white', clocks: { wtime: initialMs, btime: initialMs, winc: incrementMs, binc: incrementMs }, engines: [], busy: false };
      const current = game;
      for (let i = 0; i < count; i++) {
        const color = mode === 'engine' ? (i === 0 ? 'white' : 'black') : (humanColor === 'white' ? 'black' : 'white');
        current.engines.push(new UciEngine(line => onEngineLine(i, color, line), code => send({ type: 'engineExit', code })));
      }
      await Promise.all(current.engines.map(engine => engine.ready));
      if (game !== current || closed) return;
      current.engines.forEach(engine => engine.configure(current.config));
      send({ type: 'ready', mode, engineCount: count, threadsPerEngine: threads, totalThreads: threads * count, serverCapacity: SERVER_CPU_THREADS, engineName: 'Stockfish 19 Lite · Rust (experimental, server-side)' });
      if (mode === 'engine' || current.engineStarts) requestEngineMove(current.startSide);
    }
    function normalizeClocks(value, fallback) {
      if (!value) return fallback;
      return { wtime: Math.max(1, Number.isFinite(Number(value.wtime)) ? Number(value.wtime) : fallback.wtime), btime: Math.max(1, Number.isFinite(Number(value.btime)) ? Number(value.btime) : fallback.btime), winc: fallback.winc, binc: fallback.binc };
    }
    async function reset() {
      if (!game) return;
      const current = game; current.paused = true; current.engines.forEach(engine => engine.close()); current.engines = []; current.moves = []; current.busy = false;
      current.clocks = { wtime: current.config.initialMs, btime: current.config.initialMs, winc: current.config.incrementMs, binc: current.config.incrementMs };
      const count = current.mode === 'engine' ? 2 : 1;
      for (let i = 0; i < count; i++) {
        const color = current.mode === 'engine' ? (i === 0 ? 'white' : 'black') : (current.humanColor === 'white' ? 'black' : 'white');
        current.engines.push(new UciEngine(line => onEngineLine(i, color, line), code => send({ type: 'engineExit', code })));
      }
      await Promise.all(current.engines.map(engine => engine.ready));
      if (game !== current || closed) return;
      current.engines.forEach(engine => engine.configure(current.config)); current.paused = false; send({ type: 'reset' });
      if (current.mode === 'engine' || current.engineStarts) requestEngineMove(current.startSide);
    }
    ws.on('message', async raw => {
      let message;
      try { message = JSON.parse(Buffer.isBuffer(raw) ? raw.toString('utf8') : String(raw)); }
      catch { send({ type: 'error', message: 'Pesan tidak valid.' }); return; }
      try {
        if (message.type === 'start') await start(message);
        else if (message.type === 'humanMove' && game && game.mode === 'human' && !game.busy && validUci(message.uci)) {
          game.moves.push(message.uci); game.clocks = normalizeClocks(message.clocks, game.clocks); game.engines[0].position(game.startFen, game.moves); requestEngineMove(game.humanColor === 'white' ? 'black' : 'white');
        } else if (message.type === 'engineMove' && game && game.mode === 'engine' && !game.busy && validUci(message.uci)) {
          game.moves.push(message.uci); game.clocks = normalizeClocks(message.clocks, game.clocks); game.engines.forEach(engine => engine.position(game.startFen, game.moves)); requestEngineMove(message.color === 'white' ? 'black' : 'white');
        } else if (message.type === 'stop' && game) {
          game.paused = true; game.engines.forEach(engine => engine.stop()); game.busy = false; send({ type: 'stopped' });
        } else if (message.type === 'reset') await reset();
      } catch (error) { send({ type: 'error', message: 'Engine bridge error: ' + String(error.message || error).slice(0, 180) }); }
    });
});

export default server;
