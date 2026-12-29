use std::env;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const LARGE_UNWIND_DIAGNOSTIC: &str = "-Wl,-no_warn_eh_frame_too_large";

fn main() {
	println!("cargo:rerun-if-changed=build.rs");
	if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
		return;
	}
	println!("cargo:rerun-if-env-changed=RUSTC_LINKER");
	println!("cargo:rerun-if-env-changed=PATH");
	if supports_large_unwind_diagnostic_flag() {
		// Apple's compact unwind entries have 24-bit offsets into the DWARF
		// unwind table. Acknowledge the known 16 MiB limit for this binary.
		// This diagnostic flag preserves both unwind formats and their limits.
		println!("cargo:rustc-link-arg-bin=maybraid={LARGE_UNWIND_DIAGNOSTIC}");
	}
}

fn supports_large_unwind_diagnostic_flag() -> bool {
	let Some(out_dir) = env::var_os("OUT_DIR") else {
		return false;
	};
	let driver = env::var_os("RUSTC_LINKER").unwrap_or_else(|| "cc".into());
	let probe = PathBuf::from(out_dir).join("unwind-link-probe.dylib");
	Command::new(driver)
		.args(["-dynamiclib", "-x", "c", "/dev/null", LARGE_UNWIND_DIAGNOSTIC, "-o"])
		.arg(probe)
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.status()
		.is_ok_and(|status| status.success())
}
