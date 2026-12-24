import {execFileSync} from 'node:child_process'
import {createHash, createPrivateKey, createPublicKey, sign, verify} from 'node:crypto'
import {appendFileSync, mkdtempSync, readFileSync, writeFileSync, rmSync, readdirSync, renameSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {compare, version} from './release-version.mjs'

const root = fileURLToPath(new URL('../',import.meta.url))
process.chdir(root)
const repo = 'AmirXeno/task-tracker-'
const workflow = '.github/workflows/checks.yml'
const exe = 'QuestHUD-Next.exe'
const pub = readFileSync('src-tauri/src/release.pub')
const mode = process.argv[2]
const log = msg => {
  const line = new Date().toISOString()+' '+msg+'\n'
  console.log(line.trim())
  if (mode === '--publish') appendFileSync('publisher.log',line)
}
function gh(...args) {
  return execFileSync(process.env.QUESTHUD_GH || 'gh.exe',args,{encoding:'utf8',windowsHide:true,timeout:300000,
    env:{...process.env,GH_PROMPT_DISABLED:'1',GH_HOST:'github.com'}})
}
const api = p => JSON.parse(gh('api','repos/'+repo+'/'+p))
const read = (sha,file) => Buffer.from(api('contents/'+file+'?ref='+sha).content,'base64')
const hash = data => createHash('sha256').update(data).digest('hex')
const check = (ok,msg) => {if(!ok) throw Error(msg)}
const message = (v,bytes) => Buffer.from('QuestHUD-Next/windows-x64/v'+v+'\n'+hash(bytes))
const key = createPublicKey({type:'spki',format:'der',key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),pub])})

function signed(v,bytes) {
  // Read only the fixed DPAPI file. No repository code or artifact is executed.
  const ps = String.raw`$ErrorActionPreference='Stop'
  $s=ConvertTo-SecureString (Get-Content -Raw (Join-Path $HOME '.questhud-release\ed25519.dpapi'))
  [Console]::Write([Net.NetworkCredential]::new('', $s).Password)`
  const secret = execFileSync(join(process.env.SystemRoot,'System32/WindowsPowerShell/v1.0/powershell.exe'),
    ['-NoProfile','-NonInteractive','-Command',ps],{windowsHide:true,env:{...process.env,PSModulePath:join(process.env.SystemRoot,'System32/WindowsPowerShell/v1.0/Modules')}})
  const der = Buffer.from(secret.toString().trim(),'base64')
  secret.fill(0)
  try {
    const sig = sign(null,message(v,bytes),createPrivateKey({key:der,format:'der',type:'pkcs8'}))
    check(verify(null,message(v,bytes),key,sig),'Signing identity mismatch')
    return sig
  } finally { der.fill(0) }
}

function inspect(v,sha) {
  const prs = api('commits/'+sha+'/pulls')
  const pr = prs.find(p=>p.base.repo.full_name===repo && p.base.ref==='main' && p.merged_at && p.merge_commit_sha===sha)
  check(pr && api('pulls/'+pr.number).merged_by?.login==='AmirXeno','Expected owner-merged main PR')
  const normalize = s => s.toString().replaceAll('\r\n','\n')
  check(normalize(read(sha,workflow))===normalize(readFileSync(workflow)),'Review new workflow before reinstalling publisher')
  check(pub.equals(read(sha,'src-tauri/src/release.pub')),'Release key changed')
  check(version(f=>read(sha,f).toString())===v,'Artifact version mismatch')
  const parent = api('commits/'+sha).parents[0].sha
  check(compare(v,JSON.parse(read(parent,'package.json')).version)>0,'No version bump')
}

function verifyPublished(v,sha,dir) {
  const tag = 'v'+v
  check(api('git/ref/tags/'+tag).object.sha===sha,'Unexpected tag target')
  gh('release','download',tag,'-R',repo,'-D',dir,'-p',exe,'-p',exe+'.sig')
  const bytes = readFileSync(join(dir,exe))
  check(verify(null,message(v,bytes),key,readFileSync(join(dir,exe+'.sig'))),'Invalid public signature')
  return bytes
}

function publish(a,v,dir) {
  const run = api('actions/runs/'+a.workflow_run.id)
  const sha = run.head_sha
  if(run.status !== 'completed' || run.conclusion !== 'success') return false
  check(run.event==='push' && run.head_branch==='main' && run.head_repository.full_name===repo &&
    run.path===workflow && run.conclusion==='success' && run.status==='completed' &&
    sha===a.workflow_run.head_sha && run.actor.login==='AmirXeno','Untrusted or incomplete build')
  inspect(v,sha)
  const tag = 'v'+v
  gh('run','download',String(run.id),'-R',repo,'-n',a.name,'-D',dir)
  check(readdirSync(dir).join() === 'questhud-next.exe','Unexpected artifact layout')
  const file = join(dir,exe)
  renameSync(join(dir,'questhud-next.exe'),file)
  const bytes = readFileSync(file)
  check(bytes.length<=150*1024*1024 && bytes.toString('ascii',0,2)==='MZ','Invalid executable')
  writeFileSync(file+'.sig',signed(v,bytes))
  check(compare(v,api('releases/latest').tag_name.slice(1))>0,'Release already superseded')
  check(!api('git/matching-refs/tags/'+tag).some(r=>r.ref==='refs/tags/'+tag),'Existing tag requires inspection')
  gh('release','create',tag,file,file+'.sig','-R',repo,'--target',sha,'--latest','--generate-notes',
    '--title','QuestHUD Next '+tag+' for Windows x64')
  check(verifyPublished(v,sha,join(dir,'public')).equals(bytes),'Published bytes differ')
  log('Verified '+tag+' '+sha+' '+hash(bytes))
  return true
}

function main(dir) {
  const latest = api('releases/latest')
  const v = latest.tag_name.slice(1)
  check(latest.tag_name==='v'+v && compare(v,v)===0,'Invalid latest tag')
  if(mode==='--verify') {
    const bytes = verifyPublished(v,api('git/ref/tags/v'+v).object.sha,dir)
    check(signed(v,bytes).equals(readFileSync(join(dir,exe+'.sig'))),'Local signer differs')
    log('Verified local signer against public v'+v+' '+hash(bytes))
    return
  }
  check(mode==='--publish' || mode==='--preview','Specify --preview, --verify or --publish')
  const items = api('actions/artifacts?per_page=100').artifacts
  const queue = items.filter(a=>!a.expired && a.workflow_run?.head_branch==='main' &&
    /^questhud-windows-v\d+\.\d+\.\d+$/.test(a.name) && compare(a.name.split('-v')[1],v)>0)
    .sort((a,b)=>a.id-b.id)
  log('Latest v'+v+', candidates '+queue.map(a=>a.name).join(',')+' ('+queue.length+')')
  if(mode==='--publish') for(const item of queue) {
    if(publish(item,item.name.split('-v')[1],dir)) break
  }
}
const dir = mkdtempSync(join(tmpdir(),'questhud-publish-'))
try {main(dir)} catch(error) {
  log('ERROR '+error.message.split('\n')[0])
  process.exitCode = 1
} finally {rmSync(dir,{recursive:true,force:true})}
