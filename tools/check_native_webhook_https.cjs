const fs=require('node:fs'),path=require('node:path'),https=require('node:https'),cp=require('node:child_process'),crypto=require('node:crypto'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'..'),dir=path.join(root,'.local','webhook-https',crypto.randomUUID());fs.mkdirSync(dir,{recursive:true});
if(process.platform==='win32'){const owner=cp.execFileSync('whoami').toString().trim();cp.execFileSync('icacls',[dir,'/inheritance:r','/grant:r',owner+':(OI)(CI)F','SYSTEM:(OI)(CI)F']);}
const openssl=args=>cp.execFileSync('openssl',args,{stdio:'ignore'});
openssl(['req','-x509','-newkey','rsa:2048','-nodes','-keyout',path.join(dir,'ca.key'),'-out',path.join(dir,'ca.crt'),'-days','1','-subj','/CN=Azums isolated test CA','-addext','basicConstraints=critical,CA:TRUE']);
openssl(['req','-newkey','rsa:2048','-nodes','-keyout',path.join(dir,'key'),'-out',path.join(dir,'server.csr'),'-subj','/CN=localhost']);
fs.writeFileSync(path.join(dir,'leaf.ext'),'basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost\n');
openssl(['x509','-req','-in',path.join(dir,'server.csr'),'-CA',path.join(dir,'ca.crt'),'-CAkey',path.join(dir,'ca.key'),'-CAcreateserial','-out',path.join(dir,'cert'),'-days','1','-extfile',path.join(dir,'leaf.ext')]);
(async()=>{
 const {verifyWebhook}=await import('../sdk/typescript/dist/webhooks.js');const {DatabaseSync}=require('node:sqlite'),db=new DatabaseSync(path.join(dir,'receiver.db'));
 db.exec('CREATE TABLE events(id TEXT PRIMARY KEY,body BLOB NOT NULL); CREATE TABLE effects(value INTEGER NOT NULL); INSERT INTO effects VALUES(0)');
 let received=0,redirected=0;const key=Buffer.alloc(32,7),secret='whsec_'+key.toString('base64');
 const server=https.createServer({key:fs.readFileSync(path.join(dir,'key')),cert:fs.readFileSync(path.join(dir,'cert'))},async(req,res)=>{
  const chunks=[];for await(const chunk of req)chunks.push(chunk);const body=Buffer.concat(chunks);
  if(!await verifyWebhook({secret,eventId:req.headers['webhook-id'],timestamp:req.headers['webhook-timestamp'],signature:req.headers['webhook-signature'],body,now:100})){res.writeHead(401);res.end();return;}
  if(req.url==='/redirect'){res.writeHead(302,{Location:'/forbidden'});res.end();return;}
  if(req.url==='/forbidden'){redirected++;res.end();return;}
  received++;db.exec('BEGIN');try{const insert=db.prepare('INSERT OR IGNORE INTO events VALUES(?,?)').run(req.headers['webhook-id'],body);if(insert.changes)db.exec('UPDATE effects SET value=value+1');db.exec('COMMIT');}catch(e){db.exec('ROLLBACK');throw e;}
  if(received===1){setTimeout(()=>res.destroy(),1500);return;}res.writeHead(200);res.end();
 });
 server.on('tlsClientError',()=>{});await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
 const body=Buffer.from('{"amount_raw":"9007199254740993","decimals":6}\n'),stamp='v1,'+crypto.createHmac('sha256',key).update('11111111-1111-4111-8111-111111111111.100.').update(body).digest('base64');
 try{
  const env={...process.env,AZUMS_WEBHOOK_TEST_URL:`https://localhost:${server.address().port}`,AZUMS_WEBHOOK_TEST_CERT:path.join(dir,'ca.crt'),AZUMS_WEBHOOK_TEST_STAMP:stamp};
  const log=fs.openSync(path.join(dir,'test.log'),'w');const child=cp.spawn('cargo',['test','-p','azums-providers','--locked','--offline','--','--ignored','--exact','webhook::tests::isolated_https'],{cwd:root,env,stdio:['ignore',log,log]});
  const code=await new Promise(resolve=>child.once('exit',resolve));fs.closeSync(log);if(code!==0){process.stdout.write(fs.readFileSync(path.join(dir,'test.log')));console.log(JSON.stringify({received,redirected}));throw Error('Wire test failed');}
  assert.equal(received,2);assert.equal(redirected,0);assert.equal(db.prepare('SELECT value FROM effects').get().value,1);
  assert.equal(Buffer.from(db.prepare('SELECT body FROM events').get().body).toString(),body.toString());
  const report={status:'PASS',scope:'ISOLATED_HTTPS_WIRE',checks:['real TLS verification','timeout after receiver commit','duplicate delivery produces one SQLite effect','raw amount preserved','invalid signature rejected','redirect not followed'],provider_requests:0};fs.writeFileSync(path.join(dir,'validation.json'),JSON.stringify(report,null,2));console.log(JSON.stringify(report));
 }finally{await new Promise(resolve=>server.close(resolve));db.close();}
})().catch(e=>{console.error(e.message);process.exitCode=1});
