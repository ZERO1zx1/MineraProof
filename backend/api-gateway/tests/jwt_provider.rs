use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde_json::json;
use std::process::Command;
use uuid::Uuid;

#[test]
fn jwt_eddsa_provider_round_trip() {
    let directory = std::env::temp_dir().join(format!("mineraproof-jwt-test-{}", Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let private = directory.join("fixture-only.pem");
    assert!(
        Command::new("openssl")
            .args(["genpkey", "-algorithm", "ED25519", "-out"])
            .arg(&private)
            .status()
            .unwrap()
            .success()
    );
    let public = Command::new("openssl")
        .args(["pkey", "-in"])
        .arg(&private)
        .arg("-pubout")
        .output()
        .unwrap();
    let key = std::fs::read(&private).unwrap();
    std::fs::remove_dir_all(directory).unwrap();
    assert!(public.status.success());
    let claims = json!({"sub":"synthetic","exp":chrono::Utc::now().timestamp()+60});
    let signed = encode(
        &Header::new(Algorithm::EdDSA),
        &claims,
        &EncodingKey::from_ed_pem(&key).unwrap(),
    )
    .unwrap();
    let validation = Validation::new(Algorithm::EdDSA);
    let result = decode::<serde_json::Value>(
        &signed,
        &DecodingKey::from_ed_pem(&public.stdout).unwrap(),
        &validation,
    )
    .unwrap();
    assert_eq!(result.claims, claims);
}
