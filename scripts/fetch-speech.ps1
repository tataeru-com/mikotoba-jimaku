# Fetches libspeech (speech.cpp) for Windows x64 into vendor\speech.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
$version = "0.20.3"
$name = "speech-$version-windows-x64-vulkan.zip"
$base = "https://github.com/nyosegawa/speech.cpp/releases/download/v$version"
New-Item -ItemType Directory -Force vendor | Out-Null
$zip = "vendor\$name"
Invoke-WebRequest "$base/$name" -OutFile $zip
$expected = ((Invoke-WebRequest "$base/SHA256SUMS").Content -split "`n" | Where-Object { $_ -match $name }) -replace "\s.*", ""
$actual = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
if ($actual -ne $expected) { throw "SHA-256 mismatch: $actual" }
if (Test-Path vendor\speech) { Remove-Item -Recurse vendor\speech }
Expand-Archive $zip vendor\speech
Write-Host "vendor\speech ready"
