use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use socket2::{Domain, Socket, Type};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tauri::Emitter;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, RwLock};

use rustls_pemfile;
use tokio_rustls::TlsAcceptor;

use crate::proxy::cert_manager::CertificateManager;
use crate::proxy::storage::TrafficStorage;
use crate::proxy::types::{CapturedRequest, ProxyConfig, ProxyStatus};

pub struct ProxyServerV2 {
    config: Arc<RwLock<ProxyConfig>>,
    cert_manager: Arc<CertificateManager>,
    storage: Arc<TrafficStorage>,
    status: Arc<RwLock<ProxyStatus>>,
    app_handle: tauri::AppHandle,
    shutdown_tx: Arc<RwLock<Option<watch::Sender<bool>>>>,
    accept_task: Arc<RwLock<Option<tokio::task::JoinHandle<()>>>>,
}

impl ProxyServerV2 {
    pub fn new(
        cert_manager: Arc<CertificateManager>,
        storage: Arc<TrafficStorage>,
        app_handle: tauri::AppHandle,
    ) -> Self {
        Self {
            config: Arc::new(RwLock::new(ProxyConfig {
                host: "127.0.0.1".to_string(),
                port: 8888,
                enable_https: true,
            })),
            cert_manager,
            storage,
            status: Arc::new(RwLock::new(ProxyStatus {
                running: false,
                port: 8888,
                local_ip: "127.0.0.1".to_string(),
                cert_download_url: String::new(),
            })),
            app_handle,
            shutdown_tx: Arc::new(RwLock::new(None)),
            accept_task: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn start(&self, config: ProxyConfig) -> Result<ProxyStatus, String> {
        // Update config
        *self.config.write().await = config.clone();
        let bind_addr = format!("0.0.0.0:{}", config.port);

        // Create socket with SO_REUSEADDR for immediate port reuse after stop
        let socket_addr: SocketAddr = bind_addr.parse()
            .map_err(|e| format!("Invalid bind address: {}", e))?;

        let socket = Socket::new(Domain::IPV4, Type::STREAM, None)
            .map_err(|e| format!("Failed to create socket: {}", e))?;

        socket.set_reuse_address(true)
            .map_err(|e| format!("Failed to set socket options: {}", e))?;

        socket.bind(&socket_addr.into())
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AddrInUse {
                    format!("Port {} is already in use", config.port)
                } else {
                    format!("Failed to bind to {}: {}", bind_addr, e)
                }
            })?;

        socket.listen(128)
            .map_err(|e| format!("Failed to listen: {}", e))?;

        socket.set_nonblocking(true)
            .map_err(|e| format!("Failed to set non-blocking: {}", e))?;

        let listener = TcpListener::from_std(socket.into())
            .map_err(|e| format!("Failed to create TcpListener: {}", e))?;

        let local_addr = listener
            .local_addr()
            .map_err(|e| format!("Failed to get local addr: {}", e))?;

        let local_ip = Self::get_local_ip();

        {
            let mut status = self.status.write().await;
            status.running = true;
            status.port = local_addr.port();
            status.local_ip = local_ip.clone();
            status.cert_download_url = format!("http://{}:{}/cert", local_ip, local_addr.port());
        }

        println!("[ProxyV2] ========================================");
        println!(
            "[ProxyV2] Proxy listening on {}:{}",
            local_ip,
            local_addr.port()
        );
        println!(
            "[ProxyV2] Configure your device proxy to: {}:{}",
            local_ip,
            local_addr.port()
        );
        println!(
            "[ProxyV2] Certificate download: http://{}:{}/cert",
            local_ip,
            local_addr.port()
        );
        println!("[ProxyV2] ========================================");

        // Create shutdown channel
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        *self.shutdown_tx.write().await = Some(shutdown_tx);

        // Clone Arc refs for the spawned task
        let cert_manager = Arc::clone(&self.cert_manager);
        let storage = Arc::clone(&self.storage);
        let app_handle = self.app_handle.clone();
        let config = Arc::clone(&self.config);

        let accept_handle = tokio::spawn(async move {
            loop {
                tokio::select! {
                    // Check for shutdown signal
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            println!("[ProxyV2] Received shutdown signal, stopping accept loop");
                            break;
                        }
                    }
                    // Accept new connections
                    result = listener.accept() => {
                        match result {
                            Ok((stream, client_addr)) => {
                                println!("[ProxyV2] New connection from {}", client_addr);

                                let cert_manager = Arc::clone(&cert_manager);
                                let storage = Arc::clone(&storage);
                                let app_handle = app_handle.clone();
                                let config = Arc::clone(&config);

                                tokio::spawn(async move {
                                    if let Err(e) = Self::handle_connection(
                                        stream,
                                        client_addr,
                                        cert_manager,
                                        storage,
                                        app_handle,
                                        config,
                                    )
                                    .await
                                    {
                                        eprintln!("[ProxyV2] Connection error: {}", e);
                                    }
                                });
                            }
                            Err(e) => {
                                eprintln!("[ProxyV2] Accept error: {}", e);
                            }
                        }
                    }
                }
            }
            // Listener is dropped here, releasing the port
            drop(listener);
            println!("[ProxyV2] Accept loop terminated, port released");
        });

        // Store task handle for graceful shutdown
        *self.accept_task.write().await = Some(accept_handle);

        Ok(self.status.read().await.clone())
    }

    async fn handle_connection(
        client_stream: TcpStream,
        client_addr: SocketAddr,
        cert_manager: Arc<CertificateManager>,
        storage: Arc<TrafficStorage>,
        app_handle: tauri::AppHandle,
        config: Arc<RwLock<ProxyConfig>>,
    ) -> Result<(), String> {
        // Peek first bytes to determine if CONNECT or regular HTTP
        let mut peek_buf = [0u8; 8];
        client_stream
            .peek(&mut peek_buf)
            .await
            .map_err(|e| format!("Peek failed: {}", e))?;

        let peek_str = String::from_utf8_lossy(&peek_buf);
        println!(
            "[ProxyV2] Peeked data from {}: {:?}",
            client_addr,
            peek_str.chars().take(20).collect::<String>()
        );

        if peek_str.starts_with("CONNECT ") {
            println!("[ProxyV2] Routing to CONNECT handler for {}", client_addr);
            Self::handle_connect(
                client_stream,
                client_addr,
                cert_manager,
                storage,
                app_handle,
                config,
            )
            .await
        } else {
            println!("[ProxyV2] Routing to HTTP handler for {}", client_addr);
            Self::handle_http(client_stream, client_addr, cert_manager, storage, app_handle, config).await
        }
    }

    async fn handle_http(
        client_stream: TcpStream,
        client_addr: SocketAddr,
        cert_manager: Arc<CertificateManager>,
        storage: Arc<TrafficStorage>,
        app_handle: tauri::AppHandle,
        config: Arc<RwLock<ProxyConfig>>,
    ) -> Result<(), String> {
        println!("[ProxyV2] handle_http called for {}", client_addr);
        let io = hyper_util::rt::TokioIo::new(client_stream);

        let cert_manager_clone = Arc::clone(&cert_manager);
        let storage_clone = Arc::clone(&storage);
        let app_handle_clone = app_handle.clone();
        let config_clone = Arc::clone(&config);

        let service = service_fn(move |req: Request<Incoming>| {
            println!(
                "[ProxyV2] Service function invoked: {} {}",
                req.method(),
                req.uri()
            );
            let cert_mgr = Arc::clone(&cert_manager_clone);
            let storage = Arc::clone(&storage_clone);
            let app = app_handle_clone.clone();
            let cfg = Arc::clone(&config_clone);
            async move { Self::handle_http_request(req, cert_mgr, storage, app, cfg).await }
        });

        println!(
            "[ProxyV2] Starting hyper serve_connection for {}",
            client_addr
        );
        if let Err(e) = http1::Builder::new()
            .preserve_header_case(true)
            .title_case_headers(true)
            .serve_connection(io, service)
            .await
        {
            eprintln!("[ProxyV2] HTTP serve error for {}: {}", client_addr, e);
        }
        println!(
            "[ProxyV2] Finished handling HTTP connection for {}",
            client_addr
        );

        Ok(())
    }

    async fn handle_http_request(
        req: Request<Incoming>,
        cert_manager: Arc<CertificateManager>,
        storage: Arc<TrafficStorage>,
        app_handle: tauri::AppHandle,
        _config: Arc<RwLock<ProxyConfig>>,
    ) -> Result<Response<Full<Bytes>>, hyper::Error> {
        println!("[ProxyV2] ======== handle_http_request CALLED ========");
        let method = req.method().clone();
        let uri = req.uri().clone();
        let headers = req.headers().clone();

        println!(
            "[ProxyV2] HTTP {} {} (headers: {})",
            method,
            uri,
            headers.len()
        );

        let path = uri.path();
        
        // Special handling for certificate download endpoint
        if path == "/cert" && method == hyper::Method::GET {
            println!("[ProxyV2] Certificate download request received");
            
            let cert_path = cert_manager.get_ca_cert_path();
            match std::fs::read(&cert_path) {
                Ok(cert_bytes) => {
                    println!("[ProxyV2] Serving CA certificate ({} bytes)", cert_bytes.len());
                    let response = Response::builder()
                        .status(StatusCode::OK)
                        .header("Content-Type", "application/x-x509-ca-cert")
                        .header("Content-Disposition", "attachment; filename=\"rootCA.crt\"")
                        .header("Cache-Control", "public, max-age=3600")
                        .body(Full::new(Bytes::from(cert_bytes)))
                        .expect("Failed to build cert response - this is a bug");
                    return Ok(response);
                }
                Err(e) => {
                    eprintln!("[ProxyV2] Failed to read certificate: {}", e);
                    let response = Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body(Full::new(Bytes::from(format!("Failed to read certificate: {}", e))))
                        .expect("Failed to build error response - this is a bug");
                    return Ok(response);
                }
            }
        }

        // Extract host
        let host = headers
            .get("host")
            .and_then(|h| h.to_str().ok())
            .unwrap_or("unknown");

        // Build target URL
        let scheme = uri.scheme_str().unwrap_or("http");
        let query = uri.query().map(|q| format!("?{}", q)).unwrap_or_default();
        let target_url = format!("{}://{}{}{}", scheme, host, path, query);

        println!(
            "[ProxyV2] Target URL: {} (host: {}, path: {}, query: {})",
            target_url, host, path, query
        );

        // Capture request
        let mut req_headers = HashMap::new();
        for (name, value) in headers.iter() {
            if let Ok(v) = value.to_str() {
                req_headers.insert(name.to_string(), v.to_string());
            }
        }

        // Read body (with implicit size limit from hyper)
        let body_bytes = req
            .into_body()
            .collect()
            .await
            .map(|c| c.to_bytes())
            .unwrap_or_default();

        let request_body = if !body_bytes.is_empty() {
            Some(String::from_utf8_lossy(&body_bytes).to_string())
        } else {
            None
        };

        let captured_req = CapturedRequest {
            id: 0,
            timestamp: chrono::Utc::now().timestamp_millis(),
            method: method.to_string(),
            url: target_url.clone(),
            host: host.to_string(),
            path: format!("{}{}", path, query),
            status: 0,
            request_headers: req_headers.clone(),
            request_body,
            response_headers: HashMap::new(),
            response_body: None,
            content_type: String::new(),
            duration: 0,
            size: 0,
        };

        let request_id = match storage.save_request(&captured_req) {
            Ok(id) => {
                println!("[ProxyV2] ▶ Saved HTTP request #{}: {} {}", id, method, uri);
                id
            }
            Err(e) => {
                eprintln!("[ProxyV2] ✗ Failed to save request: {}", e);
                eprintln!(
                    "[ProxyV2] Request details: {} {} {}",
                    method, uri, target_url
                );
                0
            }
        };
        let start_time = std::time::Instant::now();

        // Forward request using reqwest
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .expect("Failed to build reqwest client - this should never fail");

        let mut forward_req = client.request(
            method.clone().try_into().unwrap_or(reqwest::Method::GET),
            &target_url,
        );

        // Copy headers
        for (name, value) in headers.iter() {
            if name != "host" {
                forward_req = forward_req.header(name.as_str(), value);
            }
        }

        // Add body
        if !body_bytes.is_empty() {
            forward_req = forward_req.body(body_bytes.to_vec());
        }

        match forward_req.send().await {
            Ok(resp) => {
                let status = resp.status();
                let resp_headers = resp.headers().clone();
                let content_type = resp_headers
                    .get("content-type")
                    .and_then(|h| h.to_str().ok())
                    .unwrap_or("")
                    .to_string();

                // Read response body
                let resp_body = resp.bytes().await.unwrap_or_default();
                let duration = start_time.elapsed().as_millis() as i64;

                // Update captured request
                let mut resp_headers_map = HashMap::new();
                for (name, value) in resp_headers.iter() {
                    if let Ok(v) = value.to_str() {
                        resp_headers_map.insert(name.to_string(), v.to_string());
                    }
                }

                // Convert binary response body to hex string for storage
                let response_body_hex = if resp_body.is_empty() {
                    None
                } else {
                    // Store entire response as hex string (no size limit)
                    Some(hex::encode(&resp_body))
                };

                match storage.update_response(
                    request_id,
                    status.as_u16(),
                    &resp_headers_map,
                    response_body_hex,
                    content_type.clone(),
                    duration,
                    resp_body.len() as i64,
                ) {
                    Ok(_) => println!(
                        "[ProxyV2] ✓ Captured HTTP: {} {} -> {} ({} bytes)",
                        method,
                        uri,
                        status,
                        resp_body.len()
                    ),
                    Err(e) => eprintln!("[ProxyV2] ✗ Failed to update response: {}", e),
                }

                // Emit event with full request data
                if let Ok(Some(updated_req)) = storage.get_request_by_id(request_id) {
                    match app_handle.emit("request:captured", updated_req) {
                        Ok(_) => println!("[ProxyV2] ✓ Event emitted for request #{}", request_id),
                        Err(e) => eprintln!("[ProxyV2] ✗ Failed to emit event: {}", e),
                    }
                } else {
                    eprintln!(
                        "[ProxyV2] ✗ Failed to retrieve request #{} for event",
                        request_id
                    );
                }

                // Build response
                let mut response = Response::builder().status(status);

                for (name, value) in resp_headers.iter() {
                    response = response.header(name.as_str(), value);
                }

                Ok(response.body(Full::new(resp_body))
                    .expect("Failed to build response body - this is a bug"))
            }
            Err(e) => {
                eprintln!("[ProxyV2] Forward error: {}", e);
                Ok(Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .body(Full::new(Bytes::from(format!("Proxy error: {}", e))))
                    .expect("Failed to build error response - this is a bug"))
            }
        }
    }

    async fn handle_connect(
        mut client_stream: TcpStream,
        _client_addr: SocketAddr,
        cert_manager: Arc<CertificateManager>,
        storage: Arc<TrafficStorage>,
        app_handle: tauri::AppHandle,
        config: Arc<RwLock<ProxyConfig>>,
    ) -> Result<(), String> {
        // Read CONNECT request
        let mut buffer = Vec::new();
        let mut temp = [0u8; 1024];

        loop {
            let n = client_stream
                .read(&mut temp)
                .await
                .map_err(|e| format!("Read error: {}", e))?;

            if n == 0 {
                return Err("Connection closed".to_string());
            }

            buffer.extend_from_slice(&temp[..n]);

            if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }

            if buffer.len() > 8192 {
                return Err("Request too large".to_string());
            }
        }

        let request_str = String::from_utf8_lossy(&buffer);
        let first_line = request_str.lines().next().ok_or("Empty request")?;

        let parts: Vec<&str> = first_line.split_whitespace().collect();
        if parts.len() < 2 || parts[0] != "CONNECT" {
            return Err("Invalid CONNECT request".to_string());
        }

        let host_port = parts[1];
        let (host, port) = if let Some(pos) = host_port.find(':') {
            (
                host_port[..pos].to_string(),
                host_port[pos + 1..].parse().unwrap_or(443),
            )
        } else {
            (host_port.to_string(), 443)
        };

        println!("[ProxyV2] CONNECT to {}:{}", host, port);

        // Check if should bypass MITM
        if Self::should_bypass_mitm(&host, port) {
            println!("[ProxyV2] Bypassing MITM for {}:{}", host, port);
            return Self::handle_tunnel_passthrough(client_stream, &host, port).await;
        }

        // Send 200 Connection Established
        client_stream
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .map_err(|e| format!("Write response error: {}", e))?;

        // Perform TLS handshake with client
        let cert_data = cert_manager
            .generate_server_cert(&host)
            .map_err(|e| format!("Cert generation failed: {}", e))?;

        let certs = rustls_pemfile::certs(&mut cert_data.cert_pem.as_bytes())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Parse cert error: {}", e))?;

        let key = rustls_pemfile::private_key(&mut cert_data.key_pem.as_bytes())
            .map_err(|e| format!("Parse key error: {}", e))?
            .ok_or("No private key found")?;

        let mut server_config = rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .map_err(|e| format!("TLS config error: {}", e))?;

        server_config.alpn_protocols = vec![b"http/1.1".to_vec()];

        let acceptor = TlsAcceptor::from(Arc::new(server_config));
        let tls_client_stream = acceptor
            .accept(client_stream)
            .await
            .map_err(|e| format!("TLS accept error: {}", e))?;

        println!("[ProxyV2] TLS handshake with client completed for {}", host);

        // Parse HTTP from client and forward with reqwest (no need for target TLS connection)
        Self::handle_https_mitm(tls_client_stream, host.clone(), port, storage, app_handle, config).await
    }

    async fn handle_https_mitm<C>(
        client_stream: C,
        host: String,
        port: u16,
        storage: Arc<TrafficStorage>,
        app_handle: tauri::AppHandle,
        config: Arc<RwLock<ProxyConfig>>,
    ) -> Result<(), String>
    where
        C: AsyncReadExt + AsyncWriteExt + Unpin + Send + 'static,
    {
        println!(
            "[ProxyV2] Setting up HTTP capture for HTTPS tunnel: {}",
            host
        );

        let client_io = hyper_util::rt::TokioIo::new(client_stream);

        let storage_clone = Arc::clone(&storage);
        let app_handle_clone = app_handle.clone();
        let host_clone = host.clone();
        let config_clone = Arc::clone(&config);

        let service = service_fn(move |req: Request<Incoming>| {
            let storage = Arc::clone(&storage_clone);
            let app = app_handle_clone.clone();
            let host = host_clone.clone();
            let cfg = Arc::clone(&config_clone);
            async move { Self::handle_https_proxied_request(req, storage, app, host, port, cfg).await }
        });

        println!("[ProxyV2] Starting HTTPS HTTP/1 parser for {}", host);
        if let Err(e) = http1::Builder::new()
            .preserve_header_case(true)
            .title_case_headers(true)
            .serve_connection(client_io, service)
            .await
        {
            eprintln!("[ProxyV2] HTTPS serve error for {}: {}", host, e);
        }

        println!("[ProxyV2] Finished HTTPS tunnel for {}", host);
        Ok(())
    }

    async fn handle_https_proxied_request(
        req: Request<Incoming>,
        storage: Arc<TrafficStorage>,
        app_handle: tauri::AppHandle,
        host: String,
        _port: u16,
        _config: Arc<RwLock<ProxyConfig>>,
    ) -> Result<Response<Full<Bytes>>, hyper::Error> {
        println!("[ProxyV2] ======== HTTPS REQUEST ========");
        let method = req.method().clone();
        let uri = req.uri().clone();
        let headers = req.headers().clone();

        println!("[ProxyV2] HTTPS {} {} (host: {})", method, uri, host);

        // Build full URL for logging
        let path = uri.path();
        let query = uri.query().map(|q| format!("?{}", q)).unwrap_or_default();
        let full_url = format!("https://{}{}{}", host, path, query);

        println!("[ProxyV2] Full URL: {}", full_url);

        // Capture request headers
        let mut req_headers = HashMap::new();
        for (name, value) in headers.iter() {
            if let Ok(v) = value.to_str() {
                req_headers.insert(name.to_string(), v.to_string());
            }
        }

        // Read body
        let body_bytes = req
            .into_body()
            .collect()
            .await
            .map(|c| c.to_bytes())
            .unwrap_or_default();

        let request_body = if !body_bytes.is_empty() {
            Some(String::from_utf8_lossy(&body_bytes).to_string())
        } else {
            None
        };

        let captured_req = CapturedRequest {
            id: 0,
            timestamp: chrono::Utc::now().timestamp_millis(),
            method: method.to_string(),
            url: full_url.clone(),
            host: host.clone(),
            path: format!("{}{}", path, query),
            status: 0,
            request_headers: req_headers.clone(),
            request_body,
            response_headers: HashMap::new(),
            response_body: None,
            content_type: String::new(),
            duration: 0,
            size: 0,
        };

        let request_id = match storage.save_request(&captured_req) {
            Ok(id) => {
                println!(
                    "[ProxyV2] ▶ Saved HTTPS request #{}: {} {}",
                    id, method, uri
                );
                id
            }
            Err(e) => {
                eprintln!("[ProxyV2] ✗ Failed to save HTTPS request: {}", e);
                0
            }
        };
        let start_time = std::time::Instant::now();

        // Forward request to target
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .expect("Failed to build reqwest client - this should never fail");

        let mut forward_req = client.request(
            method.clone().try_into().unwrap_or(reqwest::Method::GET),
            &full_url,
        );

        // Copy headers
        for (name, value) in headers.iter() {
            if name != "host" && name != "connection" {
                if let Ok(v) = value.to_str() {
                    forward_req = forward_req.header(name.as_str(), v);
                }
            }
        }

        // Add body if present
        if !body_bytes.is_empty() {
            forward_req = forward_req.body(body_bytes.to_vec());
        }

        let forward_result = forward_req.send().await;

        match forward_result {
            Ok(resp) => {
                let status = resp.status();
                let resp_headers = resp.headers().clone();
                let content_type = resp_headers
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("application/octet-stream")
                    .to_string();

                let resp_body = resp.bytes().await.unwrap_or_default();
                let duration = start_time.elapsed().as_millis() as i64;

                // Update captured request
                let mut resp_headers_map = HashMap::new();
                for (name, value) in resp_headers.iter() {
                    if let Ok(v) = value.to_str() {
                        resp_headers_map.insert(name.to_string(), v.to_string());
                    }
                }

                // Convert binary response body to hex string for storage
                let response_body_hex = if resp_body.is_empty() {
                    None
                } else {
                    // Store entire response as hex string (no size limit)
                    Some(hex::encode(&resp_body))
                };

                match storage.update_response(
                    request_id,
                    status.as_u16(),
                    &resp_headers_map,
                    response_body_hex,
                    content_type.clone(),
                    duration,
                    resp_body.len() as i64,
                ) {
                    Ok(_) => println!(
                        "[ProxyV2] ✓ Updated HTTPS response #{}: {} -> {} ({} bytes, {}ms)",
                        request_id,
                        uri,
                        status,
                        resp_body.len(),
                        duration
                    ),
                    Err(e) => eprintln!(
                        "[ProxyV2] ✗ Failed to update HTTPS response #{}: {}",
                        request_id, e
                    ),
                }

                // Emit event with full request data
                if let Ok(Some(updated_req)) = storage.get_request_by_id(request_id) {
                    match app_handle.emit("request:captured", updated_req) {
                        Ok(_) => println!(
                            "[ProxyV2] ✓ Event emitted for HTTPS request #{}",
                            request_id
                        ),
                        Err(e) => eprintln!("[ProxyV2] ✗ Failed to emit event: {}", e),
                    }
                } else {
                    eprintln!(
                        "[ProxyV2] ✗ Failed to retrieve HTTPS request #{} for event",
                        request_id
                    );
                }

                // Build response
                let mut response = Response::builder().status(status);

                for (name, value) in resp_headers.iter() {
                    response = response.header(name.as_str(), value);
                }

                Ok(response.body(Full::new(Bytes::from(resp_body)))
                    .expect("Failed to build HTTPS response body - this is a bug"))
            }
            Err(e) => {
                eprintln!("[ProxyV2] Forward error for HTTPS {}: {}", full_url, e);
                Ok(Response::builder()
                    .status(502)
                    .body(Full::new(Bytes::from(format!("Proxy Error: {}", e))))
                    .expect("Failed to build HTTPS error response - this is a bug"))
            }
        }
    }

    async fn handle_tunnel_passthrough(
        mut client_stream: TcpStream,
        host: &str,
        port: u16,
    ) -> Result<(), String> {
        // Send 200 OK
        client_stream
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .map_err(|e| format!("Write error: {}", e))?;

        // Connect to target
        let mut target_stream = tokio::time::timeout(
            tokio::time::Duration::from_secs(10),
            TcpStream::connect(&format!("{}:{}", host, port)),
        )
        .await
        .map_err(|_| "Connection timeout".to_string())?
        .map_err(|e| format!("Connect error: {}", e))?;

        println!("[ProxyV2] Tunneling to {}:{}", host, port);

        // Bidirectional copy
        match tokio::io::copy_bidirectional(&mut client_stream, &mut target_stream).await {
            Ok((c2t, t2c)) => {
                println!(
                    "[ProxyV2] Tunnel closed. C→T: {} bytes, T→C: {} bytes",
                    c2t, t2c
                );
                Ok(())
            }
            Err(e) => Err(format!("Tunnel error: {}", e)),
        }
    }

    fn should_bypass_mitm(host: &str, port: u16) -> bool {
        // DNS ports
        if port == 53 || port == 853 {
            return true;
        }

        let host_lower = host.to_lowercase();

        // DNS over HTTPS domains
        if host_lower.starts_with("dns.")
            || host_lower.starts_with("doh.")
            || host_lower.contains("-dns.")
        {
            return true;
        }

        // Apple services
        let apple_domains = ["mask.icloud.com", "doh.dns.apple.com", "gateway.icloud.com"];
        if apple_domains.iter().any(|&d| host_lower.ends_with(d)) {
            return true;
        }

        // Google DNS
        if host_lower.ends_with("dns.google") {
            return true;
        }

        false
    }

    pub async fn stop(&self) -> Result<(), String> {
        println!("[ProxyV2] Stopping...");

        // Send shutdown signal
        if let Some(tx) = self.shutdown_tx.write().await.take() {
            let _ = tx.send(true);
            println!("[ProxyV2] Shutdown signal sent");
        }

        // Wait for accept loop to finish (with timeout)
        if let Some(handle) = self.accept_task.write().await.take() {
            println!("[ProxyV2] Waiting for accept loop to terminate...");
            match tokio::time::timeout(std::time::Duration::from_secs(5), handle).await {
                Ok(Ok(())) => println!("[ProxyV2] Accept loop terminated cleanly"),
                Ok(Err(e)) => {
                    eprintln!("[ProxyV2] Accept loop error: {:?}", e);
                }
                Err(_) => {
                    eprintln!("[ProxyV2] Accept loop shutdown timeout, aborting...");
                }
            }
        }

        // Update status
        let mut status = self.status.write().await;
        status.running = false;
        status.port = 0;
        status.local_ip = String::new();
        status.cert_download_url = String::new();

        println!("[ProxyV2] Stopped");
        Ok(())
    }

    pub async fn get_status(&self) -> ProxyStatus {
        self.status.read().await.clone()
    }

    fn get_local_ip() -> String {
        use std::net::UdpSocket;

        // Try to get the actual local IP by creating a UDP connection
        if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
            if socket.connect("8.8.8.8:80").is_ok() {
                if let Ok(addr) = socket.local_addr() {
                    return addr.ip().to_string();
                }
            }
        }

        "127.0.0.1".to_string()
    }
}
