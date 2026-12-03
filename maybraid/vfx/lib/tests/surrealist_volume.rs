use maybraid_vfx::parts::packaged::VolumeFlipbookManifest;

#[test]
fn production_density_contract_matches_runtime_and_interpolates()
-> Result<(), Box<dyn std::error::Error>> {
	let root =
		std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/vfx/surrealist_dust");
	let manifest = VolumeFlipbookManifest::from_json(&std::fs::read(
		root.join("surrealist.volume_flipbook.json"),
	)?)?;
	assert_eq!(manifest.dimensions, [128, 64, 128]);
	assert_eq!(manifest.byte_len(), Some(96 * 1024 * 1024));
	assert!((manifest.duration_seconds() - 4.7).abs() < 1e-5);
	let clock = manifest.clock_at(1.05);
	assert_eq!((clock.frame_0, clock.frame_1), (10.0, 11.0));
	assert!((clock.fract - 0.5).abs() < 1e-5);
	for (index, frame) in manifest.frames.iter().enumerate() {
		let bytes = std::fs::read(root.join(frame))?;
		assert_eq!(bytes.len(), 152 + 128 * 64 * 128 * 2);
		assert_eq!(&bytes[..12], b"\xabKTX 20\xbb\r\n\x1a\n");
		if index == 0 || index == 47 {
			assert!(bytes[152..].iter().all(|byte| *byte == 0));
		}
	}
	Ok(())
}
