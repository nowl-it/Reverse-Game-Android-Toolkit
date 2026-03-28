use crate::proxy::types::{CapturedRequest, FilterOptions};
use rusqlite::{params, Connection};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub struct TrafficStorage {
    conn: Arc<Mutex<Connection>>,
}

impl TrafficStorage {
    pub fn new(user_data_path: &Path) -> Result<Self, String> {
        let data_dir = user_data_path.join("data");

        println!(
            "[TrafficStorage] User data path: {}",
            user_data_path.display()
        );
        println!(
            "[TrafficStorage] Data directory will be: {}",
            data_dir.display()
        );

        std::fs::create_dir_all(&data_dir)
            .map_err(|e| format!("Failed to create data directory: {}", e))?;

        let db_path = data_dir.join("traffic.db");
        println!(
            "[TrafficStorage] Database path: {}",
            db_path.display()
        );

        let db_exists = db_path.exists();
        println!(
            "[TrafficStorage] Database {} exist",
            if db_exists { "DOES" } else { "DOES NOT" }
        );

        let conn =
            Connection::open(&db_path).map_err(|e| format!("Failed to open database: {}", e))?;

        println!("[TrafficStorage] Database connection established successfully");

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn initialize(&self) -> Result<(), String> {
        println!("[TrafficStorage] Initializing database schema...");
        let conn = self.conn.lock().unwrap();

        // Enable WAL mode
        conn.pragma_update(None, "journal_mode", &"WAL")
            .map_err(|e| format!("Failed to set WAL mode: {}", e))?;
        conn.pragma_update(None, "synchronous", &"NORMAL")
            .map_err(|e| format!("Failed to set synchronous mode: {}", e))?;

        println!("[TrafficStorage] WAL mode enabled");

        // Create requests table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS requests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                method TEXT NOT NULL,
                url TEXT NOT NULL,
                host TEXT NOT NULL,
                path TEXT NOT NULL,
                status INTEGER DEFAULT 0,
                request_headers TEXT DEFAULT '{}',
                request_body TEXT,
                response_headers TEXT DEFAULT '{}',
                response_body TEXT,
                content_type TEXT DEFAULT '',
                duration INTEGER DEFAULT 0,
                size INTEGER DEFAULT 0
            )",
            [],
        )
        .map_err(|e| format!("Failed to create requests table: {}", e))?;

        println!("[TrafficStorage] Requests table created/verified");

