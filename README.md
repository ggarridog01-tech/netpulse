# NetPulse

Monitor visual ligero de latencia y ping ICMP en tiempo real para IPs publicas y dominios, construido en Rust con `egui`.

## Descarga e instalacion rapida

### Windows (PowerShell - 1 comando)
Abre PowerShell y ejecuta esta linea para descargar la ultima version en tu Escritorio y abrirla automaticamente:

```powershell
$u = "https://github.com/ggarridog01-tech/netpulse/releases/latest/download/netpulse-windows-x64.exe"; $d = Join-Path ([Environment]::GetFolderPath('Desktop')) "NetPulse.exe"; irm $u -OutFile $d; Start-Process $d
```