# Đóng gói bản release KhoaLume thành một file cài đặt duy nhất: dist\KhoaLume-Setup.exe
# Cách dùng: powershell -File tools\package.ps1
param([switch]$Unsigned)
$ErrorActionPreference = 'Stop'

function Protect-KhoaLumeBinary([string]$file) {
    Write-Host "Ký và đóng dấu thời gian DigiCert cho $file"
    & $tool sign /s My /sha1 $thumb /fd SHA256 /d KhoaLume /tr http://timestamp.digicert.com /td SHA256 $file
    if ($LASTEXITCODE -ne 0) { throw 'Ký hoặc đóng dấu thời gian thất bại.' }
    & $tool verify /pa /tw /v $file
    if ($LASTEXITCODE -ne 0) { throw 'SignTool không xác minh được chữ ký hoặc dấu thời gian.' }
    $signature = Get-AuthenticodeSignature -FilePath $file
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $thumb -or
        !$signature.TimeStamperCertificate -or $signature.TimeStamperCertificate.Subject -notmatch 'DigiCert') {
        throw "Chữ ký hoặc dấu thời gian không đúng yêu cầu. $($signature.StatusMessage)"
    }
}

$root = Split-Path $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }

Push-Location $root
$oldExe = $env:KHOALUME_EXE
$oldClean = $env:KHOALUME_CLEAN_EXE
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
$outputs = 'khoalume.exe','khoalume-clean.exe','KhoaLume-Setup.exe','SHA256.txt'
$completed = $false
$stage = $null
try {
    $target = [IO.Path]::GetFullPath($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($target))
    if (-not $Unsigned) {
        $thumb = '5BCE260C814FB5A171F693FAAE28DA1012B5C172'
        $cert = Get-Item "Cert:\CurrentUser\My\$thumb" -ErrorAction SilentlyContinue
        if (!$cert -or !$cert.HasPrivateKey -or $cert.Subject -cne 'CN=Cao Đăng Khoa' -or
            $cert.NotBefore -gt (Get-Date) -or $cert.NotAfter -le (Get-Date)) {
            throw "Thiếu chứng thư ký mã Cao Đăng Khoa còn hạn và khóa riêng trong CurrentUser\My ($thumb)."
        }
        $sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
        $tool = Get-ChildItem "$sdk\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
            Where-Object { $_.Directory.Parent.Name -match '^\d+(\.\d+){3}$' } |
            Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
            Select-Object -First 1 -ExpandProperty FullName
        if (!$tool) { throw 'Không tìm thấy SignTool x64 trong Windows SDK.' }
    }
    # Không để đường dẫn máy dựng, có tên người dùng Windows, nằm trong file chạy.
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$root=khoalume", "--remap-path-prefix=$(rustc --print sysroot)=rust") -join [char]0x1f

    Write-Host '1/2 Dựng bản release khoalume và khoalume-clean...'
    cargo build --locked --release -j 3 -p khoalume -p khoalume-clean
    if ($LASTEXITCODE -ne 0) {
        throw "Dựng khoalume / khoalume-clean thất bại (mã $LASTEXITCODE)"
    }

    $khoalumeExe = Join-Path $target 'release\khoalume.exe'
    $cleanExe = Join-Path $target 'release\khoalume-clean.exe'
    if (-not (Test-Path $khoalumeExe)) { throw "Không thấy $khoalumeExe" }
    if (-not (Test-Path $cleanExe)) { throw "Không thấy $cleanExe" }

    $outDir = Join-Path $root 'dist'
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $out = Join-Path $outDir 'KhoaLume-Setup.exe'
    $stage = Join-Path $outDir ('.package-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage | Out-Null
    # Ký trên bản sao để không thay đổi các tệp trong bộ nhớ đệm của Cargo.
    Copy-Item -LiteralPath $khoalumeExe,$cleanExe -Destination $stage
    $khoalumeExe = Join-Path $stage 'khoalume.exe'
    $cleanExe = Join-Path $stage 'khoalume-clean.exe'
    if (-not $Unsigned) {
        Protect-KhoaLumeBinary $khoalumeExe
        Protect-KhoaLumeBinary $cleanExe
    }
    $env:KHOALUME_EXE = $khoalumeExe
    $env:KHOALUME_CLEAN_EXE = $cleanExe

    Write-Host '2/2 Dựng khoalume-setup...'
    cargo build --locked --release -j 3 -p khoalume-setup
    if ($LASTEXITCODE -ne 0) {
        throw "Dựng khoalume-setup thất bại (mã $LASTEXITCODE)"
    }

    $setupExe = Join-Path $target 'release\khoalume-setup.exe'
    if (-not (Test-Path $setupExe)) { throw "Không thấy $setupExe" }

    $candidate = Join-Path $stage 'KhoaLume-Setup.exe'
    Copy-Item $setupExe $candidate
    if ($Unsigned) {
        Write-Warning 'Đã chọn -Unsigned. Bộ cài này không được ký.'
    } else {
        Protect-KhoaLumeBinary $candidate
    }
    node (Join-Path $PSScriptRoot 'check-package.mjs') $candidate $stage
    if ($LASTEXITCODE -ne 0) { throw 'Bộ cài không chứa đúng các tệp đã kiểm tra.' }

    $sha = (Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash
    Set-Content -LiteralPath (Join-Path $stage 'SHA256.txt') -Value $sha -Encoding ascii
    $published = [Collections.Generic.Stack[string]]::new()
    try {
        foreach ($name in $outputs) {
            $source = Join-Path $stage $name
            $dest = Join-Path $outDir $name
            if (Test-Path -LiteralPath $dest) {
                [IO.File]::Replace($source, $dest, (Join-Path $stage "$name.bak"))
            } else {
                [IO.File]::Move($source, $dest)
            }
            $published.Push($name)
        }
    } catch {
        while ($published.Count) {
            $name = $published.Pop()
            $backup = Join-Path $stage "$name.bak"
            $dest = Join-Path $outDir $name
            if (Test-Path -LiteralPath $backup) {
                [IO.File]::Replace($backup, $dest, (Join-Path $stage $name))
            } else {
                [IO.File]::Move($dest, (Join-Path $stage $name))
            }
        }
        throw
    }
    $completed = $true

    $info = Get-Item $out
    $mb = [Math]::Round($info.Length / 1MB, 2)

    Write-Host ''
    Write-Host "File:    $out"
    Write-Host "Cỡ file: $mb MB ($($info.Length) byte)"
    Write-Host "SHA-256: $sha"
} finally {
    if ($stage -and (Test-Path -LiteralPath $stage)) {
        foreach ($name in $outputs) {
            if ($completed) {
                Remove-Item -LiteralPath (Join-Path $stage "$name.bak") -Force -ErrorAction SilentlyContinue
            }
            Remove-Item -LiteralPath (Join-Path $stage $name) -Force -ErrorAction SilentlyContinue
        }
        if (!(Get-ChildItem -LiteralPath $stage -Force)) { [IO.Directory]::Delete($stage) }
    }
    if ($null -eq $oldExe) { Remove-Item Env:KHOALUME_EXE -ErrorAction SilentlyContinue } else { $env:KHOALUME_EXE = $oldExe }
    if ($null -eq $oldClean) { Remove-Item Env:KHOALUME_CLEAN_EXE -ErrorAction SilentlyContinue } else { $env:KHOALUME_CLEAN_EXE = $oldClean }
    if ($null -eq $oldFlags) { Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue } else { $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags }
    Pop-Location
}