        // Create indexes
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_timestamp ON requests(timestamp DESC)",
            [],
        )
        .map_err(|e| format!("Failed to create timestamp index: {}", e))?;
        conn.execute("CREATE INDEX IF NOT EXISTS idx_host ON requests(host)", [])
            .map_err(|e| format!("Failed to create host index: {}", e))?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_method ON requests(method)",
            [],
        )
        .map_err(|e| format!("Failed to create method index: {}", e))?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_status ON requests(status)",
            [],
        )
        .map_err(|e| format!("Failed to create status index: {}", e))?;

        println!("[TrafficStorage] Indexes created/verified");
        println!("[TrafficStorage] Database initialization complete ✓");
        Ok(())
    }

    pub fn save_request(&self, req: &CapturedRequest) -> Result<i64, String> {
        println!(
            "[TrafficStorage] Saving request: {} {} (status: {})",
            req.method, req.url, req.status
        );
        let conn = self.conn.lock().unwrap();

        let request_headers_json = serde_json::to_string(&req.request_headers)
            .map_err(|e| format!("Failed to serialize request headers: {}", e))?;
        let response_headers_json = serde_json::to_string(&req.response_headers)
            .map_err(|e| format!("Failed to serialize response headers: {}", e))?;

        conn.execute(
            "INSERT INTO requests (
                timestamp, method, url, host, path, status,
                request_headers, request_body, response_headers, response_body,
                content_type, duration, size
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                req.timestamp,
                req.method,
                req.url,
                req.host,
                req.path,
                req.status as i64,
                request_headers_json,
                req.request_body,
                response_headers_json,
                req.response_body,
                req.content_type,
                req.duration,
                req.size,
            ],
        )
        .map_err(|e| format!("Failed to insert request: {}", e))?;

        let id = conn.last_insert_rowid();
        println!("[TrafficStorage] ✓ Saved request with ID: {}", id);
        Ok(id)
    }

    pub fn update_response(
        &self,
        id: i64,
        status: u16,
        response_headers: &HashMap<String, String>,
        response_body: Option<String>,
        content_type: String,
        duration: i64,
        size: i64,
    ) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();

        let response_headers_json = serde_json::to_string(response_headers)
            .map_err(|e| format!("Failed to serialize response headers: {}", e))?;

        conn.execute(
            "UPDATE requests SET
                status = ?1,
                response_headers = ?2,
                response_body = ?3,
                content_type = ?4,
                duration = ?5,
                size = ?6
            WHERE id = ?7",
            params![
                status as i64,
                response_headers_json,
                response_body,
                content_type,
                duration,
                size,
                id,
            ],
        )
        .map_err(|e| format!("Failed to update response: {}", e))?;

        Ok(())
    }

    pub fn get_request_by_id(&self, id: i64) -> Result<Option<CapturedRequest>, String> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn
            .prepare(
                "SELECT id, timestamp, method, url, host, path, status,
                    request_headers, request_body, response_headers, response_body,
                    content_type, duration, size
             FROM requests WHERE id = ?1",
            )
            .map_err(|e| format!("Failed to prepare statement: {}", e))?;

        let result = stmt.query_row([id], |row| {
            let request_headers_json: String = row.get(7)?;
            let response_headers_json: String = row.get(9)?;

            let request_headers: HashMap<String, String> =
                serde_json::from_str(&request_headers_json).unwrap_or_default();
            let response_headers: HashMap<String, String> =
                serde_json::from_str(&response_headers_json).unwrap_or_default();

            Ok(CapturedRequest {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                method: row.get(2)?,
                url: row.get(3)?,
                host: row.get(4)?,
                path: row.get(5)?,
                status: row.get::<_, i64>(6)? as u16,
                request_headers,
                request_body: row.get(8)?,
                response_headers,
                response_body: row.get(10)?,
                content_type: row.get(11)?,
                duration: row.get(12)?,
                size: row.get(13)?,
            })
        });

        match result {
            Ok(req) => Ok(Some(req)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(format!("Failed to get request: {}", e)),
        }
    }

    pub fn get_requests(
        &self,
        filter: Option<FilterOptions>,
    ) -> Result<Vec<CapturedRequest>, String> {
        println!(
            "[TrafficStorage] Getting requests with filter: {:?}",
            filter
        );
        let conn = self.conn.lock().unwrap();

        let mut query = String::from(
            "SELECT id, timestamp, method, url, host, path, status,
                    request_headers, request_body, response_headers, response_body,
                    content_type, duration, size
             FROM requests WHERE 1=1",
        );
        
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        // Build query with parameterized filters (prevents SQL injection)
        if let Some(f) = filter.as_ref() {
            if let Some(search) = &f.search_query {
                query.push_str(" AND (url LIKE ? OR host LIKE ?)");
                let search_pattern = format!("%{}%", search);
                params.push(Box::new(search_pattern.clone()));
                params.push(Box::new(search_pattern));
            }
            if let Some(methods) = &f.methods {
                if !methods.is_empty() {
                    let placeholders = methods.iter().map(|_| "?").collect::<Vec<_>>().join(",");
                    query.push_str(&format!(" AND method IN ({})", placeholders));
                    for method in methods {
                        params.push(Box::new(method.clone()));
                    }
                }
            }
            if let Some(hosts) = &f.hosts {
                if !hosts.is_empty() {
                    let placeholders = hosts.iter().map(|_| "?").collect::<Vec<_>>().join(",");
                    query.push_str(&format!(" AND host IN ({})", placeholders));
                    for host in hosts {
                        params.push(Box::new(host.clone()));
                    }
                }
            }
        }

        query.push_str(" ORDER BY timestamp DESC");

        if let Some(f) = filter.as_ref() {
            if let Some(limit) = f.limit {
                query.push_str(" LIMIT ?");
                params.push(Box::new(limit));
            }
            if let Some(offset) = f.offset {
                query.push_str(" OFFSET ?");
                params.push(Box::new(offset));
            }
        }

        let mut stmt = conn
            .prepare(&query)
            .map_err(|e| format!("Failed to prepare query: {}", e))?;

        // Convert boxed params to references for rusqlite
        let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();

        let requests = stmt
            .query_map(param_refs.as_slice(), |row| {
                let request_headers_json: String = row.get(7)?;
                let response_headers_json: String = row.get(9)?;

                let request_headers: HashMap<String, String> =
                    serde_json::from_str(&request_headers_json).unwrap_or_default();
                let response_headers: HashMap<String, String> =
                    serde_json::from_str(&response_headers_json).unwrap_or_default();

                Ok(CapturedRequest {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    method: row.get(2)?,
                    url: row.get(3)?,
                    host: row.get(4)?,
                    path: row.get(5)?,
                    status: row.get::<_, i64>(6)? as u16,
                    request_headers,
                    request_body: row.get(8)?,
                    response_headers,
                    response_body: row.get(10)?,
                    content_type: row.get(11)?,
                    duration: row.get(12)?,
                    size: row.get(13)?,
                })
            })
            .map_err(|e| format!("Failed to query requests: {}", e))?;

        let mut result = Vec::new();
        for req in requests {
            result.push(req.map_err(|e| format!("Failed to parse request row: {}", e))?);
        }

        println!("[TrafficStorage] ✓ Retrieved {} requests", result.len());
        Ok(result)
    }

    pub fn clear_all(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM requests", [])
            .map_err(|e| format!("Failed to clear requests: {}", e))?;
        Ok(())
    }

    pub fn get_stats(&self) -> Result<serde_json::Value, String> {
        let conn = self.conn.lock().unwrap();

        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM requests", [], |row| row.get(0))
            .unwrap_or(0);

        let mut by_method: HashMap<String, i64> = HashMap::new();

        if let Ok(mut stmt) = conn.prepare("SELECT method, COUNT(*) FROM requests GROUP BY method")
        {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            }) {
                for row_result in rows {
                    if let Ok((method, count)) = row_result {
                        by_method.insert(method, count);
                    }
                }
            }
        }

        Ok(serde_json::json!({
            "total": total,
            "by_method": by_method,
        }))
    }

    /// Search for requests by path pattern
    pub fn find_request_by_path(
        &self,
        path_pattern: &str,
    ) -> Result<Option<CapturedRequest>, String> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn
            .prepare(
                "SELECT id, timestamp, method, url, host, path, status,
                    request_headers, request_body, response_headers, response_body,
                    content_type, duration, size
             FROM requests
             WHERE path LIKE ?1
             ORDER BY timestamp DESC
             LIMIT 1",
            )
            .map_err(|e| format!("Failed to prepare query: {}", e))?;

        let result = stmt.query_row(params![format!("%{}%", path_pattern)], |row| {
            let request_headers_json: String = row.get(7)?;
            let response_headers_json: String = row.get(9)?;

            let request_headers: HashMap<String, String> =
                serde_json::from_str(&request_headers_json).unwrap_or_default();
            let response_headers: HashMap<String, String> =
                serde_json::from_str(&response_headers_json).unwrap_or_default();

            Ok(CapturedRequest {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                method: row.get(2)?,
                url: row.get(3)?,
                host: row.get(4)?,
                path: row.get(5)?,
                status: row.get::<_, i64>(6)? as u16,
                request_headers,
                request_body: row.get(8)?,
                response_headers,
                response_body: row.get(10)?,
                content_type: row.get(11)?,
                duration: row.get(12)?,
                size: row.get(13)?,
            })
        });

        match result {
            Ok(req) => Ok(Some(req)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(format!("Database error: {}", e)),
        }
    }

    /// Get all request URLs from database (for pattern matching)
    pub fn get_all_request_urls(&self) -> Result<Vec<String>, String> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn
            .prepare("SELECT url FROM requests ORDER BY timestamp DESC")
            .map_err(|e| format!("Failed to prepare query: {}", e))?;

        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| format!("Failed to query: {}", e))?;

        let mut urls = Vec::new();
        for row_result in rows {
            if let Ok(url) = row_result {
                urls.push(url);
            }
        }

        Ok(urls)
    }
}
