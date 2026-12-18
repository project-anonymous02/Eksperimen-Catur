import test from 'node:test';
import assert from 'node:assert/strict';
import WebSocket from 'ws';
import server from './engine.js';

test('Vercel WebSocket function launches the Rust UCI engine and returns a legal move', async () => {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const port = server.address().port;
  const origin = 'http://127.0.0.1:' + port;
  const ws = new WebSocket('ws://127.0.0.1:' + port, { origin });
  try {
    const messages = [];
    const waitFor = (type, timeout = 12000) => new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('Timed out waiting for ' + type + '; received ' + JSON.stringify(messages))), timeout);
      const onMessage = raw => {
        const message = JSON.parse(raw.toString());
        messages.push(message);
        if (message.type === 'error') { clearTimeout(timer); ws.off('message', onMessage); reject(new Error(message.message)); }
        if (message.type === type) { clearTimeout(timer); ws.off('message', onMessage); resolve(message); }
      };
      ws.on('message', onMessage);
    });
    await new Promise((resolve, reject) => { ws.once('open', resolve); ws.once('error', reject); });
    const ready = waitFor('ready');
    ws.send(JSON.stringify({ type: 'start', config: { mode: 'human', humanColor: 'black', initialMs: 0, incrementMs: 0, searchMode: 'depth', depth: 1, hashMb: 16, moveOverheadMs: 0, threads: 2 }, engineStarts: true, sideToMove: 'white' }));
    const started = await ready;
    assert.equal(started.engineCount, 1);
    assert.match(started.engineName, /server-side/);
    assert.ok(started.threadsPerEngine >= 1 && started.threadsPerEngine <= 2);
    assert.equal(started.totalThreads, started.threadsPerEngine);
    assert.ok(started.threadsPerEngine <= started.serverCapacity);
    const move = await waitFor('bestmove');
    assert.match(move.uci, /^[a-h][1-8][a-h][1-8][qrbn]?$/);

    const engineReady = waitFor('ready');
    ws.send(JSON.stringify({ type: 'start', config: { mode: 'engine', initialMs: 0, incrementMs: 0, searchMode: 'depth', depth: 1, hashMb: 16, moveOverheadMs: 0, threads: 'auto' }, sideToMove: 'white' }));
    const engineMatch = await engineReady;
    assert.equal(engineMatch.engineCount, 2);
    assert.equal(engineMatch.totalThreads, engineMatch.threadsPerEngine * 2);
    const whiteMove = await waitFor('bestmove');
    assert.match(whiteMove.uci, /^[a-h][1-8][a-h][1-8][qrbn]?$/);
    const blackMovePromise = waitFor('bestmove');
    ws.send(JSON.stringify({ type: 'engineMove', uci: whiteMove.uci, color: 'white', clocks: { wtime: 0, btime: 0 } }));
    const blackMove = await blackMovePromise;
    assert.match(blackMove.uci, /^[a-h][1-8][a-h][1-8][qrbn]?$/);
  } finally {
    ws.close();
    await new Promise(resolve => setTimeout(resolve, 100));
    server.closeAllConnections();
    await new Promise(resolve => server.close(resolve));
  }
});
