import {mkdtempSync,cpSync,writeFileSync,readFileSync,rmSync,mkdirSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {execFileSync} from 'node:child_process'
import {generateKeyPairSync} from 'node:crypto'
import assert from 'node:assert/strict'
import test from 'node:test'

test('publisher rehearses a trusted bump, rejects a fork, skips a duplicate',()=>{
  const dir=mkdtempSync(join(tmpdir(),'questhud-test-'))
  try {
    for(const f of ['scripts/publish.mjs','scripts/release-version.mjs','.github/workflows/checks.yml',
        'package.json','package-lock.json','src-tauri/tauri.conf.json','src-tauri/Cargo.toml','src-tauri/Cargo.lock'])
      cpSync(f,join(dir,f))
    mkdirSync(join(dir,'src-tauri/src'))
    const {publicKey, privateKey}=generateKeyPairSync('ed25519')
    writeFileSync(join(dir,'src-tauri/src/release.pub'),publicKey.export({format:'der',type:'spki'}).subarray(-32))
    const v=JSON.parse(readFileSync('package.json')).version
    const mock=String.raw`
      import cp from 'node:child_process'
      import {syncBuiltinESMExports} from 'node:module'
      import {readFileSync,writeFileSync,mkdirSync} from 'node:fs'
      import {join} from 'node:path'
      const repo='AmirXeno/task-tracker-', v=process.env.TEST_VERSION
      let published
      cp.execFileSync=(cmd,args)=>{
        if(cmd.endsWith('powershell.exe'))return Buffer.from(process.env.TEST_KEY)
        const [action,p]=args, dest=args[args.indexOf('-D')+1]
        if(action==='api'){
          const route=p.slice(('repos/'+repo+'/').length)
          if(route.startsWith('contents/')){
            const [file,ref]=route.slice(9).split('?ref=')
            return JSON.stringify({content:(ref==='parent'?Buffer.from('{"version":"0.0.0"}'):readFileSync(file)).toString('base64')})
          }
          const data={
            'releases/latest':{tag_name:process.env.DUP?'v'+v:'v0.0.0'},
            'actions/artifacts?per_page=100':{artifacts:[{name:'questhud-windows-v'+v,workflow_run:{head_branch:'main',id:1,head_sha:'merged'}}]},
            'actions/runs/1':{id:1,head_sha:'merged',event:'push',head_branch:'main',head_repository:{full_name:process.env.FORK?'fork':repo},
              path:'.github/workflows/checks.yml',conclusion:'success',status:'completed',actor:{login:'AmirXeno'}},
            'commits/merged/pulls':[{base:{repo:{full_name:repo},ref:'main'},number:1,merged_at:'today',merge_commit_sha:'merged'}],
            'pulls/1':{merged_by:{login:'AmirXeno'}},'commits/merged':{parents:[{sha:'parent'}]},
            ['git/matching-refs/tags/v'+v]:[],['git/ref/tags/v'+v]:{object:{sha:'merged'}}
          }
          if(!(route in data)) throw Error(route)
          return JSON.stringify(data[route])
        }
        if(action==='run' && p==='download')return writeFileSync(join(dest,'questhud-next.exe'),'MZtest')
        if(action==='release' && p==='create'){
          if(args[2]!=='v'+v || args[args.indexOf('--target')+1]!=='merged')throw Error('wrong release')
          published=args.slice(3,5).map(f=>readFileSync(f))
          return
        }
        if(action==='release' && p==='download'){
          mkdirSync(dest)
          published.forEach((b,i)=>writeFileSync(join(dest,'QuestHUD-Next.exe'+(i?'.sig':'')),b))
          return
        }
        throw Error('unexpected command')
      }
      syncBuiltinESMExports()
`
    writeFileSync(join(dir,'fake.mjs'),mock)
    const run=extra=>execFileSync(process.execPath,['--import','./fake.mjs','scripts/publish.mjs','--publish'],
      {cwd:dir,encoding:'utf8',env:{TEMP:dir,TMP:dir,TMPDIR:dir,SystemRoot:process.env.SystemRoot||'C:/Windows',TEST_VERSION:v,
        TEST_KEY:privateKey.export({type:'pkcs8',format:'der'}).toString('base64'),...extra}})
    assert.match(run({}),/Verified v/)
    assert.match(run({DUP:'1'}),/candidates  \(0\)/)
    assert.throws(()=>run({FORK:'1'}),e=>e.stdout.includes('Untrusted'))
  } finally {rmSync(dir,{recursive:true,force:true})}
})
