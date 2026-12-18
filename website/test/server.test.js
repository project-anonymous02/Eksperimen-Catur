const test=require('node:test');
const assert=require('node:assert/strict');
const net=require('node:net');
const {buildGoCommand,parseInfoLine,parseFrames,frame,server}=require('../server');
test('adaptive mode passes both clocks and increments to UCI',()=>{assert.equal(buildGoCommand({searchMode:'clock',initialMs:300000},{wtime:2500,btime:800,winc:100,binc:100}),'go wtime 2500 btime 800 winc 100 binc 100');});
test('fixed time is capped by the side-to-move clock and overhead',()=>{assert.equal(buildGoCommand({searchMode:'movetime',moveTimeMs:3000,moveOverheadMs:100},{wtime:900,btime:700,winc:0,binc:0},'black'),'go movetime 600');});
test('fixed depth is clamped',()=>{assert.equal(buildGoCommand({searchMode:'depth',depth:99},{}),'go depth 64');});
test('unlimited clock mode still has a finite safe search depth',()=>{assert.equal(buildGoCommand({searchMode:'clock',initialMs:0},{}),'go depth 12');});
test('UCI telemetry parser extracts metrics and PV',()=>{assert.deepEqual(parseInfoLine('info depth 9 seldepth 12 score cp 34 nodes 12345 nps 67890 pv e2e4 e7e5 g1f3'),{depth:9,nodes:12345,nps:67890,score:34,pv:['e2e4','e7e5','g1f3']});assert.equal(parseInfoLine('bestmove e2e4'),null);});
test('WebSocket parser unmasks a browser text frame',()=>{const payload=Buffer.from('{"type":"stop"}'),mask=Buffer.from([1,2,3,4]),masked=Buffer.from(payload);for(let i=0;i<masked.length;i++)masked[i]^=mask[i&3];const parsed=parseFrames(Buffer.concat([Buffer.from([0x81,0x80|payload.length]),mask,masked]));assert.equal(parsed.messages[0].text,'{"type":"stop"}');assert.equal(parsed.remaining.length,0);});
test('server text frame is valid unmasked JSON payload',()=>{const out=frame('{"ok":true}');assert.equal(out[0],0x81);assert.equal(out.subarray(2).toString(),'{"ok":true}');});

