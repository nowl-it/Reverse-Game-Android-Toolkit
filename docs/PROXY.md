# MITM Proxy & Traffic Analysis Guide

## 📚 Overview

The GameForge Toolkit includes a powerful MITM (Man-in-the-Middle) proxy system that intercepts, decrypts, and stores all HTTP/HTTPS traffic between the game client and server. This enables debugging, API analysis, and encrypted payload inspection.

AES keys and API headers are configured **per game profile**, allowing you to work with multiple games simultaneously.

### Core Features

- **MITM TLS Decryption**: Automatically decrypts HTTPS traffic using self-signed certificates.
- **Traffic Analysis**: View, filter, and inspect captured requests and responses.
- **Resend Requests**: Replay requests with timing analysis.
- **Per-Profile Decryption**: AES keys configured per game profile (no `.env` needed).

---

## ⚡ Quick Reference

### Tauri Commands

| Command                      | Description                            |
| ---------------------------- | -------------------------------------- |
| `proxy_start(config)`        | Start proxy server                     |
| `proxy_stop()`               | Stop proxy server                      |
| `proxy_get_status()`         | Get server status (running, port, etc) |
| `proxy_get_requests(filter)` | Get captured traffic                   |
| `proxy_clear_requests()`     | Clear all captured traffic             |
| `proxy_resend_request(...)`  | Replay a specific request              |
| `proxy_get_cert_path()`      | Get CA certificate file path           |
| `proxy_get_stats()`          | Get traffic statistics                 |
| `decrypt_hex(ciphertext)`    | Decrypt hex-encoded AES payload        |
| `decrypt_base64(ciphertext)` | Decrypt base64-encoded AES payload     |

### Common Tasks

#### 1. Capture Traffic

1. Start proxy in app (navigate to `/proxy`).
2. Configure device proxy to your IP and port.
3. Install CA Certificate: `http://<YOUR_IP>:<PORT>/cert`.
4. Open game; captured traffic appears in the proxy dashboard.

---

## 🛠️ Setup Guide

### 1. Install CA Certificate

**Android:**

1. Start proxy.
2. Visit `http://<YOUR_IP>:<PORT>/cert` on device.
3. Download `gameforge-toolkit-ca.crt`.
4. **Settings** → **Security** → **Install from storage** → Select certificate.

**iOS:**

1. Download cert as above.
2. **Settings** → **Profile Downloaded** → **Install**.
3. **Settings** → **General** → **About** → **Certificate Trust Settings** → Enable trust for "GameForge Toolkit CA".

### 2. Configure Proxy

**Android:**

- **Settings** → **Wi-Fi** → Modify Network.
- **Proxy**: Manual.
- **Hostname**: Your PC's IP (e.g., `192.168.1.100`).
- **Port**: The port configured in the app.

**iOS:**

- **Settings** → **Wi-Fi** → (i) Icon → **Configure Proxy**.
- **Manual** → Server: IP, Port: configured port.

---

## 🔍 Decryption

### How It Works

The proxy can decrypt AES-128-ECB encrypted API responses using the active game profile's AES key.

1. **Hex Decryption**: Tries to decrypt hex-encoded strings.
2. **Base64 Fallback**: Tries base64 if hex fails.
3. **Plaintext**: Parses as JSON if not encrypted.

### Configuration

AES keys are set **per game profile** in the profile wizard or editor. No environment variables needed.

---

## ⚙️ Technical Architecture

### Traffic Flow

```mermaid
sequenceDiagram
    participant Client as Game Client
    participant Proxy as GameForge Proxy
    participant Server as Game Server

    Client->>Proxy: CONNECT server:443
    Proxy-->>Client: 200 Connection Established
    Client->>Proxy: TLS Handshake (Fake Cert)
    Note over Proxy: Decrypts Request
    Proxy->>Proxy: Log Request to SQLite
    Proxy->>Server: TLS Handshake (Real Cert)
    Proxy->>Server: Forward Request
    Server-->>Proxy: Encrypted Response
    Note over Proxy: Logs Response
    Proxy-->>Client: Re-encrypt & Forward
```

### Backend Implementation (`src-tauri/src/proxy/`)

| File              | Purpose                                                                                  |
| ----------------- | ---------------------------------------------------------------------------------------- |
| `server_v2.rs`    | TCP connections, TLS wrapping, request forwarding. Uses `SO_REUSEADDR` for fast restarts |
| `cert_manager.rs` | On-the-fly self-signed certificates per intercepted domain                               |
| `storage.rs`      | SQLite database with WAL mode for high-performance logging                               |
| `mod.rs`          | Public API, types, filter options                                                        |

### Security

- **CA Key**: Stored locally in app data dir. Never committed.
- **Certificates**: Generated per-domain, valid for 1 year. Root CA valid for 10 years.
- **Isolation**: Proxy only listens on specified port; all data stored locally.

---

## ❓ Troubleshooting

### Certificate Not Trusted

- **Symptom**: Connection errors or "Certificate error" in browser.
- **Fix**: Reinstall CA cert. On iOS, ensure "Certificate Trust Settings" is enabled.

### No Traffic Appearing

- **Check**:
    - Firewall allowing proxy port? (`sudo ufw allow <PORT>`)
    - Device and PC on same Wi-Fi?
    - Proxy IP correct on device?

### "Too Many Open Files"

- **Fix**: Run `ulimit -n 65535` before starting the app (Linux/macOS).

### Decryption Fails

- **Check**: Is the AES key configured correctly in the active game profile?
- **Verify**: Is the response actually encrypted? (Some error responses are plaintext JSON).
