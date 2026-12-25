import { execFileSync } from 'node:child_process'
import { readFileSync, appendFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

export function compare(a, b) {
  const valid = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/
  if (![a,b].every(v => typeof v === 'string' && valid.test(v)))
    throw Error('Expected stable X.Y.Z versions')
  for (let i=0; i<3; i++) {
    const d = BigInt(a.split('.')[i]) - BigInt(b.split('.')[i])
    if (d) return d > 0 ? 1 : -1
  }
  return 0
}

export function version(read) {
  const json = file => JSON.parse(read(file))
  const lock = json('package-lock.json')
  const v = json('package.json').version
  const versions = [lock.version, lock.packages[''].version, json('src-tauri/tauri.conf.json').version,
    read('src-tauri/Cargo.toml').split('[features]')[0].match(/^version\s*=\s*"([^"]+)"/m)?.[1],
    read('src-tauri/Cargo.lock').match(/^name = "questhud-next"\r?\nversion = "([^"]+)"/m)?.[1]]
  if (versions.some(n => compare(n,v))) throw Error('Inconsistent release versions')
  return v
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const current = version(file => readFileSync(file,'utf8'))
  const previous = JSON.parse(execFileSync('git',['show',(process.env.PREVIOUS_MAIN || 'HEAD^1')+':package.json'])).version
  const delta = compare(current, previous)
  if (delta < 0) throw Error('Version decreased')
  console.log(previous, '->', current)
  if (process.env.GITHUB_OUTPUT)
    appendFileSync(process.env.GITHUB_OUTPUT, 'version='+current+'\nbump='+(delta>0)+'\n')
}
