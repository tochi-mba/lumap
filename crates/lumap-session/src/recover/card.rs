//! Which panics came out of the graphics library: the ones that start lumap again.

/// The crates whose own panics mean the graphics card or its driver failed, named as cargo
/// names their folders (`-`, never `_`), as `Cargo.lock` has them. lumap reaches the card only
/// through these: `wgpu` and the layers under it (`wgpu-core`, `wgpu-hal`, `wgpu-types`,
/// `wgpu-naga-bridge`, the `naga` shader compiler and `naga-types`), the driver bindings only
/// `wgpu-hal` calls (`ash` for Vulkan, `gpu-allocator` for Vulkan and DirectX 12 memory,
/// `glow` and `khronos-egl` for OpenGL, `objc2-metal` for Metal), `egui-wgpu` and `eframe`
/// (they hold the windows' surfaces and panic when the device is lost under them), and the
/// files of lumap's own renderer that drive the card ([`LUMAP_GPU_FILES`]). `winit`, `egui`
/// and `epaint` are left out: a panic there is about windows or layout, not the card, and
/// starting again would not cure it.
const GRAPHICS_CRATES: [&str; 14] = [
    "wgpu",
    "wgpu-core",
    "wgpu-hal",
    "wgpu-types",
    "wgpu-naga-bridge",
    "naga",
    "naga-types",
    "ash",
    "gpu-allocator",
    "glow",
    "khronos-egl",
    "objc2-metal",
    "egui-wgpu",
    "eframe",
];

/// The files of `lumap-render` that drive the graphics card through wgpu, from its `src`
/// folder: the renderer (`gpu.rs`, `gpu_context.rs` the device, `gpu_draw.rs` the passes,
/// `gpu_read.rs` reading pictures back), the wall simulation (`wall_sim.rs`) and the focus
/// pass (`focus/gpu.rs`), and anything under a `gpu/` folder. The rest of the crate (the
/// scene, the software oracle, the comparisons, `gpu_cache.rs`, which only keeps account of
/// what the card holds) is lumap's own logic: a panic there comes from the show and
/// starting again with the same show would only panic again.
const LUMAP_GPU_FILES: [&str; 6] = [
    "gpu.rs",
    "gpu_context.rs",
    "gpu_draw.rs",
    "gpu_read.rs",
    "wall_sim.rs",
    "focus/gpu.rs",
];

/// True when `rest`, the path below `lumap-render/src`, is one of [`LUMAP_GPU_FILES`].
fn lumap_gpu(rest: &[&str]) -> bool {
    let rest = rest.join("/");
    rest.starts_with("gpu/") || LUMAP_GPU_FILES.contains(&rest.as_str())
}

/// The crate a source folder holds, from its name as cargo writes it: a registry folder is
/// `<name>-<version>` (`egui-wgpu-0.37.0`), a workspace or git folder is the bare name.
/// Dashes and underscores count alike.
fn crate_of(folder: &str) -> String {
    let folder = folder.replace('_', "-").to_ascii_lowercase();
    let bytes = folder.as_bytes();
    let cut = (1..bytes.len())
        .find(|&i| bytes[i - 1] == b'-' && bytes[i].is_ascii_digit())
        .map_or(folder.len(), |i| i - 1);
    folder[..cut].to_string()
}

