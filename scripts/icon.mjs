import {PNG} from 'pngjs'
import fs from 'node:fs'
const img=new PNG({width:128,height:128})
for(let y=0;y<128;y++) for(let x=0;x<128;x++){
 const d=4*(y*128+x),u=x+(y-64)*.28
 const mark=[42,64,86].some((v,i)=>Math.abs(u-v)<8&&y> [53,28,40][i]&&y<95)
 img.data.set(mark?[209,190,255,255]:[49,39,99,Math.hypot(Math.max(0,Math.abs(x-64)-38),Math.max(0,Math.abs(y-64)-38))<26?255:0],d)
}
const png=PNG.sync.write(img),hdr=Buffer.alloc(22)
hdr.set([0,0,1,0,1,0,128,128,0,0,1,0,32,0]);hdr.writeUInt32LE(png.length,14);hdr.writeUInt32LE(22,18)
fs.mkdirSync('src-tauri/icons',{recursive:true})
fs.writeFileSync('src-tauri/icons/icon.png',png);fs.writeFileSync('src-tauri/icons/icon.ico',Buffer.concat([hdr,png]))
