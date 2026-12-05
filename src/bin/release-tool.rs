//! Offline maintainer utility. Private keys are never printed.
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signer, SigningKey};
use stage_manager_prototype::update_protocol as protocol;
use std::{fs, io::Write, path::Path};
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("generate-key") if args.len()==4=>{
            let key=SigningKey::generate(&mut rand_core::OsRng);
            write_new(Path::new(&args[2]),STANDARD.encode(key.to_bytes()).as_bytes())?;
            write_new(Path::new(&args[3]),STANDARD.encode(key.verifying_key().to_bytes()).as_bytes())?;
            println!("Created private key and public key files. Keep the private key outside Git.");
        }
        Some("sign") if args.len()==5=>{
            let key=std::env::var("UPDATE_SIGNING_KEY").map_err(|_|"UPDATE_SIGNING_KEY is required")?;
            let bytes=STANDARD.decode(key.trim()).map_err(|_|"Invalid signing key")?;
            let key=SigningKey::from_bytes(&bytes.try_into().map_err(|_|"Invalid signing key length")?);
            let public=protocol::public_key(include_str!("../../release/update-public-key.txt"))?;
            if key.verifying_key()!=public {return Err("Signing key does not match the embedded public key".into());}
            let version=&args[2];
            if version!=env!("CARGO_PKG_VERSION") {return Err("Tag/version mismatch".into());}
            let(size,sha256)=protocol::hash_reader(fs::File::open(&args[3]).map_err(|e|e.to_string())?)?;
            let m=protocol::Manifest{schema:1,version:version.clone(),target:protocol::TARGET.into(),url:protocol::asset_url(version),size,sha256};
            let bytes=serde_json::to_vec_pretty(&m).map_err(|e|e.to_string())?;
            let signature=STANDARD.encode(key.sign(&bytes).to_bytes());
            fs::create_dir_all(&args[4]).map_err(|e|e.to_string())?;
            fs::write(Path::new(&args[4]).join("update.json"),bytes).map_err(|e|e.to_string())?;
            fs::write(Path::new(&args[4]).join("update.json.sig"),signature).map_err(|e|e.to_string())?;
            println!("Signed update metadata for {version}");
        }
        Some("verify") if args.len()==5=>{
            let root=Path::new(&args[2]);
            let key=protocol::public_key(include_str!("../../release/update-public-key.txt"))?;
            let r=protocol::verify_manifest(&fs::read(root.join("update.json")).map_err(|e|e.to_string())?,
                &fs::read(root.join("update.json.sig")).map_err(|e|e.to_string())?,&key,&args[4])?
                .ok_or("Update must be newer than the verification baseline")?;
            protocol::verify_payload(&r,fs::File::open(&args[3]).map_err(|e|e.to_string())?)?;
            println!("Update signature and payload verified");
        }
        _=>return Err("Usage: release-tool generate-key PRIVATE_FILE PUBLIC_FILE | sign VERSION PAYLOAD OUTPUT_DIR | verify DIRECTORY PAYLOAD BASELINE_VERSION".into()),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
