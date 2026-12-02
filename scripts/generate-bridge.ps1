# SONAR — FRB v2 Code Generation Script
# Regenerates Dart and Rust FFI glue from src/bridge/api.rs

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

Write-Host "=== Regenerating Flutter Rust Bridge Bindings ===" -ForegroundColor Cyan
flutter_rust_bridge_codegen generate --config-file "$repoRoot/flutter_rust_bridge.yaml"
Write-Host "Bridge generation complete." -ForegroundColor Green