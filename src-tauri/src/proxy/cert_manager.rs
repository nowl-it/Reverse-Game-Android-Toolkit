use rcgen::{Certificate, CertificateParams, DistinguishedName, DnType, KeyPair, SanType};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct CertificateManager {
    certs_dir: PathBuf,
    ca_key_path: PathBuf,
    ca_cert_path: PathBuf,
    ca_cert: Arc<Mutex<Option<Certificate>>>,
    cert_cache: Arc<Mutex<HashMap<String, CertData>>>,
}

#[derive(Clone)]
pub struct CertData {
    pub key_pem: String,
    pub cert_pem: String,
}

impl CertificateManager {
    pub fn new(user_data_path: &Path) -> Self {
        let certs_dir = user_data_path.join("certificates");
        let ca_key_path = certs_dir.join("rootCA.key");
        let ca_cert_path = certs_dir.join("rootCA.crt");

        Self {
            certs_dir,
            ca_key_path,
            ca_cert_path,
            ca_cert: Arc::new(Mutex::new(None)),
            cert_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn initialize(&self) -> Result<(), String> {
        // Create certs directory if not exists
        fs::create_dir_all(&self.certs_dir)
            .map_err(|e| format!("Failed to create certs directory: {}", e))?;

        // Check if CA exists
        if self.ca_exists() {
            self.load_ca()
                .map_err(|e| format!("Failed to load CA: {}", e))?;
            println!("[CertificateManager] Loaded existing CA certificate");
        } else {
            self.generate_ca()
                .map_err(|e| format!("Failed to generate CA: {}", e))?;
            println!("[CertificateManager] Generated new CA certificate");
        }

        Ok(())
    }

    fn ca_exists(&self) -> bool {
        self.ca_key_path.exists() && self.ca_cert_path.exists()
    }

    fn load_ca(&self) -> Result<(), String> {
        let key_pem = fs::read_to_string(&self.ca_key_path)
            .map_err(|e| format!("Failed to read CA key: {}", e))?;

        // Parse the key pair
        let key_pair =
            KeyPair::from_pem(&key_pem).map_err(|e| format!("Failed to parse CA key: {}", e))?;

        // Since we have the key, regenerate the certificate with same parameters
        // This is necessary because rcgen doesn't support loading existing certificates
        let mut params = CertificateParams::default();

        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, "GameForge Toolkit Root CA");
        dn.push(DnType::CountryName, "VN");
        dn.push(DnType::OrganizationName, "GameForge Toolkit");
        dn.push(DnType::OrganizationalUnitName, "Development");

        params.distinguished_name = dn;
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        params.key_usages = vec![
            rcgen::KeyUsagePurpose::KeyCertSign,
            rcgen::KeyUsagePurpose::CrlSign,
        ];

        // Valid for 10 years
        let not_before = time::OffsetDateTime::now_utc();
        let not_after = not_before + time::Duration::days(3650);
        params.not_before = not_before;
        params.not_after = not_after;

        // Use the existing key pair to recreate the certificate
        let cert = params
            .self_signed(&key_pair)
            .map_err(|e| format!("Failed to recreate CA certificate: {}", e))?;

        self.ca_cert.lock()
            .map_err(|e| format!("Failed to lock CA cert mutex: {}", e))?
            .replace(cert);
        Ok(())
    }

    fn generate_ca(&self) -> Result<(), String> {
        println!("[CertificateManager] Generating CA certificate...");

        let mut params = CertificateParams::default();

        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, "GameForge Toolkit Root CA");
        dn.push(DnType::CountryName, "VN");
        dn.push(DnType::OrganizationName, "GameForge Toolkit");
        dn.push(DnType::OrganizationalUnitName, "Development");

        params.distinguished_name = dn;
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        params.key_usages = vec![
            rcgen::KeyUsagePurpose::KeyCertSign,
            rcgen::KeyUsagePurpose::CrlSign,
        ];

        // Valid for 10 years
        let not_before = time::OffsetDateTime::now_utc();
        let not_after = not_before + time::Duration::days(3650);
        params.not_before = not_before;
        params.not_after = not_after;

        // Generate key pair
        let key_pair =
            KeyPair::generate().map_err(|e| format!("Failed to generate key pair: {}", e))?;

        let cert = params
            .self_signed(&key_pair)
            .map_err(|e| format!("Failed to self-sign CA: {}", e))?;

        // Save to files
        fs::write(&self.ca_key_path, key_pair.serialize_pem())
            .map_err(|e| format!("Failed to write CA key: {}", e))?;
        fs::write(&self.ca_cert_path, cert.pem())
            .map_err(|e| format!("Failed to write CA cert: {}", e))?;

        self.ca_cert.lock()
            .map_err(|e| format!("Failed to lock CA cert mutex: {}", e))?
            .replace(cert);
        Ok(())
    }

    pub fn get_ca_cert_path(&self) -> PathBuf {
        self.ca_cert_path.clone()
    }

    pub fn generate_server_cert(&self, hostname: &str) -> Result<CertData, String> {
        // Check cache first
        {
            let cache = self.cert_cache.lock()
                .map_err(|e| format!("Failed to lock cert cache mutex: {}", e))?;
            if let Some(cert_data) = cache.get(hostname) {
                return Ok(cert_data.clone());
            }
        }

        // Get CA certificate
        let ca_cert = self.ca_cert.lock()
            .map_err(|e| format!("Failed to lock CA cert mutex: {}", e))?;
        let ca_cert = ca_cert.as_ref().ok_or("CA certificate not initialized")?;

        // Load CA key
        let ca_key_pem = fs::read_to_string(&self.ca_key_path)
            .map_err(|e| format!("Failed to read CA key: {}", e))?;
        let ca_key_pair =
            KeyPair::from_pem(&ca_key_pem).map_err(|e| format!("Failed to parse CA key: {}", e))?;

        // Create server certificate parameters
        let mut params = CertificateParams::default();

        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, hostname);
        params.distinguished_name = dn;

        // Add SANs
        let dns_name = hostname.to_string().try_into()
            .map_err(|e| format!("Invalid DNS name '{}': {:?}", hostname, e))?;
        params.subject_alt_names = vec![SanType::DnsName(dns_name)];

        params.key_usages = vec![
            rcgen::KeyUsagePurpose::DigitalSignature,
            rcgen::KeyUsagePurpose::KeyEncipherment,
        ];

        params.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];

        // Valid for 1 year
        let not_before = time::OffsetDateTime::now_utc();
        let not_after = not_before + time::Duration::days(365);
        params.not_before = not_before;
        params.not_after = not_after;

        // Generate key pair for server cert
        let server_key_pair = KeyPair::generate()
            .map_err(|e| format!("Failed to generate server key pair: {}", e))?;

        // Sign with CA
        let server_cert = params
            .signed_by(&server_key_pair, ca_cert, &ca_key_pair)
            .map_err(|e| format!("Failed to sign server cert: {}", e))?;

        let cert_data = CertData {
            key_pem: server_key_pair.serialize_pem(),
            cert_pem: server_cert.pem(),
        };

        // Cache it
        self.cert_cache
            .lock()
            .map_err(|e| format!("Failed to lock cert cache mutex: {}", e))?
            .insert(hostname.to_string(), cert_data.clone());

        Ok(cert_data)
    }
}
