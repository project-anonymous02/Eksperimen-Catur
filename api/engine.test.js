import test from 'node:test';
import assert from 'node:assert/strict';
import WebSocket from 'ws';
import server from './engine.js';

test('Vercel WebSocket function launches the Rust UCI engine and returns a legal move', async () => {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const port = server.address().port;
  const ws = new WebSocket('ws://127.0.0.1:' + port);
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
    ws.send(JSON.stringify({ type: 'start', config: { mode: 'human', humanColor: 'black', initialMs: 0, incrementMs: 0, searchMode: 'depth', depth: 1, hashMb: 16, moveOverheadMs: 0 }, engineStarts: true, sideToMove: 'white' }));
    const started = await ready;
    assert.equal(started.engineCount, 1);
    assert.match(started.engineName, /Rust/);
    const move = await waitFor('bestmove');
    assert.match(move.uci, /^[a-h][1-8][a-h][1-8][qrbn]?$/);
  } finally {
    ws.close();
    await new Promise(resolve => setTimeout(resolve, 100));
    server.closeAllConnections();
    await new Promise(resolve => server.close(resolve));
  }
});
