# Run with PowerShell 7 from the repository root, under the Windows release account.
param([switch]$Initialize, [string]$Executable)
$ErrorActionPreference = 'Stop'
$folder = Join-Path $HOME '.questhud-release'
$key = Join-Path $folder 'ed25519.dpapi'
$public = 'src-tauri/src/release.pub'
if ($Initialize) {
    if ((Test-Path $key) -or (Test-Path $public)) { throw 'Signing identity already exists' }
    $pair = node -e '
      const { publicKey, privateKey } = require("node:crypto").generateKeyPairSync("ed25519");
      console.log(JSON.stringify({
        priv: privateKey.export({format:"der",type:"pkcs8"}).toString("base64"),
        pub: publicKey.export({format:"der",type:"spki"}).subarray(-32).toString("base64")
      }))' | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Key generation failed' }
    New-Item -ItemType Directory -Force $folder | Out-Null
    ConvertTo-SecureString $pair.priv -AsPlainText -Force | ConvertFrom-SecureString | Set-Content -NoNewline $key
    [IO.File]::WriteAllBytes((Join-Path $PWD $public), [Convert]::FromBase64String($pair.pub))
    return
}
if (!$Executable) { throw 'Specify -Executable' }
ConvertTo-SecureString (Get-Content $key -Raw) | ConvertFrom-SecureString -AsPlainText | node -e '
  const fs = require("node:fs"), crypto = require("node:crypto");
  const key = crypto.createPrivateKey({key:Buffer.from(fs.readFileSync(0,"utf8").trim(),"base64"),format:"der",type:"pkcs8"});
  const pub = crypto.createPublicKey(key);
  if (!pub.export({format:"der",type:"spki"}).subarray(-32).equals(fs.readFileSync("src-tauri/src/release.pub"))) throw Error("Wrong signing key");
  const version = require("./src-tauri/tauri.conf.json").version;
  const file = process.argv[1];
  const hash = crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
  const message = Buffer.from("QuestHUD-Next/windows-x64/v"+version+"\n"+hash);
  const sig = crypto.sign(null,message,key);
  if (!crypto.verify(null,message,pub,sig)) throw Error("Invalid signature");
  fs.writeFileSync(file+".sig",sig);
  console.log(version,hash);
' $Executable
if ($LASTEXITCODE -ne 0) { throw 'Signing failed' }
