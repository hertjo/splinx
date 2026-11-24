//! 3D scenes imported from glTF files: their textures, kept in the document's blobs and decoded for the ray tracer.

/// The key prefix of an imported model's texture in the document's blobs.
pub const TEXTURE_PREFIX: &str = "texture-";

/// Decode the texture blob `bytes` (PNG, JPEG, WebP…) and make it known to the ray tracer under `key`.
pub fn register_texture(key: &str, bytes: &[u8]) -> Result<(), String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("texture {key}: {e}"))?.to_rgba8();
    let (w, h) = img.dimensions();
    splinx_render::effects::register_texture(key, w as usize, h as usize, img.as_raw())
}
