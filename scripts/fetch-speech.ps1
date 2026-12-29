# Fetches libspeech (speech.cpp) for Windows x64 into vendor\speech.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
$version = "0.20.3"
$name = "speech-$version-windows-x64-vulkan.zip"
$base = "https://github.com/nyosegawa/speech.cpp/releases/download/v$version"
New-Item -ItemType Directory -Force vendor | Out-Null
$zip = "vendor\$name"
Invoke-WebRequest "$base/$name" -OutFile $zip
# Saved to a file: PowerShell 7 returns a release asset's body as bytes, not text.
Invoke-WebRequest "$base/SHA256SUMS" -OutFile vendor\SHA256SUMS
$expected = (Select-String -Path vendor\SHA256SUMS -SimpleMatch $name).Line -replace "\s.*", ""
if (-not $expected) { throw "$name is not in SHA256SUMS" }
$actual = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
if ($actual -ne $expected) { throw "SHA-256 mismatch: $actual" }
if (Test-Path vendor\speech) { Remove-Item -Recurse vendor\speech }
Expand-Archive $zip vendor\speech
Write-Host "vendor\speech ready"
