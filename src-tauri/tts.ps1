$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$voice = $synth.GetInstalledVoices() | Where-Object { $_.VoiceInfo.Culture.Name -like 'ja*' } | Select-Object -First 1
if ($null -ne $voice) {
  $synth.SelectVoice($voice.VoiceInfo.Name)
}
$volume = 85
if ($env:BUDDY_TTS_VOLUME -match '^\d+$') {
  $volume = [Math]::Max(0, [Math]::Min(100, [int]$env:BUDDY_TTS_VOLUME))
}
$synth.Volume = $volume
$synth.SetOutputToDefaultAudioDevice()
$reader = New-Object System.IO.StreamReader([Console]::OpenStandardInput(), [System.Text.UTF8Encoding]::new($false))
try {
  while ($null -ne ($line = $reader.ReadLine())) {
    if ($line -eq '<<<END>>>') { break }
    if ($env:BUDDY_TTS_CANCEL -and (Test-Path -LiteralPath $env:BUDDY_TTS_CANCEL)) {
      $synth.SpeakAsyncCancelAll()
      break
    }
    if (-not [string]::IsNullOrWhiteSpace($line)) {
      $synth.Speak($line)
    }
  }
} finally {
  $synth.Dispose()
  $reader.Dispose()
}
