# Fetches the hand-tracking models lumap ships, plus optional offline voice/STT models for the
# AI Companion when -IncludeVoice or -VoiceOnly is requested:
#
#   installer\fetch-models.ps1 -Destination models                  hand-tracking models (default)
#   installer\fetch-models.ps1 -Destination dist\lumap\models       what the installer packs
#   installer\fetch-models.ps1 -Destination models -IncludeVoice    hand models + offline voice models
#   installer\fetch-models.ps1 -Destination models -VoiceOnly       offline voice models only
#   installer\fetch-models.ps1 -ListVoice                           show voice model sizes & SHA-256s
#
# Hand models: Google MediaPipe palm detector and hand landmark model (Apache-2.0) in the ONNX
# conversions published by OpenCV Zoo, each pinned to one revision and verified by SHA-256.
# Hugging Face serves them; when it refuses (it rate-limits shared CI addresses), the same files
# come from OpenCV Zoo's own GitHub repository.
# models\NOTICE.txt carries their origin and licence and is checked before copying.
#
# Optional voice models (MIT / Apache-2.0, downloaded only when asked):
#   - Silero VAD (silero_vad.onnx, ~0.6 MB, MIT)
#   - Moonshine Base English int8 for sherpa-onnx (~239 MB archive, ~274 MB unpacked, MIT / Apache-2.0)
[CmdletBinding()]
param(
    [string]$Destination = "",
    # A folder where the downloads are kept between runs, so a rebuild does not fetch them again.
    [string]$Cache = (Join-Path ([IO.Path]::GetTempPath()) "lumap-models"),
    # Also fetch the optional offline companion voice/STT models into <Destination>\voice.
    [switch]$IncludeVoice,
    # Fetch only the optional offline companion voice/STT models into <Destination>\voice.
    [switch]$VoiceOnly,
    # List optional voice models, sizes, licences and SHA-256 hashes without downloading.
    [switch]$ListVoice
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Models = @(
    @{
        Name     = "palm_detection_mediapipe_2023feb.onnx"
        Repo     = "opencv/palm_detection_mediapipe"
        Revision = "233e619dcea1759bf6de707b9b904fe30881ea55"
        Mirror   = "https://media.githubusercontent.com/media/opencv/opencv_zoo/8de36535ea29e8f9d41e6e3fa5a0df14bab00ec5/models/palm_detection_mediapipe/palm_detection_mediapipe_2023feb.onnx"
        Sha256   = "78ff51c38496b7fc8b8ebdb6cc8c1abb02fa6c38427c6848254cdaba57fcce7c"
    },
    @{
        Name     = "handpose_estimation_mediapipe_2023feb.onnx"
        Repo     = "opencv/handpose_estimation_mediapipe"
        Revision = "4b2a0b446e5cf2f11fb6b2c7251091c035d2c1f7"
        Mirror   = "https://media.githubusercontent.com/media/opencv/opencv_zoo/56cef36ae45e5a6da7eba01a91631f6d7e955da1/models/handpose_estimation_mediapipe/handpose_estimation_mediapipe_2023feb.onnx"
        Sha256   = "db0898ae717b76b075d9bf563af315b29562e11f8df5027a1ef07b02bef6d81c"
    }
)

$VoiceModels = @(
    @{
        Name    = "silero_vad.onnx"
        Label   = "Silero VAD (voice activity detector)"
        Url     = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx"
        Size    = 643854
        Sha256  = "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6"
        Licence = "MIT (snakers4/silero-vad)"
        Archive = $false
    },
    @{
        Name    = "sherpa-onnx-moonshine-base-en-int8.tar.bz2"
        Label   = "Moonshine Base English (int8 ONNX for sherpa-onnx)"
        Url     = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-moonshine-base-en-int8.tar.bz2"
        Size    = 250807309
        Sha256  = "21870cecaa2e44e4e2bf63e02d1072bed183ccd10284871353bd9d24dad14e5e"
        Licence = "MIT (usefulsensors/moonshine); Apache-2.0 packaging (k2-fsa/sherpa-onnx)"
        Archive = $true
        Folder  = "sherpa-onnx-moonshine-base-en-int8"
    }
)

if ($ListVoice) {
    $totalBytes = 0
    foreach ($vm in $VoiceModels) { $totalBytes += $vm.Size }
    $totalMb = [math]::Round($totalBytes / 1MB, 1)
    Write-Host "Optional offline voice models (~$totalMb MB total download):"
    foreach ($vm in $VoiceModels) {
        $mb = [math]::Round($vm.Size / 1MB, 1)
        Write-Host "  - $($vm.Name) ($mb MB, $($vm.Licence))"
        Write-Host "    URL:     $($vm.Url)"
        Write-Host "    SHA-256: $($vm.Sha256)"
    }
    return
}

if ([string]::IsNullOrWhiteSpace($Destination)) {
    throw "-Destination is required unless -ListVoice is passed."
}

$root = Resolve-Path (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "..")
function Get-Hash([string]$Path) { (Get-FileHash -Algorithm SHA256 $Path).Hash.ToLowerInvariant() }

New-Item -ItemType Directory -Force -Path $Cache | Out-Null
New-Item -ItemType Directory -Force -Path $Destination | Out-Null

if (-not $VoiceOnly) {
    $notice = Join-Path $root "models/NOTICE.txt"
    if (-not (Test-Path $notice)) { throw "models\NOTICE.txt is missing; the models do not ship without it." }

    foreach ($model in $Models) {
        $url = "https://huggingface.co/$($model.Repo)/resolve/$($model.Revision)/$($model.Name)"
        foreach ($pin in @($url, $model.Mirror, $model.Sha256)) {
            if (-not (Select-String -Path $notice -SimpleMatch $pin -Quiet)) {
                throw "models\NOTICE.txt does not mention $pin; update it with the pins in this script."
            }
        }

        $cached = Join-Path $Cache "$($model.Revision)-$($model.Name)"
        if (-not (Test-Path $cached) -or (Get-Hash $cached) -ne $model.Sha256) {
            $ProgressPreference = "SilentlyContinue"
            try {
                Write-Host "Downloading $url"
                Invoke-WebRequest -Uri $url -OutFile $cached -UseBasicParsing
            } catch {
                # The type only: the message of a refusal can be a whole web page.
                Write-Host "That failed ($($_.Exception.GetType().Name)). Downloading $($model.Mirror)"
                Invoke-WebRequest -Uri $model.Mirror -OutFile $cached -UseBasicParsing
            }
        }
        $actual = Get-Hash $cached
        if ($actual -ne $model.Sha256) {
            Remove-Item -Force $cached
            throw "$($model.Name) does not match the pinned SHA-256 (expected $($model.Sha256), got $actual). Not shipping it."
        }

        $target = Join-Path $Destination $model.Name
        Copy-Item -Force $cached $target
        if ((Get-Hash $target) -ne $model.Sha256) { throw "$target was not written intact." }
        Write-Host "Model $($model.Name) ($actual)"
    }

    # The notice travels with the models, except when the destination is the repository's own folder.
    if ((Resolve-Path (Split-Path -Parent $notice)).Path -ne (Resolve-Path $Destination).Path) {
        Copy-Item -Force $notice (Join-Path $Destination "NOTICE.txt")
        Copy-Item -Force (Join-Path $root "models\LICENSE-APACHE.txt") (Join-Path $Destination "LICENSE-APACHE.txt")
    }
}

if ($IncludeVoice -or $VoiceOnly) {
    $voiceDest = Join-Path $Destination "voice"
    New-Item -ItemType Directory -Force -Path $voiceDest | Out-Null

    foreach ($vm in $VoiceModels) {
        $cached = Join-Path $Cache "$($vm.Sha256.Substring(0, 12))-$($vm.Name)"
        if (-not (Test-Path $cached) -or (Get-Hash $cached) -ne $vm.Sha256) {
            $mb = [math]::Round($vm.Size / 1MB, 1)
            Write-Host "Downloading $($vm.Name) ($mb MB) from $($vm.Url)"
            $ProgressPreference = "SilentlyContinue"
            Invoke-WebRequest -Uri $vm.Url -OutFile $cached -UseBasicParsing
        }
        $actual = Get-Hash $cached
        if ($actual -ne $vm.Sha256) {
            Remove-Item -Force $cached
            throw "$($vm.Name) does not match the pinned SHA-256 (expected $($vm.Sha256), got $actual). Refusing to install."
        }

        if ($vm.Archive) {
            Write-Host "Unpacking $($vm.Name) into $voiceDest"
            & tar -xjf $cached -C $voiceDest
            if ($LASTEXITCODE -ne 0) { throw "Failed to unpack $($vm.Name) with tar." }
            $folder = Join-Path $voiceDest $vm.Folder
            foreach ($req in @("preprocess.onnx", "encode.int8.onnx", "uncached_decode.int8.onnx", "cached_decode.int8.onnx", "tokens.txt")) {
                if (-not (Test-Path (Join-Path $folder $req))) {
                    throw "Expected voice model file $req missing inside $folder."
                }
            }
        } else {
            $target = Join-Path $voiceDest $vm.Name
            Copy-Item -Force $cached $target
            if ((Get-Hash $target) -ne $vm.Sha256) { throw "$target was not written intact." }
        }
        Write-Host "Voice model $($vm.Name) ($actual)"
    }

    @(
        "lumap optional offline voice models",
        "==================================",
        "",
        "Downloaded on request for local speech-to-text (nothing leaves this computer).",
        "",
        "silero_vad.onnx",
        "  Source:  $($VoiceModels[0].Url)",
        "  SHA-256: $($VoiceModels[0].Sha256)",
        "  Licence: $($VoiceModels[0].Licence)",
        "  Notice:  https://github.com/snakers4/silero-vad/blob/master/LICENSE (MIT License)",
        "           Permission is hereby granted, free of charge, to any person obtaining a copy",
        "           of this software and associated documentation files, subject to copyright notice.",
        "",
        "sherpa-onnx-moonshine-base-en-int8",
        "  Source:  $($VoiceModels[1].Url)",
        "  SHA-256: $($VoiceModels[1].Sha256)",
        "  Licence: $($VoiceModels[1].Licence)",
        "  Notice:  https://github.com/usefulsensors/moonshine/blob/main/LICENSE (MIT License)",
        "           https://github.com/k2-fsa/sherpa-onnx/blob/master/LICENSE (Apache License 2.0)"
    ) | Set-Content -Path (Join-Path $voiceDest "NOTICE.txt") -Encoding utf8
}
