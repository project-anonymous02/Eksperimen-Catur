'use strict';
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto'),{spawn}=require('node:child_process');
const ROOT=__dirname,PUBLIC=path.join(ROOT,'public'),REPO=path.resolve(ROOT,'..');
const ENGINE=process.env.ENGINE_BIN||path.join(REPO,'rust-engine','target','release',process.platform==='win32'?'stockfish-19-lite-rust.exe':'stockfish-19-lite-rust');
const PORT=Number(process.env.PORT||4173);
const SERVER_CPU_THREADS=Math.max(1,Math.min(8,require('node:os').availableParallelism()));
const MIME={'.html':'text/html; charset=utf-8','.css':'text/css; charset=utf-8','.js':'text/javascript; charset=utf-8','.json':'application/json; charset=utf-8','.svg':'image/svg+xml'};
function frame(text){const data=Buffer.from(text);let head;if(data.length<126)head=Buffer.from([0x81,data.length]);else if(data.length<65536){head=Buffer.alloc(4);head[0]=0x81;head[1]=126;head.writeUInt16BE(data.length,2);}else{head=Buffer.alloc(10);head[0]=0x81;head[1]=127;head.writeBigUInt64BE(BigInt(data.length),2);}return Buffer.concat([head,data]);}
function parseFrames(buffer){const messages=[];let offset=0;while(buffer.length-offset>=2){const first=buffer[offset],second=buffer[offset+1],opcode=first&15;let length=second&127,cursor=offset+2;if(length===126){if(buffer.length-cursor<2)break;length=buffer.readUInt16BE(cursor);cursor+=2;}else if(length===127){if(buffer.length-cursor<8)break;const big=buffer.readBigUInt64BE(cursor);if(big>BigInt(Number.MAX_SAFE_INTEGER))throw Error('Frame too large');length=Number(big);cursor+=8;}const masked=!!(second&128);if(masked&&buffer.length-cursor<4)break;const mask=masked?buffer.subarray(cursor,cursor+4):null;if(masked)cursor+=4;if(buffer.length-cursor<length)break;const payload=Buffer.from(buffer.subarray(cursor,cursor+length));if(mask)for(let i=0;i<payload.length;i++)payload[i]^=mask[i&3];offset=cursor+length;if(opcode===8)messages.push({close:true});else if(opcode===1)messages.push({text:payload.toString('utf8')});}return{messages,remaining:buffer.subarray(offset)};}
function parseInfoLine(line){if(!line.startsWith('info '))return null;const pick=(key)=>{const m=line.match(new RegExp('(?:^| )'+key+' (-?[0-9]+)(?: |$)'));return m?Number(m[1]):undefined;};const pv=line.match(/(?:^| )pv (.+)$/);return{depth:pick('depth'),nodes:pick('nodes'),nps:pick('nps'),score:pick('cp')??(pick('mate')!==undefined?'M'+pick('mate'):undefined),pv:pv?pv[1].split(' ').slice(0,8):[]};}
function buildGoCommand(config,clocks,color){if(config.searchMode==='depth')return'go depth '+Math.max(1,Math.min(64,Number(config.depth)||8));if(config.searchMode==='movetime'){const sideTime=color==='black'?clocks.btime:clocks.wtime;const remaining=Math.max(10,Math.floor((sideTime||config.initialMs||60000)-Math.max(0,Number(config.moveOverheadMs)||0)));return'go movetime '+Math.min(60000,Math.max(10,Math.min(Number(config.moveTimeMs)||1000,remaining)));}if(!config.initialMs)return'go depth 12';return'go wtime '+Math.max(1,Math.floor(clocks.wtime))+' btime '+Math.max(1,Math.floor(clocks.btime))+' winc '+Math.max(0,Math.floor(clocks.winc||0))+' binc '+Math.max(0,Math.floor(clocks.binc||0));}
class UciEngine{
 constructor(onLine,onExit){this.onLine=onLine;this.onExit=onExit;this.buffer='';this.readyResolve=null;this.ready=new Promise(resolve=>this.readyResolve=resolve);this.process=spawn(ENGINE,[],{cwd:REPO,stdio:['pipe','pipe','pipe']});this.process.stdout.setEncoding('utf8');this.process.stdout.on('data',chunk=>{this.buffer+=chunk;const lines=this.buffer.split(/\\r?\\n/);this.buffer=lines.pop()||'';for(const line of lines){if(line==='uciok')this.write('isready');else if(line==='readyok')this.readyResolve();this.onLine(line);}});this.process.stderr.on('data',chunk=>this.onLine('stderr '+String(chunk).trim()));this.process.on('error',error=>{this.onLine('error '+error.message);this.readyResolve();});this.process.on('exit',code=>this.onExit(code));this.write('uci');}
 write(command){if(this.process&&!this.process.killed)this.process.stdin.write(command+'\\n');}
 configure(config){this.write('setoption name Hash value '+Math.max(1,Math.min(2048,Number(config.hashMb)||32)));this.write('setoption name Move Overhead value '+Math.max(0,Math.min(5000,Number(config.moveOverheadMs)||30)));this.write('setoption name Threads value '+Math.max(1,Math.min(8,Number(config.threads)||1)));}
 position(fen,moves){this.write((fen?'position fen '+fen:'position startpos')+(moves.length?' moves '+moves.join(' '):''));}
 go(config,clocks,color){this.write(buildGoCommand(config,clocks,color));}
 stop(){this.write('stop');}
 close(){if(this.process&&!this.process.killed){this.write('quit');this.process.kill();}}
}
function createSocket(socket){
 let incoming=Buffer.alloc(0),closed=false,game=null;
 const send=data=>{if(!closed)socket.write(frame(JSON.stringify(data)));};
 const cleanup=()=>{if(closed)return;closed=true;if(game)game.engines.forEach(engine=>engine.close());};
 socket.on('data',chunk=>{incoming=Buffer.concat([incoming,chunk]);let parsed;try{parsed=parseFrames(incoming);}catch{socket.destroy();return;}incoming=parsed.remaining;for(const packet of parsed.messages){if(packet.close){cleanup();socket.end();return;}let message;try{message=JSON.parse(packet.text);}catch{send({type:'error',message:'Pesan tidak valid.'});continue;}handle(message);}});
 socket.on('close',cleanup);socket.on('error',cleanup);socket.on('end',cleanup);
 async function handle(message){
  if(message.type==='start'){
   if(game)game.engines.forEach(engine=>engine.close());
   if(!fs.existsSync(ENGINE)){send({type:'error',message:'Binary Rust belum ditemukan. Jalankan: cargo build --release --manifest-path rust-engine/Cargo.toml'});return;}
   const config=message.config||{},mode=config.mode==='engine'?'engine':'human';
   game={config,mode,paused:false,humanColor:config.humanColor==='black'?'black':'white',moves:[],startFen:message.startFen||null,engineStarts:Boolean(message.engineStarts),startSide:message.sideToMove==='black'?'black':'white',clocks:{wtime:config.initialMs,btime:config.initialMs,winc:config.incrementMs,binc:config.incrementMs},engines:[],busy:false};
   const count=mode==='engine'?2:1;
   const maxThreadsPerEngine=Math.max(1,Math.floor(SERVER_CPU_THREADS/count));
   const requestedThreads=config.threads===undefined||config.threads===null||config.threads==='auto'?maxThreadsPerEngine:Math.max(1,Math.min(8,Number(config.threads)||maxThreadsPerEngine));
   const threads=Math.min(requestedThreads,maxThreadsPerEngine);
   game.config={...config,threads};
   for(let i=0;i<count;i++){const color=mode==='engine'?(i===0?'white':'black'):(game.humanColor==='white'?'black':'white');game.engines.push(new UciEngine(line=>onEngineLine(i,color,line),code=>send({type:'engineExit',code})));}
   await Promise.all(game.engines.map(engine=>engine.ready));if(!game)return;
   game.engines.forEach(engine=>engine.configure(game.config));
   send({type:'ready',mode,engineCount:count,threadsPerEngine:threads,totalThreads:threads*count,serverCapacity:SERVER_CPU_THREADS,engineName:'Stockfish 19 Lite · Rust (experimental, server-side)'});
   if(mode==='engine')requestEngineMove(message.sideToMove==='black'?'black':'white');else if(message.engineStarts)requestEngineMove('white');
  }else if(message.type==='humanMove'&&game&&game.mode==='human'&&!game.busy){
   if(validUci(message.uci)){game.moves.push(message.uci);game.clocks=normalizeClocks(message.clocks,game.clocks);game.engines[0].position(game.startFen,game.moves);requestEngineMove(game.humanColor==='white'?'black':'white');}
  }else if(message.type==='engineMove'&&game&&game.mode==='engine'&&!game.busy){
   if(validUci(message.uci)){game.moves.push(message.uci);game.clocks=normalizeClocks(message.clocks,game.clocks);game.engines.forEach(engine=>engine.position(game.startFen,game.moves));requestEngineMove(message.color==='white'?'black':'white');}
  }else if(message.type==='stop'&&game){game.paused=true;game.engines.forEach(engine=>engine.stop());game.busy=false;send({type:'stopped'});}
  else if(message.type==='reset'&&game){const current=game;current.paused=true;current.engines.forEach(engine=>engine.close());current.engines=[];current.moves=[];current.busy=false;current.clocks={wtime:current.config.initialMs,btime:current.config.initialMs,winc:current.config.incrementMs,binc:current.config.incrementMs};const count=current.mode==='engine'?2:1;for(let i=0;i<count;i++){const color=current.mode==='engine'?(i===0?'white':'black'):(current.humanColor==='white'?'black':'white');current.engines.push(new UciEngine(line=>onEngineLine(i,color,line),code=>send({type:'engineExit',code})));}await Promise.all(current.engines.map(engine=>engine.ready));if(game!==current)return;current.engines.forEach(engine=>engine.configure(current.config));current.paused=false;send({type:'reset'});if(current.mode==='engine')requestEngineMove(current.startSide);else if(current.engineStarts)requestEngineMove(current.startSide);}
 }
 function validUci(uci){return typeof uci==='string'&&/^[a-h][1-8][a-h][1-8][qrbn]?$/.test(uci);}
 function normalizeClocks(value,fallback){if(!value)return fallback;return{wtime:Math.max(1,Number.isFinite(Number(value.wtime))?Number(value.wtime):fallback.wtime),btime:Math.max(1,Number.isFinite(Number(value.btime))?Number(value.btime):fallback.btime),winc:fallback.winc,binc:fallback.binc};}
 function onEngineLine(index,color,line){
  if(!game)return;
  if(line.startsWith('info ')){const info=parseInfoLine(line);if(info)send({type:'info',color,info});}
  if(line.startsWith('bestmove ')){const uci=line.split(/\\s+/)[1];game.busy=false;if(!validUci(uci)){send({type:'finished',reason:'No legal move'});return;}if(game.mode==='human')game.moves.push(uci);send({type:'bestmove',color,uci});}
  if(line.startsWith('error '))send({type:'error',message:line.slice(6)});
 }
 function requestEngineMove(color){if(!game||game.busy)return;const index=game.mode==='engine'?(color==='white'?0:1):0,engine=game.engines[index];if(!engine)return;game.busy=true;engine.position(game.startFen,game.moves);engine.go(game.config,game.clocks,color);send({type:'thinking',color});}
}
const server=http.createServer((req,res)=>{let pathname;try{pathname=decodeURIComponent(new URL(req.url,'http://localhost').pathname);}catch{res.writeHead(400);res.end('Bad request');return;}const relative=pathname==='/'?'index.html':pathname.slice(1),file=path.resolve(PUBLIC,relative);if(!file.startsWith(PUBLIC+path.sep)&&file!==path.join(PUBLIC,'index.html')){res.writeHead(403);res.end('Forbidden');return;}fs.readFile(file,(error,data)=>{if(error){res.writeHead(404,{'Content-Type':'text/plain; charset=utf-8'});res.end('Not found');return;}res.writeHead(200,{'Content-Type':MIME[path.extname(file)]||'application/octet-stream','Cache-Control':'no-store'});res.end(data);});});
server.on('upgrade',(req,socket)=>{let originHost='';try{originHost=new URL(req.headers.origin||'').hostname;}catch{}if(!['localhost','127.0.0.1'].includes(originHost)||!['/engine','/api/engine'].includes(req.url)||!req.headers['sec-websocket-key']){socket.destroy();return;}const accept=crypto.createHash('sha1').update(req.headers['sec-websocket-key']+'258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');socket.write(['HTTP/1.1 101 Switching Protocols','Upgrade: websocket','Connection: Upgrade','Sec-WebSocket-Accept: '+accept,'\r\n'].join('\r\n'));createSocket(socket);});
if(require.main===module)server.listen(PORT,'127.0.0.1',()=>console.log('Engine Chess: http://localhost:'+PORT));
module.exports={buildGoCommand,parseInfoLine,parseFrames,frame,server};