/// True when a panic at `file` came out of the graphics library: the folder just above the
/// file's `src` is one of `GRAPHICS_CRATES` or lumap's renderer.
pub fn graphics(file: &str) -> bool {
    let file = file.replace('\\', "/");
    let parts: Vec<&str> = file.split('/').collect();
    (1..parts.len()).any(|i| {
        if parts[i] != "src" {
            return false;
        }
        let name = crate_of(parts[i - 1]);
        if name == "lumap-render" {
            return lumap_gpu(&parts[i + 1..]);
        }
        GRAPHICS_CRATES.contains(&name.as_str())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where cargo unpacks a registry crate, in Windows and Unix form, at the versions
    /// `Cargo.lock` pins.
    fn registry(krate: &str, rest: &str) -> [String; 2] {
        const INDEX: &str = "index.crates.io-1949cf8c6b5b557f";
        [
            format!(
                r"C:\Users\x\.cargo\registry\src\{INDEX}\{krate}\src\{}",
                rest.replace('/', r"\")
            ),
            format!("/home/x/.cargo/registry/src/{INDEX}/{krate}/src/{rest}"),
        ]
    }

    #[test]
    fn only_a_panic_inside_the_graphics_library_counts() {
        for (krate, rest) in [
            ("wgpu-30.0.1", "backend/wgpu_core.rs"),
            ("wgpu-core-30.0.1", "device/queue.rs"),
            ("wgpu-hal-30.0.1", "dx12/mod.rs"),
            ("wgpu-types-30.0.1", "lib.rs"),
            ("wgpu-naga-bridge-30.0.1", "lib.rs"),
            ("naga-30.0.1", "valid/mod.rs"),
            ("naga-types-30.0.1", "lib.rs"),
            ("glow-0.17.0", "native.rs"),
            ("khronos-egl-6.0.0", "lib.rs"),
            ("objc2-metal-0.3.2", "generated/MTLDevice.rs"),
            ("ash-0.38.0+1.3.281", "device.rs"),
            ("gpu-allocator-0.28.0", "d3d12/mod.rs"),
            ("egui-wgpu-0.37.0", "renderer.rs"),
            ("egui-wgpu-0.37.0", "winit.rs"),
            ("eframe-0.37.0", "native/wgpu_integration.rs"),
        ] {
            for path in registry(krate, rest) {
                assert!(graphics(&path), "{path} is the graphics library");
            }
        }
        assert!(graphics("crates/lumap-render/src/gpu/mod.rs"));
        assert!(graphics(r"crates\lumap-render\src\gpu\mod.rs"));
        for file in [
            "gpu.rs",
            "gpu_context.rs",
            "gpu_draw.rs",
            "gpu_read.rs",
            "wall_sim.rs",
            "focus/gpu.rs",
        ] {
            assert!(
                graphics(&format!("crates/lumap-render/src/{file}")),
                "{file}"
            );
        }
        // lumap's own drawing logic: restarting with the same show cannot cure a panic there.
        for file in [
            "scene.rs",
            "software.rs",
            "compare.rs",
            "gpu_cache.rs",
            "mask_raster.rs",
            "focus/mod.rs",
            "tile.rs",
        ] {
            assert!(
                !graphics(&format!("crates/lumap-render/src/{file}")),
                "{file}"
            );
            assert!(
                !graphics(
                    &format!(r"C:\build\lumap\crates\lumap-render\src\{file}").replace('/', "\\")
                ),
                "{file}"
            );
        }
        assert!(graphics(
            "/home/x/.cargo/git/checkouts/wgpu-1a2b3c/4d5e6f7/wgpu-core/src/device/mod.rs"
        ));
        // A folder with an underscore is the same crate.
        assert!(graphics("/home/x/vendor/egui_wgpu-0.37.0/src/renderer.rs"));

        for (krate, rest) in [
            ("winit-0.30.13", "platform_impl/windows/event_loop.rs"),
            ("egui-0.37.0", "context.rs"),
            ("epaint-0.37.0", "tessellator.rs"),
            // Names that merely contain a graphics crate's name are other crates.
            ("wgpu-text-0.9.3", "lib.rs"),
            ("my-wgpu-thing-1.0.0", "lib.rs"),
            ("nowgpu-0.1.0", "lib.rs"),
            ("eframe-extras-0.2.0", "lib.rs"),
        ] {
            for path in registry(krate, rest) {
                assert!(!graphics(&path), "{path} is not the graphics library");
            }
        }
        assert!(!graphics("crates/lumap-app/src/editor/mod.rs"));
        assert!(!graphics(r"crates\lumap-session\src\recover.rs"));
        // lumap's own files named after the graphics library are still lumap's.
        assert!(!graphics("crates/lumap-app/src/editor/wgpu.rs"));
        assert!(!graphics("crates/lumap-app/src/eframe/src_note.rs"));
        assert!(!graphics(""));
    }

    #[test]
    fn a_folder_name_gives_its_crate() {
        assert_eq!(crate_of("egui-wgpu-0.37.0"), "egui-wgpu");
        assert_eq!(crate_of("egui_wgpu-0.37.0"), "egui-wgpu");
        assert_eq!(crate_of("ash-0.38.0+1.3.281"), "ash");
        assert_eq!(crate_of("wgpu-core"), "wgpu-core");
        assert_eq!(crate_of("lumap-render"), "lumap-render");
        assert_eq!(crate_of("d3d12-22.0.0"), "d3d12");
        assert_eq!(crate_of("x-1.0.0-beta.1"), "x");
    }
}
