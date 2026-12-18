'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const ROOT = path.resolve(__dirname, '..');
const PUBLIC = path.join(__dirname, 'public');
const PORT = Number(process.env.PORT || 4173);
const MIME = { '.html': 'text/html; charset=utf-8', '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.json': 'application/json; charset=utf-8', '.svg': 'image/svg+xml' };

function resolvePublicPath(pathname) {
  const relative = pathname === '/' ? 'index.html' : decodeURIComponent(pathname).slice(1);
  const file = path.resolve(PUBLIC, relative);
  return file === PUBLIC || file.startsWith(PUBLIC + path.sep) ? file : null;
}

async function startServer(port = PORT) {
  const { default: server } = await import(pathToFileURL(path.join(ROOT, 'api', 'engine.js')).href);
  server.on('request', (req, res) => {
    let pathname;
    try { pathname = new URL(req.url, 'http://localhost').pathname; }
    catch { res.writeHead(400); res.end('Bad request'); return; }
    let file;
    try { file = resolvePublicPath(pathname); }
    catch { res.writeHead(400); res.end('Bad request'); return; }
    if (!file) { res.writeHead(403); res.end('Forbidden'); return; }
    fs.readFile(file, (error, data) => {
      if (error) { res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' }); res.end('Not found'); return; }
      res.writeHead(200, { 'Content-Type': MIME[path.extname(file)] || 'application/octet-stream', 'Cache-Control': 'no-store' });
      res.end(data);
    });
  });
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(port, '127.0.0.1', () => {
      server.removeListener('error', reject);
      console.log('Engine Chess + Stockfish 19 Lite WASM: http://localhost:' + port);
      resolve(server);
    });
  });
}

if (require.main === module) startServer().catch(error => { console.error(error); process.exitCode = 1; });
module.exports = { resolvePublicPath, startServer };
