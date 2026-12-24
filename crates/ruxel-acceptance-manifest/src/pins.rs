use sha2::{Digest, Sha256};
pub(super) fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub(super) fn pin(name: &str) -> &'static str {
    match name {
        "control-flow" => "608798f92f90efa348ae6dccb2cfcaa9fae6e0178070814d521a28a35e11c5ac",
        "become-environment" => "a90ff8e1f4d4a2730445535ae4d985075d5e433ca239a10f63eb2c4d3c6cada2",
        "files-content" => "f8ab011f785c15ee8b9a4221b9833be63791bb7a2715d216383a01b36e320277",
        "postgresql-ownership" => {
            "97efa2eebee9b5cb54dca2ee497008b110317759abbd765aa8a13c99e21b6b50"
        }
        "restart-actions" => "a1db5c7f58d0e237cd9b68a57b41286d24a31c8acc3bcdec1cbb0883ee74d76c",
        "check-semantics" => "715b69b255f58f7727f8e4b2588b6f1cf2bf208a6c91ff0a3ccd194d0dd0f8f0",
        "multihost" => "ff8a1967d082704831046a85b1c482394c1109862b76cce6e4c3f8b2706b9faa",
        "controller-delegation" => {
            "3feca03a40c57c36cb11f4cf3a0983ee21904f91e86ecf1d85f9b6917a98efdd"
        }
        _ => "",
    }
}
