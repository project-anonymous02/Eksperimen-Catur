const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const { resolvePublicPath } = require('../server');

test('root path resolves to the website index', () => {
  assert.equal(resolvePublicPath('/'), path.resolve(__dirname, '../public/index.html'));
});

test('static assets resolve inside the public directory', () => {
  assert.equal(resolvePublicPath('/app.js'), path.resolve(__dirname, '../public/app.js'));
});

test('path traversal is rejected', () => {
  assert.equal(resolvePublicPath('/%2e%2e/api/engine.js'), null);
  assert.equal(resolvePublicPath('/../../package.json'), null);
});
