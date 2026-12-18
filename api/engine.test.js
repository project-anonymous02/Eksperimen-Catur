import test from 'node:test';
import assert from 'node:assert/strict';
import WebSocket from 'ws';
import server, { buildGoCommand, parseInfoLine } from './engine.js';

function waitFor(messages, ws, type, timeout = 20000, predicate = () => true) {
  const existing = messages.find(message => message.type === type && predicate(message));
  if (existing) return Promise.resolve(existing);
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      ws.off('message', onMessage);
      reject(new Error('Timed out waiting for ' + type + '; received ' + JSON.stringify(messages.slice(-8))));
    }, timeout);
    function onMessage(raw) {
      const message = JSON.parse(raw.toString());
      messages.push(message);
      if (message.type === type && predicate(message)) {
        clearTimeout(timer);
        ws.off('message', onMessage);
        resolve(message);
      }
    }
    ws.on('message', onMessage);
  });
}

test('smart search uses Stockfish clock management and bounded fallback time', () => {
  assert.equal(buildGoCommand({ searchMode: 'smart', initialMs: 300000 }, { wtime: 2500, btime: 800, winc: 100, binc: 100 }, 'black'), 'go wtime 2500 btime 800 winc 100 binc 100');
  assert.equal(buildGoCommand({ searchMode: 'smart', initialMs: 0, moveTimeMs: 2200 }, { wtime: 0, btime: 0 }, 'white'), 'go movetime 2200');
});

test('fixed move time respects the remaining clock and overhead', () => {
  assert.equal(buildGoCommand({ searchMode: 'movetime', initialMs: 60000, moveTimeMs: 3000, moveOverheadMs: 100 }, { wtime: 900, btime: 700, winc: 0, binc: 0 }, 'black'), 'go movetime 600');
});

test('fixed depth is clamped', () => {
  assert.equal(buildGoCommand({ searchMode: 'depth', depth: 99 }, {}, 'white'), 'go depth 64');
});

test('Stockfish telemetry parser reads MultiPV, WDL, depth and PV', () => {
  assert.deepEqual(parseInfoLine('info depth 9 seldepth 12 multipv 2 score cp -34 wdl 12 945 43 nodes 12345 nps 67890 hashfull 15 time 182 pv e2e4 e7e5 g1f3'), {
    depth: 9, seldepth: 12, multipv: 2, nodes: 12345, nps: 67890, time: 182, hashfull: 15, score: -34, wdl: [12, 945, 43], pv: ['e2e4', 'e7e5', 'g1f3']
  });
  assert.equal(parseInfoLine('bestmove e2e4'), null);
});

test('Vercel WebSocket runs original Stockfish WASM for human and engine matches', async () => {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const port = server.address().port;
  const origin = 'http://127.0.0.1:' + port;
  const ws = new WebSocket('ws://127.0.0.1:' + port, { origin });
  try {
    await new Promise((resolve, reject) => { ws.once('open', resolve); ws.once('error', reject); });
    const messages = [];
    const ready = waitFor(messages, ws, 'ready');
    const firstInfo = waitFor(messages, ws, 'info', 20000, message => message.info.multipv === 1 && Array.isArray(message.info.wdl));
    const secondLine = waitFor(messages, ws, 'info', 20000, message => message.info.multipv === 2 && Array.isArray(message.info.wdl));
    const firstMove = waitFor(messages, ws, 'bestmove');
    ws.send(JSON.stringify({ type: 'start', config: { mode: 'human', humanColor: 'black', initialMs: 0, incrementMs: 0, searchMode: 'depth', depth: 4, hashMb: 16, multiPv: 2, moveOverheadMs: 0 }, engineStarts: true, sideToMove: 'white' }));
    const started = await ready;
    assert.equal(started.engineCount, 1);
    assert.match(started.engineName, /Stockfish 19 Lite WASM/);
    assert.equal(started.engineVersion, '19.0.1');
    assert.equal(started.runtime, 'server-side-wasm');
    assert.equal(started.multiPv, 2);
    const info = await firstInfo;
    assert.ok(info.info.depth >= 1);
    assert.ok(info.info.wdl.reduce((sum, value) => sum + value, 0) > 0);
    assert.equal((await secondLine).info.multipv, 2);
    const move = await firstMove;
    assert.match(move.uci, /^[a-h][1-8][a-h][1-8][qrbn]?$/);

    messages.length = 0;
    const secondReady = waitFor(messages, ws, 'ready');
    const secondMove = waitFor(messages, ws, 'bestmove');
    ws.send(JSON.stringify({ type: 'start', config: { mode: 'engine', initialMs: 0, incrementMs: 0, searchMode: 'depth', depth: 3, hashMb: 16, multiPv: 1, moveOverheadMs: 0 }, sideToMove: 'white' }));
    const engineMatch = await secondReady;
    assert.equal(engineMatch.engineCount, 1, 'one Stockfish process alternates between both colors');
    const whiteMove = await secondMove;
    assert.match(whiteMove.uci, /^[a-h][1-8][a-h][1-8][qrbn]?$/);
    const blackMovePromise = waitFor(messages, ws, 'bestmove', 20000, message => message.color === 'black');
    ws.send(JSON.stringify({ type: 'engineMove', uci: whiteMove.uci, color: 'white', clocks: { wtime: 0, btime: 0 } }));
    const blackMove = await blackMovePromise;
    assert.equal(blackMove.color, 'black');
    assert.match(blackMove.uci, /^[a-h][1-8][a-h][1-8][qrbn]?$/);
  } finally {
    await new Promise(resolve => { ws.once('close', resolve); ws.close(); });
    await new Promise(resolve => server.close(resolve));
  }
});
