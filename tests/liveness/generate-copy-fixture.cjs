// Optional filesystem-only workload generator; it does not open or control apps.
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const root = path.resolve('target/liveness-data');
const source = path.join(root, 'CopySource');
if (fs.existsSync(source)) throw Error('CopySource already exists; refusing to overwrite it');
fs.mkdirSync(source, {recursive:true});
const block = Buffer.alloc(4096, 0x53);
for (let group=0; group<120; group++) {
  const directory=path.join(source,'group-'+String(group).padStart(3,'0'));
  fs.mkdirSync(directory);
  for (let i=0;i<500;i++) fs.writeFileSync(path.join(directory,'sample-'+String(i).padStart(4,'0')+'.bin'),block);
}
const dest=fs.mkdtempSync(path.join(os.tmpdir(),'StagePreviewCopy-'));
const fixture={source,dest,files:60000,bytes:60000*4096};
fs.writeFileSync(path.join(root,'copy-fixture.json'),JSON.stringify(fixture,null,2));
console.log(JSON.stringify(fixture,null,2));
console.log('Copy only the CopySource folder into the empty destination using Explorer.');
