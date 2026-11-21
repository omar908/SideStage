// Disposable local browser sources. No external requests or user files.
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(process.argv[2] || 'target/liveness-data');
fs.mkdirSync(root, {recursive:true});
const clients = new Map();
let streams = 0;
const html = (kind) => `<!doctype html><html><head><meta charset="utf-8"><title>[Liveness] ${kind}</title><style>body{font:24px system-ui;background:#101820;color:white;margin:25px}h1{font-size:30px}progress,video,canvas{width:min(650px,95%)}button{font:inherit;padding:12px}#value{font:48px monospace;color:#80ffb0}</style></head><body><h1>${kind}</h1><p>Disposable local test source — no personal data.</p><div id="value">Preparing...</div><progress id="progress" max="100" value="0"></progress><p id="state"></p>${kind==='Video'?'<button id="start">Generate and play local test video</button><br><canvas id="canvas" width="640" height="360"></canvas><video id="video" width="640" height="360" muted loop controls></video>':''}<script>
let bytes=0, frame=0, playing=false;
const value=document.getElementById('value'), progress=document.getElementById('progress'), state=document.getElementById('state');
const video=document.getElementById('video');
const sample=()=>({kind:${JSON.stringify(kind)},bytes,frame,playing,videoTime:video?.currentTime||0,visibility:document.visibilityState,at:Date.now()});
setInterval(()=>{state.textContent='Visibility: '+document.visibilityState+' | '+new Date().toLocaleTimeString();fetch('/telemetry',{method:'POST',body:JSON.stringify(sample())}).catch(()=>{});},1000);
if(${JSON.stringify(kind)}==='Transfer'){
(async()=>{const response=await fetch('/stream');const reader=response.body.getReader();while(true){const r=await reader.read();if(r.done)break;bytes+=r.value.length;value.textContent=(bytes/1048576).toFixed(2)+' MiB received';progress.value=(bytes/65536)%100;}value.textContent+=' (finished)';})().catch(e=>value.textContent=e.message);
}else{
value.textContent='Click Generate to prepare a real looping video';
document.getElementById('start').onclick=()=>{
 document.getElementById('start').disabled=true;
 const canvas=document.getElementById('canvas'),ctx=canvas.getContext('2d');
 const stream=canvas.captureStream(10),chunks=[];
 const recorder=new MediaRecorder(stream,{mimeType:'video/webm'});
 const draw=setInterval(()=>{frame++;ctx.fillStyle='hsl('+(frame*12%360)+' 70% 35%)';ctx.fillRect(0,0,640,360);ctx.fillStyle='white';ctx.font='bold 66px monospace';ctx.fillText('FRAME '+frame,30,150);ctx.fillRect(30,220,(frame%50)*11,35);},100);
 recorder.ondataavailable=e=>{if(e.data.size)chunks.push(e.data);};
 recorder.onstop=async()=>{clearInterval(draw);stream.getTracks().forEach(t=>t.stop());canvas.hidden=true;video.src=URL.createObjectURL(new Blob(chunks,{type:'video/webm'}));await video.play();playing=true;document.getElementById('start').hidden=true;};
 recorder.start();setTimeout(()=>recorder.stop(),5500);
};
setInterval(()=>{if(playing){value.textContent='Video '+video.currentTime.toFixed(2)+' seconds';progress.value=Number.isFinite(video.duration)?video.currentTime/video.duration*100:0;}},200);
}
</script></body></html>`;
const server=http.createServer((req,res)=>{
 if(req.url==='/transfer'||req.url==='/video'){res.writeHead(200,{'Content-Type':'text/html','Cache-Control':'no-store'});res.end(html(req.url==='/video'?'Video':'Transfer'));return;}
 if(req.url==='/telemetry'&&req.method==='POST'){
  let body='';req.on('data',b=>{body+=b;if(body.length>4096)req.destroy();});req.on('end',()=>{try{const s=JSON.parse(body);if(!['Transfer','Video'].includes(s.kind))throw Error();clients.set(s.kind,s);fs.appendFileSync(path.join(root,'browser-telemetry.jsonl'),JSON.stringify({...s,receivedAt:Date.now()})+'\n');res.writeHead(204);res.end();}catch{res.writeHead(400);res.end();}});return;
 }
 if(req.url==='/stats'){res.writeHead(200,{'Content-Type':'application/json'});res.end(JSON.stringify({streams,clients:[...clients.values()]}));return;}
 if(req.url==='/stream'){
  streams++;res.writeHead(200,{'Content-Type':'application/octet-stream','Cache-Control':'no-store'});
  const block=Buffer.alloc(65536,0x41);let count=0;let waiting=false;
  const timer=setInterval(()=>{if(waiting)return;waiting=!res.write(block);if(++count>=3600){clearInterval(timer);res.end();}},250);
  res.on('drain',()=>waiting=false);res.on('close',()=>clearInterval(timer));return;
 }
 res.writeHead(404);res.end('Use /transfer or /video');
});
server.listen(43178,'127.0.0.1',()=>console.log('Local fixtures: http://127.0.0.1:43178/transfer and /video'));
process.on('SIGTERM',()=>{server.close();process.exit(0);});
