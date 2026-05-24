use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, SanType};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

pub struct WebhookCert {
    pub cert_pem: Vec<u8>,
    cert_der: CertificateDer<'static>,
    key_der: PrivateKeyDer<'static>,
}

/// Generate a self-signed certificate valid for `dns_name`.
/// The cert is valid for 10 years — rotation is a future concern.
pub fn generate(dns_name: &str) -> anyhow::Result<WebhookCert> {
    let key_pair = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;

    let mut params = CertificateParams::new(vec![])?;
    params.subject_alt_names = vec![SanType::DnsName(dns_name.try_into()?)];
    params.distinguished_name = DistinguishedName::new();
    params
        .distinguished_name
        .push(DnType::OrganizationName, "hiveplane-operator");

    let cert = params.self_signed(&key_pair)?;
    let cert_der = cert.der().clone();
    let key_der = PrivateKeyDer::try_from(key_pair.serialize_der())
        .map_err(|_| anyhow::anyhow!("generated webhook key was not valid PKCS#8"))?;

    Ok(WebhookCert {
        cert_pem: cert.pem().into_bytes(),
        cert_der,
        key_der,
    })
}

/// Build a `rustls::ServerConfig` from the generated cert.
pub fn build_tls_config(cert: &WebhookCert) -> anyhow::Result<ServerConfig> {
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert.cert_der.clone()], cert.key_der.clone_key())?;

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_produces_valid_pem() {
        let cert =
            generate("hiveplane-operator.hiveplane.svc").expect("cert generation should succeed");
        assert!(!cert.cert_pem.is_empty());
        let cert_str = std::str::from_utf8(&cert.cert_pem).unwrap();
        assert!(cert_str.contains("BEGIN CERTIFICATE"));
        assert!(!cert.cert_der.as_ref().is_empty());
        assert!(!cert.key_der.secret_der().is_empty());
    }

    #[test]
    fn build_tls_config_succeeds_with_generated_cert() {
        let cert = generate("test.svc").expect("cert generation should succeed");
        build_tls_config(&cert).expect("TLS config should build from generated cert");
    }
}
