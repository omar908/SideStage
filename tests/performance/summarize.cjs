const fs=require('fs'),path=require('path');
if(!process.argv[2])throw Error('Usage: node tests/performance/summarize.cjs ABSOLUTE_OR_RELATIVE_RUN_DIRECTORY');
const root=path.resolve(process.argv[2]);
const cases=fs.readFileSync(path.join(root,'summary.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
const context=JSON.parse(fs.readFileSync(path.join(root,'context.json'),'utf8'));
const offset=context.TimeZoneOffsetMinutes;
if(!Number.isFinite(offset))throw Error('Missing host timezone offset in context');
const sign=offset>=0?'+':'-';const abs=Math.abs(offset);
const zone=sign+String(Math.floor(abs/60)).padStart(2,'0')+':'+String(abs%60).padStart(2,'0');
const boardPath=path.join(root,'nvidia-board.csv');
const board=fs.existsSync(boardPath)?fs.readFileSync(boardPath,'utf8').split('\n').slice(0,-1).flatMap(line=>{
 const f=line.split(',').map(s=>s.trim());if(f.length!==6)return[];
 const time=Date.parse(f[0].replaceAll('/','-').replace(' ','T')+zone);
 const values=f.slice(1).map(Number);return Number.isFinite(time)&&values.every(Number.isFinite)?[{time,gpu:values[0],watts:values[1],clock:values[2],memory:values[4]}]:[];
}):[];
const mean=(rows,key)=>rows.length?rows.reduce((a,r)=>a+r[key],0)/rows.length:null;
for(const c of cases){
 const ready=JSON.parse(fs.readFileSync(path.join(root,c.Case,'ready.json'),'utf8'));
 const steadyPath=path.join(root,c.Case,'steady.json');
 const steady=fs.existsSync(steadyPath)?JSON.parse(fs.readFileSync(steadyPath,'utf8')):ready;
 if(!ready.sources_only&&!ready.panel_visible)throw Error('Panel not visible: '+c.Case);
 if(ready.backend==='Wgc'){
  if(ready.icons&&!steady.renderer_status.every(s=>s.includes('capture starts when visible')))throw Error('Unexpected icon capture '+c.Case);
  if(!ready.icons){
   const finished=JSON.parse(fs.readFileSync(path.join(root,c.Case,'finished.json'),'utf8'));
   for(let i=0;i<steady.renderer_status.length;i++){
    const first=steady.renderer_status[i].match(/(\d+) samples \/ (\d+) changes/);
    const last=finished.renderer_status[i].match(/(\d+) samples \/ (\d+) changes/);
    if(!first||!last||Number(last[1])<=Number(first[1])||Number(last[2])<=Number(first[2]))throw Error('Capture did not keep changing: '+c.Case);
   }
  }
 }
 const start=fs.statSync(path.join(root,c.Case,'ready.json')).mtimeMs+context.WarmupSeconds*1000;
 const b=board.filter(r=>r.time>=start&&r.time<start+context.SampleSeconds*1000);
 c.BoardSamples=b.length;c.BoardGPU=mean(b,'gpu');c.BoardWatts=mean(b,'watts');c.BoardClock=mean(b,'clock');
 c.TotalCPUPercent=c.AppCPUCorePercent/context.LogicalProcessors;
}
const patterns=[['Idle',/^idle/],['DWM previews (4)',/^dwm-previews-4/],['DWM icons (4)',/^dwm-icons-4/],['WGC previews (4)',/^wgc-previews-4/],['WGC icons (4)',/^wgc-icons-4/],['DWM previews (16)',/^dwm-previews-16/],['DWM icons (16)',/^dwm-icons-16/]];
const groups=patterns.map(([name,regex])=>{const rows=cases.filter(r=>regex.test(r.Case));const result={name,trials:rows.length};for(const k of ['AppCPUCorePercent','TotalCPUPercent','AppPrivateMiB','AppWorkingMiB','AppGPUPercent','DwmGPUPercent','WindowsGraphicsGPUPercent','BusiestSystemEnginePercent','AppHandles','AppThreads'])result[k]=mean(rows,k);return result;}).filter(result=>result.trials>0);
const analysis={context,groups,cases,boardNote:'NVIDIA timestamps interpreted using the recorded host timezone offset. Missing readings are not zero.'};
fs.writeFileSync(path.join(root,'analysis.json'),JSON.stringify(analysis,null,2));
for(const r of groups)console.log(`${r.name}: CPU-one-core=${r.AppCPUCorePercent.toFixed(3)} total=${r.TotalCPUPercent.toFixed(3)} WS=${r.AppWorkingMiB.toFixed(2)} private=${r.AppPrivateMiB.toFixed(2)} appGPU=${r.AppGPUPercent.toFixed(3)} systemGPU=${r.BusiestSystemEnginePercent.toFixed(3)}`);
for(const c of cases.filter(c=>c.BoardSamples>=10))console.log(`BOARD ${c.Case}: n=${c.BoardSamples} gpu=${c.BoardGPU.toFixed(2)} watts=${c.BoardWatts.toFixed(2)} clock=${c.BoardClock.toFixed(0)}`);
