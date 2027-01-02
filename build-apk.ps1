# Local Android APK Builder for ChivalryChess (requires Node.js 20+, JDK 17+, and Android SDK)
$ErrorActionPreference = 'Stop'

Write-Host "Checking prerequisites..." -ForegroundColor Cyan
if (-not (Get-Command node -ErrorAction SilentlyContinue)) {
    Write-Host "Node.js not found. Install via: scoop install nodejs-lts" -ForegroundColor Red
    exit 1
}
if (-not (Get-Command java -ErrorAction SilentlyContinue)) {
    Write-Host "Java JDK 17 not found. Install via: scoop bucket add java; scoop install temurin17-jdk" -ForegroundColor Red
    exit 1
}
if (-not $env:ANDROID_HOME -and -not (Test-Path "$env:LOCALAPPDATA\Android\Sdk")) {
    Write-Host "Android SDK not found. Install Android Studio or Android Command Line Tools, or push to GitHub to build via .github/workflows/build-apk.yml!" -ForegroundColor Yellow
    exit 1
}
if (-not $env:ANDROID_HOME) {
    $env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
}

Write-Host "Installing Capacitor dependencies..." -ForegroundColor Cyan
npm install

Write-Host "Bundling web assets into www/..." -ForegroundColor Cyan
npm run prepare:www

if (-not (Test-Path ".\android")) {
    Write-Host "Generating Android native project..." -ForegroundColor Cyan
    npx cap add android
} else {
    npx cap sync android
}

Write-Host "Building Android APK via Gradle..." -ForegroundColor Cyan
Push-Location ".\android"
try {
    .\gradlew.bat assembleDebug
} finally {
    Pop-Location
}

$apk = ".\android\app\build\outputs\apk\debug\app-debug.apk"
if (Test-Path $apk) {
    Copy-Item $apk ".\ChivalryChess-debug.apk" -Force
    Write-Host "SUCCESS! APK generated at: $((Resolve-Path '.\ChivalryChess-debug.apk').Path)" -ForegroundColor Green
}
