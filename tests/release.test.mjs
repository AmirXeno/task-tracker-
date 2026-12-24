import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {compare, version} from '../scripts/release-version.mjs'

test('stable releases compare numerically and reject ambiguous tags', () => {
  assert.equal(compare('0.10.0','0.9.9'),1)
  assert.equal(compare('0.9.9','0.10.0'),-1)
  assert.equal(compare('1.0.0','1.0.0'),0)
  for(const s of ['1.2','01.2.3','1.2.3-beta','v1.2.3','1.2.3+4'])
    assert.throws(()=>compare(s,'0.1.0'))
})
test('all packaged versions agree', () => {
  const read = f => readFileSync(f,'utf8')
  version(read)
  assert.throws(()=>version(f=>f.endsWith('Cargo.toml') ? 'version="999.0.0"' : read(f)))
})
